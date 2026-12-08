//! Checkpoints firmados del registro de auditoría.
//!
//! Un checkpoint es un pequeño JSON con el número de entradas, la última
//! huella encadenada y una firma Ed25519. No sustituye a la cadena: la ancla.
//!
//! El valor real está en **archivarlo fuera de la máquina**. Si mañana alguien
//! reescribe el registro, la cadena nueva no podrá coincidir con la huella del
//! checkpoint que TI guardó ayer. La firma demuestra además que el checkpoint
//! no cambió desde que se emitió.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use rand_core::OsRng;
use serde::{Deserialize, Serialize};

use crate::audit::{now_rfc3339, AuditSnapshot};

pub const CHECKPOINT_VERSION: u32 = 1;
const MESSAGE_PREFIX: &[u8] = b"sqlide-audit-checkpoint:v1\0";

#[derive(Debug, thiserror::Error)]
pub enum CheckpointError {
    #[error("el registro no verifica: {0}")]
    BrokenLog(String),
    #[error("el registro no tiene eventos encadenados que anclar")]
    EmptyLog,
    #[error("versión de checkpoint no soportada: {0}")]
    UnsupportedVersion(u32),
    #[error("la firma del checkpoint no es válida")]
    BadSignature,
    #[error("la clave pública del checkpoint no es la esperada")]
    WrongKey,
    #[error("clave Ed25519 inválida: {0}")]
    BadKey(String),
    #[error("el registro tiene menos entradas que el checkpoint (posible truncado)")]
    MissingAnchor,
    #[error("la entrada anclada no coincide: el registro cambió desde el checkpoint")]
    AnchorMismatch,
    #[error("{0}")]
    Other(String),
}

/// Documento exportable que firma el estado del registro en un momento dado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditCheckpoint {
    pub version: u32,
    pub created_at: String,
    /// Total de entradas del registro en el momento de firmar.
    pub entries: usize,
    /// Última huella encadenada (`entryHash`) en ese momento.
    pub last_hash: String,
    /// Clave pública Ed25519 en hexadecimal.
    pub public_key: String,
    /// Firma Ed25519 en hexadecimal.
    pub signature: String,
}

impl AuditCheckpoint {
    /// Firma el estado de un registro que ya verificó. Se niega a firmar un
    /// registro roto o sin eventos encadenados.
    pub fn create(snapshot: &AuditSnapshot, key: &SigningKey) -> Result<Self, CheckpointError> {
        if !snapshot.report.valid {
            return Err(CheckpointError::BrokenLog(
                snapshot
                    .report
                    .reason
                    .clone()
                    .unwrap_or_else(|| "la cadena no verifica".into()),
            ));
        }
        if snapshot.report.chained == 0 {
            return Err(CheckpointError::EmptyLog);
        }

        let mut checkpoint = Self {
            version: CHECKPOINT_VERSION,
            created_at: now_rfc3339(),
            entries: snapshot.report.total,
            last_hash: snapshot.last_hash.clone(),
            public_key: verifying_key_hex(key),
            signature: String::new(),
        };

        let message = checkpoint.message()?;
        checkpoint.signature = hex::encode(key.sign(&message).to_bytes());
        Ok(checkpoint)
    }

    /// Comprueba la firma con la clave pública incluida en el documento.
    pub fn verify(&self) -> Result<(), CheckpointError> {
        if self.version != CHECKPOINT_VERSION {
            return Err(CheckpointError::UnsupportedVersion(self.version));
        }

        let public_key = decode_key(&self.public_key)?;
        let verifying_key = VerifyingKey::from_bytes(&public_key)
            .map_err(|e| CheckpointError::BadKey(e.to_string()))?;
        let signature = Signature::from_slice(
            &hex::decode(&self.signature)
                .map_err(|e| CheckpointError::BadKey(format!("firma no hexadecimal: {e}")))?,
        )
        .map_err(|_| CheckpointError::BadSignature)?;

        verifying_key
            .verify_strict(&self.message()?, &signature)
            .map_err(|_| CheckpointError::BadSignature)
    }

    /// Como `verify`, pero exige además que la clave pública sea la fijada por
    /// la organización. Sin esta comprobación, cualquiera puede firmar un
    /// checkpoint nuevo con su propia clave.
    pub fn verify_with_key(&self, expected_public_key: &str) -> Result<(), CheckpointError> {
        if !self
            .public_key
            .eq_ignore_ascii_case(expected_public_key.trim())
        {
            return Err(CheckpointError::WrongKey);
        }
        self.verify()
    }

