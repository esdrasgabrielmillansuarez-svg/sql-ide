use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::redact::Redaction;

/// Huella que ocupa el lugar de la entrada anterior en la primera línea.
pub const GENESIS_HASH: &str = "genesis";

/// Marca de tiempo en RFC 3339 con milisegundos y sufijo `Z`.
pub fn now_rfc3339() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Una línea del registro de gobernanza. Se escribe como JSONL para que sea
/// legible, exportable y fácil de ingerir en un SIEM sin desplegar servidor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub timestamp: String,
    pub connection_id: String,
    /// `preview`, `blocked`, `sent`, `completed` o `failed`.
    pub event: String,
    pub mode: String,
    pub destination: String,
    pub payload_hash: String,
    #[serde(default)]
    pub redactions: Vec<Redaction>,
    /// Petición ya redactada. Nunca se guarda el texto original.
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub sql: Option<String>,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub elapsed_ms: Option<u64>,
    /// Huella de la entrada anterior. Permite detectar líneas borradas,
    /// reordenadas o insertadas.
    #[serde(default)]
    pub prev_hash: String,
    /// SHA-256 de `prev_hash` más el contenido de esta entrada. Cambiar
    /// cualquier campo rompe la verificación.
    #[serde(default)]
    pub entry_hash: String,
}

/// Resultado de comprobar la cadena completa del registro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyReport {
    pub total: usize,
    pub chained: usize,
    /// Entradas anteriores al encadenado, sin huella. Solo pueden aparecer al
    /// principio del archivo.
    pub legacy: usize,
    pub valid: bool,
    /// Número de línea física donde se rompe la cadena.
    pub broken_at: Option<usize>,
    pub reason: Option<String>,
}

/// Resultado de recorrer el registro: informe de integridad más la última
/// huella encadenada, que es lo que firma un checkpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditSnapshot {
    pub report: VerifyReport,
    pub last_hash: String,
}