    /// Comprueba la firma y que el registro actual conserva la entrada anclada.
    ///
    /// - `snapshot`: estado actual del registro.
    /// - `anchor_hash`: huella de la entrada `entries - 1` del registro actual,
    ///   obtenida con `AuditLog::hash_at`.
    pub fn verify_against(
        &self,
        snapshot: &AuditSnapshot,
        anchor_hash: Option<&str>,
    ) -> Result<(), CheckpointError> {
        if !snapshot.report.valid {
            return Err(CheckpointError::BrokenLog(
                snapshot
                    .report
                    .reason
                    .clone()
                    .unwrap_or_else(|| "la cadena no verifica".into()),
            ));
        }

        self.verify()?;

        if snapshot.report.total < self.entries {
            return Err(CheckpointError::MissingAnchor);
        }

        if snapshot.report.total == self.entries {
            if snapshot.last_hash != self.last_hash {
                return Err(CheckpointError::AnchorMismatch);
            }
            return Ok(());
        }

        match anchor_hash {
            Some(hash) if hash == self.last_hash => Ok(()),
            _ => Err(CheckpointError::AnchorMismatch),
        }
    }

    /// Bytes firmados: dominio + JSON canónico de todos los campos salvo la
    /// propia firma.
    fn message(&self) -> Result<Vec<u8>, CheckpointError> {
        #[derive(Serialize)]
        struct Payload<'a> {
            version: u32,
            created_at: &'a str,
            entries: usize,
            last_hash: &'a str,
            public_key: &'a str,
        }

        let payload = serde_json::to_vec(&Payload {
            version: self.version,
            created_at: &self.created_at,
            entries: self.entries,
            last_hash: &self.last_hash,
            public_key: &self.public_key,
        })
        .map_err(|error| CheckpointError::Other(error.to_string()))?;

        let mut message = MESSAGE_PREFIX.to_vec();
        message.extend_from_slice(&payload);
        Ok(message)
    }
}

pub fn generate_signing_key() -> SigningKey {
    SigningKey::generate(&mut OsRng)
}

pub fn signing_key_to_hex(key: &SigningKey) -> String {
    hex::encode(key.to_bytes())
}

pub fn signing_key_from_hex(value: &str) -> Result<SigningKey, CheckpointError> {
    let bytes = decode_key(value.trim())?;
    Ok(SigningKey::from_bytes(&bytes))
}

pub fn verifying_key_hex(key: &SigningKey) -> String {
    hex::encode(key.verifying_key().to_bytes())
}

fn decode_key(value: &str) -> Result<[u8; 32], CheckpointError> {
    let bytes = hex::decode(value)
        .map_err(|error| CheckpointError::BadKey(format!("no es hexadecimal: {error}")))?;
    bytes
        .try_into()
        .map_err(|_| CheckpointError::BadKey("deben ser 32 bytes (64 caracteres hex)".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audit::{AuditEntry, AuditLog};
    use crate::redact::Redaction;
    use std::path::{Path, PathBuf};

    fn temp_dir(name: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("sqlide-cp-{name}-{}-{nonce}", std::process::id()))
    }

    fn entry(event: &str) -> AuditEntry {
        AuditEntry {
            timestamp: now_rfc3339(),
            connection_id: "pg-local".into(),
            event: event.into(),
            mode: "local".into(),
            destination: "local:http://127.0.0.1:11434".into(),
            payload_hash: "abc".into(),
            redactions: vec![Redaction {
                kind: "email".into(),
                count: 1,
            }],
            prompt: Some("pregunta".into()),
            sql: None,
            detail: None,
            elapsed_ms: None,
            prev_hash: String::new(),
            entry_hash: String::new(),
        }
    }

    fn log_with(dir: &Path, events: &[&str]) -> AuditLog {
        let log = AuditLog::new(dir.join("ai-audit.jsonl"));
        for event in events {
            log.append(&entry(event)).unwrap();
        }
        log
    }

    #[test]
    fn checkpoint_firmado_verifica() {
        let dir = temp_dir("ok");
        let log = log_with(&dir, &["preview", "completed"]);
        let key = generate_signing_key();

        let checkpoint = AuditCheckpoint::create(&log.snapshot().unwrap(), &key).unwrap();
        assert_eq!(checkpoint.entries, 2);
        assert!(checkpoint.verify().is_ok());
        assert!(checkpoint.verify_with_key(&verifying_key_hex(&key)).is_ok());

        let snapshot = log.snapshot().unwrap();
        assert!(checkpoint
            .verify_against(&snapshot, Some(&snapshot.last_hash))
            .is_ok());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn checkpoint_sigue_anclando_cuando_el_registro_crece() {
        let dir = temp_dir("grow");
        let log = log_with(&dir, &["preview", "completed"]);
        let key = generate_signing_key();
        let checkpoint = AuditCheckpoint::create(&log.snapshot().unwrap(), &key).unwrap();

        log.append(&entry("sent")).unwrap();

        let snapshot = log.snapshot().unwrap();
        let anchor = log.hash_at(checkpoint.entries - 1).unwrap();
        assert!(checkpoint
            .verify_against(&snapshot, anchor.as_deref())
            .is_ok());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn checkpoint_detecta_truncado() {
        let dir = temp_dir("truncate");
        let log = log_with(&dir, &["preview", "completed", "sent"]);
        let key = generate_signing_key();
        let checkpoint = AuditCheckpoint::create(&log.snapshot().unwrap(), &key).unwrap();

        let path = dir.join("ai-audit.jsonl");
        let mut lines: Vec<String> = std::fs::read_to_string(&path)
            .unwrap()
            .lines()
            .take(2)
            .map(str::to_string)
            .collect();
        lines.push(String::new());
        std::fs::write(&path, lines.join("\n")).unwrap();

        let snapshot = log.snapshot().unwrap();
        let anchor = log.hash_at(checkpoint.entries - 1).unwrap();
        assert!(matches!(
            checkpoint.verify_against(&snapshot, anchor.as_deref()),
            Err(CheckpointError::MissingAnchor)
        ));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn checkpoint_detecta_reescritura() {
        let dir = temp_dir("rewrite");
        let log = log_with(&dir, &["preview", "completed", "sent"]);
        let key = generate_signing_key();
        let checkpoint = AuditCheckpoint::create(&log.snapshot().unwrap(), &key).unwrap();

        let path = dir.join("ai-audit.jsonl");
        let stored = std::fs::read_to_string(&path).unwrap();
        std::fs::write(
            &path,
            stored.replacen("\"event\":\"preview\"", "\"event\":\"sent\"", 1),
        )
        .unwrap();

        let snapshot = log.snapshot().unwrap();
        assert!(matches!(
            checkpoint.verify_against(&snapshot, None),
            Err(CheckpointError::BrokenLog(_))
        ));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn checkpoint_detecta_firma_o_contenido_alterado() {
        let dir = temp_dir("tamper");
        let log = log_with(&dir, &["preview"]);
        let key = generate_signing_key();
        let mut checkpoint = AuditCheckpoint::create(&log.snapshot().unwrap(), &key).unwrap();

        checkpoint.last_hash = "0".repeat(64);
        assert!(matches!(
            checkpoint.verify(),
            Err(CheckpointError::BadSignature)
        ));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn checkpoint_rechaza_otra_clave() {
        let dir = temp_dir("wrong-key");
        let log = log_with(&dir, &["preview"]);
        let key = generate_signing_key();
        let checkpoint = AuditCheckpoint::create(&log.snapshot().unwrap(), &key).unwrap();

        let other = generate_signing_key();
        assert!(matches!(
            checkpoint.verify_with_key(&verifying_key_hex(&other)),
            Err(CheckpointError::WrongKey)
        ));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn checkpoint_rechaza_registro_vacio() {
        let dir = temp_dir("empty");
        let log = AuditLog::new(dir.join("ai-audit.jsonl"));
        let key = generate_signing_key();

        assert!(matches!(
            AuditCheckpoint::create(&log.snapshot().unwrap(), &key),
            Err(CheckpointError::EmptyLog)
        ));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn clave_hex_ida_y_vuelta() {
        let key = generate_signing_key();
        let encoded = signing_key_to_hex(&key);
        let decoded = signing_key_from_hex(&encoded).unwrap();

        assert_eq!(verifying_key_hex(&key), verifying_key_hex(&decoded));
        assert!(signing_key_from_hex("zz").is_err());
        assert!(signing_key_from_hex("00").is_err());
    }
}