#[derive(Debug, thiserror::Error)]
pub enum AuditError {
    #[error("no se pudo escribir el registro de IA: {0}")]
    Io(#[from] std::io::Error),
    #[error("el registro de IA contiene una línea inválida: {0}")]
    Json(#[from] serde_json::Error),
}

/// Registro local en formato JSONL. El archivo se abre en modo append y cada
/// entrada se escribe en una sola operación para no dejar líneas a medias.
///
/// Cada línea incluye la huella de la anterior, así que el registro es
/// *a prueba de manipulación*: borrar, reordenar o editar una línea rompe la
/// cadena y `verify` lo detecta. No impide reescribir el archivo entero desde
/// cero, pero obliga a hacerlo de forma evidente.
#[derive(Debug, Clone)]
pub struct AuditLog {
    path: PathBuf,
    chain: Arc<Mutex<ChainState>>,
}

#[derive(Debug, Default)]
struct ChainState {
    loaded: bool,
    last_hash: Option<String>,
}

impl AuditLog {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            chain: Arc::new(Mutex::new(ChainState::default())),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn append(&self, entry: &AuditEntry) -> Result<(), AuditError> {
        let mut chain = self
            .chain
            .lock()
            .map_err(|_| AuditError::Io(std::io::Error::other("registro bloqueado")))?;

        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }

        if !chain.loaded {
            chain.last_hash = self.scan_last_hash()?;
            chain.loaded = true;
        }

        let prev_hash = chain
            .last_hash
            .clone()
            .unwrap_or_else(|| GENESIS_HASH.to_string());
        let mut sealed = entry.clone();
        sealed.prev_hash = prev_hash;
        sealed.entry_hash = chain_hash(&sealed);

        let mut line = serde_json::to_string(&sealed)?;
        line.push('\n');

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        file.write_all(line.as_bytes())?;
        file.flush()?;

        chain.last_hash = Some(sealed.entry_hash);
        Ok(())
    }

    /// Recorre el archivo y comprueba que cada entrada enlaza con la anterior
    /// y que su contenido no cambió.
    pub fn verify(&self) -> Result<VerifyReport, AuditError> {
        Ok(self.snapshot()?.report)
    }

    /// Como `verify`, pero además devuelve la última huella encadenada. Ese es
    /// el valor que se firma en un checkpoint.
    pub fn snapshot(&self) -> Result<AuditSnapshot, AuditError> {
        // El mismo cerrojo que `append` evita leer una línea a medio escribir.
        let _guard = self
            .chain
            .lock()
            .map_err(|_| AuditError::Io(std::io::Error::other("registro bloqueado")))?;

        let mut report = VerifyReport {
            total: 0,
            chained: 0,
            legacy: 0,
            valid: true,
            broken_at: None,
            reason: None,
        };
        let mut expected_prev = GENESIS_HASH.to_string();
        let mut last_hash = GENESIS_HASH.to_string();
        let mut seen_chained = false;

        if !self.path.exists() {
            return Ok(AuditSnapshot { report, last_hash });
        }

        let file = fs::File::open(&self.path)?;

        for (index, line) in BufReader::new(file).lines().enumerate() {
            let line = line?;
            let line_number = index + 1;
            if line.trim().is_empty() {
                continue;
            }

            let entry = match serde_json::from_str::<AuditEntry>(&line) {
                Ok(entry) => entry,
                Err(_) => {
                    report.valid = false;
                    report.broken_at = Some(line_number);
                    report.reason = Some("la línea no es JSON válido".into());
                    return Ok(AuditSnapshot { report, last_hash });
                }
            };

            report.total += 1;

            if entry.entry_hash.is_empty() {
                if seen_chained {
                    report.valid = false;
                    report.broken_at = Some(line_number);
                    report.reason =
                        Some("hay una entrada sin encadenar después de una encadenada".into());
                    return Ok(AuditSnapshot { report, last_hash });
                }
                report.legacy += 1;
                continue;
            }

            if entry.prev_hash != expected_prev {
                report.valid = false;
                report.broken_at = Some(line_number);
                report.reason = Some("el enlace con la entrada anterior no coincide".into());
                return Ok(AuditSnapshot { report, last_hash });
            }

            if chain_hash(&entry) != entry.entry_hash {
                report.valid = false;
                report.broken_at = Some(line_number);
                report.reason = Some("el contenido de la entrada fue alterado".into());
                return Ok(AuditSnapshot { report, last_hash });
            }

            report.chained += 1;
            expected_prev = entry.entry_hash.clone();
            last_hash = entry.entry_hash.clone();
            seen_chained = true;
        }

        Ok(AuditSnapshot { report, last_hash })
    }

    /// Huella de la entrada en la posición `index` (0-based), contando también
    /// las antiguas sin encadenar. Devuelve `None` si no existe esa posición.
    pub fn hash_at(&self, index: usize) -> Result<Option<String>, AuditError> {
        let _guard = self
            .chain
            .lock()
            .map_err(|_| AuditError::Io(std::io::Error::other("registro bloqueado")))?;

        if !self.path.exists() {
            return Ok(None);
        }

        let file = fs::File::open(&self.path)?;
        let mut position = 0usize;

        for line in BufReader::new(file).lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let entry = match serde_json::from_str::<AuditEntry>(&line) {
                Ok(entry) => entry,
                Err(_) => return Ok(None),
            };

            if position == index {
                return Ok(Some(entry.entry_hash));
            }
            position += 1;
        }

        Ok(None)
    }

    /// Última huella encadenada del archivo. Se calcula una sola vez por
    /// proceso; las líneas antiguas sin huella se omiten.
    fn scan_last_hash(&self) -> Result<Option<String>, AuditError> {
        if !self.path.exists() {
            return Ok(None);
        }

        let file = fs::File::open(&self.path)?;
        let mut last = None;
        for line in BufReader::new(file).lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(entry) = serde_json::from_str::<AuditEntry>(&line) {
                if !entry.entry_hash.is_empty() {
                    last = Some(entry.entry_hash);
                }
            }
        }

        Ok(last)
    }

    /// Devuelve las últimas `limit` entradas, de la más reciente a la más
    /// antigua. Las líneas corruptas se omiten para no romper la UI.
    pub fn recent(&self, limit: usize) -> Result<Vec<AuditEntry>, AuditError> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }

        let file = fs::File::open(&self.path)?;
        let mut entries = Vec::new();
        for line in BufReader::new(file).lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<AuditEntry>(&line) {
                Ok(entry) => entries.push(entry),
                Err(error) => tracing::warn!(%error, "línea de auditoría inválida; se omite"),
            }
        }

        entries.reverse();
        entries.truncate(limit.clamp(1, 1_000));
        Ok(entries)
    }

    /// Copia el registro completo a `dest`. El destino debe elegirlo la app
    /// (por ejemplo, dentro del directorio de datos) para no pedir permisos
    /// nuevos al sistema.
    pub fn export_to(&self, dest: &Path) -> Result<PathBuf, AuditError> {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        if self.path.exists() {
            fs::copy(&self.path, dest)?;
        } else {
            fs::write(dest, b"")?;
        }
        Ok(dest.to_path_buf())
    }
}

/// Huella estable de una entrada con su enlace anterior. Se construye con
/// separadores de longitud para que dos campos concatenados de forma distinta
/// no puedan producir el mismo hash.
fn chain_hash(entry: &AuditEntry) -> String {
    let mut hasher = Sha256::new();
    feed(&mut hasher, &entry.prev_hash);
    feed(&mut hasher, &entry.timestamp);
    feed(&mut hasher, &entry.connection_id);
    feed(&mut hasher, &entry.event);
    feed(&mut hasher, &entry.mode);
    feed(&mut hasher, &entry.destination);
    feed(&mut hasher, &entry.payload_hash);

    let redactions = entry
        .redactions
        .iter()
        .map(|item| format!("{}:{}", item.kind, item.count))
        .collect::<Vec<_>>()
        .join(",");
    feed(&mut hasher, &redactions);

    feed_option(&mut hasher, entry.prompt.as_deref());
    feed_option(&mut hasher, entry.sql.as_deref());
    feed_option(&mut hasher, entry.detail.as_deref());
    match entry.elapsed_ms {
        Some(ms) => feed(&mut hasher, &format!("ms:{ms}")),
        None => feed(&mut hasher, "ms:none"),
    }

    format!("{:x}", hasher.finalize())
}

fn feed(hasher: &mut Sha256, part: &str) {
    hasher.update((part.len() as u64).to_le_bytes());
    hasher.update(part.as_bytes());
}

fn feed_option(hasher: &mut Sha256, value: Option<&str>) {
    match value {
        Some(value) => {
            feed(hasher, "some");
            feed(hasher, value);
        }
        None => feed(hasher, "none"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::redact::Redaction;

    fn temp_dir(name: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("sqlide-ai-{name}-{}-{nonce}", std::process::id()))
    }

    fn entry(event: &str, hash: &str) -> AuditEntry {
        AuditEntry {
            timestamp: now_rfc3339(),
            connection_id: "pg-local".into(),
            event: event.into(),
            mode: "local".into(),
            destination: "local:http://127.0.0.1:11434".into(),
            payload_hash: hash.into(),
            redactions: vec![Redaction {
                kind: "email".into(),
                count: 1,
            }],
            prompt: Some("pregunta redactada".into()),
            sql: None,
            detail: None,
            elapsed_ms: None,
            prev_hash: String::new(),
            entry_hash: String::new(),
        }
    }

    fn lines(path: &Path) -> Vec<String> {
        std::fs::read_to_string(path)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn write_lines(path: &Path, lines: &[String]) {
        std::fs::write(path, format!("{}\n", lines.join("\n"))).unwrap();
    }

    #[test]
    fn escribe_lee_y_exporta_jsonl() {
        let dir = temp_dir("audit");
        let log = AuditLog::new(dir.join("ai-audit.jsonl"));

        log.append(&entry("preview", "aaa")).unwrap();
        log.append(&entry("completed", "bbb")).unwrap();

        let recent = log.recent(10).unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].event, "completed");
        assert_eq!(recent[1].event, "preview");

        let export = dir.join("export").join("auditoria.jsonl");
        let written = log.export_to(&export).unwrap();
        assert_eq!(written, export);
        let content = std::fs::read_to_string(&export).unwrap();
        assert_eq!(content.lines().count(), 2);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn recent_limita_y_devuelve_vacio_si_no_existe() {
        let dir = temp_dir("audit-empty");
        let log = AuditLog::new(dir.join("nada.jsonl"));
        assert!(log.recent(10).unwrap().is_empty());

        for index in 0..5 {
            log.append(&entry("preview", &format!("hash-{index}")))
                .unwrap();
        }
        let recent = log.recent(2).unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].payload_hash, "hash-4");
        assert_eq!(recent[1].payload_hash, "hash-3");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn el_registro_se_encadena_y_verifica() {
        let dir = temp_dir("audit-chain");
        let log = AuditLog::new(dir.join("ai-audit.jsonl"));

        log.append(&entry("preview", "aaa")).unwrap();
        log.append(&entry("sent", "bbb")).unwrap();
        log.append(&entry("completed", "ccc")).unwrap();

        let report = log.verify().unwrap();
        assert!(report.valid, "{report:?}");
        assert_eq!(report.total, 3);
        assert_eq!(report.chained, 3);
        assert_eq!(report.legacy, 0);
        assert_eq!(report.broken_at, None);

        let recent = log.recent(10).unwrap();
        assert_eq!(recent[0].prev_hash, recent[1].entry_hash);
        assert_eq!(recent[1].prev_hash, recent[2].entry_hash);
        assert_eq!(recent[2].prev_hash, GENESIS_HASH);
        assert_eq!(recent[0].entry_hash.len(), 64);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn detecta_contenido_alterado() {
        let dir = temp_dir("audit-tamper");
        let path = dir.join("ai-audit.jsonl");
        let log = AuditLog::new(&path);

        log.append(&entry("preview", "aaa")).unwrap();
        log.append(&entry("completed", "bbb")).unwrap();

        let mut stored = lines(&path);
        let mut first: serde_json::Value = serde_json::from_str(&stored[0]).unwrap();
        first["event"] = serde_json::Value::String("completed".into());
        stored[0] = first.to_string();
        write_lines(&path, &stored);

        let report = log.verify().unwrap();
        assert!(!report.valid);
        assert_eq!(report.broken_at, Some(1));
        assert!(report.reason.unwrap().contains("alterado"));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn detecta_linea_borrada() {
        let dir = temp_dir("audit-deleted");
        let path = dir.join("ai-audit.jsonl");
        let log = AuditLog::new(&path);

        log.append(&entry("preview", "aaa")).unwrap();
        log.append(&entry("sent", "bbb")).unwrap();
        log.append(&entry("completed", "ccc")).unwrap();

        let mut stored = lines(&path);
        stored.remove(1);
        write_lines(&path, &stored);

        let report = log.verify().unwrap();
        assert!(!report.valid);
        assert_eq!(report.broken_at, Some(2));
        assert!(report.reason.unwrap().contains("enlace"));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn entradas_antiguas_sin_huella_se_marcan_como_legacy() {
        let dir = temp_dir("audit-legacy");
        let path = dir.join("ai-audit.jsonl");
        std::fs::create_dir_all(&dir).unwrap();

        let legacy = serde_json::to_string(&entry("preview", "vieja")).unwrap();
        std::fs::write(&path, format!("{legacy}\n")).unwrap();

        let log = AuditLog::new(&path);
        log.append(&entry("completed", "nueva")).unwrap();

        let report = log.verify().unwrap();
        assert!(report.valid, "{report:?}");
        assert_eq!(report.total, 2);
        assert_eq!(report.legacy, 1);
        assert_eq!(report.chained, 1);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn detecta_entrada_sin_huella_despues_de_una_encadenada() {
        let dir = temp_dir("audit-unhashed");
        let path = dir.join("ai-audit.jsonl");
        let log = AuditLog::new(&path);

        log.append(&entry("preview", "aaa")).unwrap();
        log.append(&entry("completed", "bbb")).unwrap();

        let mut content = std::fs::read_to_string(&path).unwrap();
        content.push_str(&serde_json::to_string(&entry("failed", "ccc")).unwrap());
        content.push('\n');
        std::fs::write(&path, content).unwrap();

        let report = log.verify().unwrap();
        assert!(!report.valid);
        assert_eq!(report.broken_at, Some(3));
        assert!(report.reason.unwrap().contains("sin encadenar"));

        std::fs::remove_dir_all(&dir).ok();
    }
}
