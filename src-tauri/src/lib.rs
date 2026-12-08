use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use sqlide_ai::providers::{EchoProvider, OllamaProvider, OpenAiProvider};
use sqlide_ai::{
    signing_key_from_hex, verifying_key_hex, AiMode, AiPolicy, AiPreview, AiProvider, AiRequest,
    AuditCheckpoint, AuditEntry, AuditLog, Governance, PayloadInput, Redaction, VerifyReport,
};
use sqlide_core::{
    ConnectionConfig, Dialect, Driver, ExecOptions, QuerySummary, ResultBatch, Schema,
};
use sqlide_drivers::PostgresDriver;
use sqlide_secrets::{KeyringStore, SecretStore};
use sqlide_storage::{
    now_rfc3339, HistoryEntry, HistoryStore, NewHistoryEntry, ProfileStore, SqliteStore,
};
use tauri::ipc::Channel;
use tauri::{Manager, State};
use tokio::sync::{mpsc, Mutex};

struct AppState {
    connections: Mutex<HashMap<String, Arc<PostgresDriver>>>,
    store: SqliteStore,
    secrets: KeyringStore,
    /// Contraseñas de la sesión cuando el llavero no está disponible. Nunca
    /// se escriben en disco: se pierden al cerrar la app.
    session_secrets: Mutex<HashMap<String, String>>,
    /// Gobernanza por conexión: política + confirmaciones de payload.
    ai: Mutex<HashMap<String, Governance>>,
    /// Registro JSONL local de todo lo que rodea a la IA.
    ai_audit: AuditLog,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConnectInput {
    id: String,
    name: String,
    host: String,
    port: u16,
    database: String,
    username: String,
    password: String,
    ssl_mode: Option<String>,
    read_only: Option<bool>,
}

impl ConnectInput {
    fn to_config(&self) -> ConnectionConfig {
        ConnectionConfig {
            id: self.id.clone(),
            name: self.name.clone(),
            dialect: Dialect::Postgres,
            host: self.host.clone(),
            port: self.port,
            database: self.database.clone(),
            username: self.username.clone(),
            ssl_mode: self.ssl_mode.clone(),
            read_only: self.read_only.unwrap_or(true),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ConnectionInfo {
    id: String,
    name: String,
    server_version: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveConnectionResult {
    password_stored: bool,
    /// Aviso no bloqueante cuando el perfil se guardó pero el llavero falló.
    warning: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AiRunResult {
    sql: String,
    payload_hash: String,
    destination: String,
    redactions: Vec<Redaction>,
}

/// Estado de la clave del proveedor para un perfil. La clave nunca vuelve al
/// WebView: la UI solo sabe si está guardada.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AiKeyState {
    stored: bool,
    /// Contexto para la UI: de dónde saldrá la clave o por qué falló el llavero.
    warning: Option<String>,
}

/// Estado de la clave Ed25519 que firma los checkpoints del registro. La
/// privada nunca vuelve al WebView; la pública sí, para que TI la archive.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AiCheckpointKeyState {
    stored: bool,
    public_key: Option<String>,
    warning: Option<String>,
}

/// Checkpoint creado desde la app, con la ruta del archivo y su JSON para copiar.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AiCheckpointView {
    path: String,
    version: u32,
    created_at: String,
    entries: usize,
    last_hash: String,
    public_key: String,
    json: String,
}

/// Resultado de verificar un checkpoint pegado en la UI.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AiCheckpointVerify {
    entries: usize,
    current_entries: usize,
    public_key: String,
    created_at: String,
}

#[tauri::command]
async fn connect(
    state: State<'_, AppState>,
    input: ConnectInput,
) -> Result<ConnectionInfo, String> {
    open_connection(&state, input.to_config(), &input.password).await
}

/// Conecta con un perfil ya guardado, leyendo la contraseña del llavero.
#[tauri::command]
async fn connect_saved(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<ConnectionInfo, String> {
    let config = state
        .store
        .get_profile(&connection_id)
        .await
        .map_err(String::from)?
        .ok_or_else(|| format!("la conexión guardada '{connection_id}' no existe"))?;

    let password = match read_secret(&state, &connection_id).await {
        Ok(Some(secret)) => secret,
        Ok(None) => session_secret(&state, &connection_id)
            .await
            .ok_or_else(|| missing_password_message(&connection_id))?,
        Err(error) => {
            tracing::warn!(error = %error, "no se pudo leer el llavero; se usa la sesión");
            session_secret(&state, &connection_id)
                .await
                .ok_or_else(|| missing_password_message(&connection_id))?
        }
    };

    open_connection(&state, config, &password).await
}

#[tauri::command]
async fn disconnect(state: State<'_, AppState>, connection_id: String) -> Result<(), String> {
    state.connections.lock().await.remove(&connection_id);

    // Al desconectar se revocan las confirmaciones de payload, pero la
    // política guardada se conserva para la próxima sesión.
    if let Some(governance) = state.ai.lock().await.get_mut(&connection_id) {
        governance.revoke(&connection_id);
    }

    Ok(())
}

/// Cancela la consulta en curso de esa conexión, si hay alguna.
#[tauri::command]
async fn cancel_query(state: State<'_, AppState>, connection_id: String) -> Result<(), String> {
    let driver = get_driver(&state, &connection_id).await?;
    driver.cancel().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_schema(state: State<'_, AppState>, connection_id: String) -> Result<Schema, String> {
    let driver = get_driver(&state, &connection_id).await?;
    driver.introspect().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn run_query(
    state: State<'_, AppState>,
    connection_id: String,
    sql: String,
    max_rows: Option<u64>,
    on_batch: Channel<ResultBatch>,
) -> Result<QuerySummary, String> {
    let driver = get_driver(&state, &connection_id).await?;
    let opts = ExecOptions {
        max_rows: max_rows.unwrap_or(10_000),
        ..Default::default()
    };

    let (tx, mut rx) = mpsc::channel::<ResultBatch>(8);

    // Reenvía los lotes del driver al WebView sin bloquear la consulta.
    let forward = tokio::spawn(async move {
        while let Some(batch) = rx.recv().await {
            if on_batch.send(batch).is_err() {
                break;
            }
        }
    });

    let result = driver.execute(&sql, &opts, tx).await;
    let _ = forward.await;
    let summary = result.map_err(|e| e.to_string())?;

    // El historial es un extra: si falla, la consulta ya se ejecutó igual.
    let entry = NewHistoryEntry {
        connection_id,
        sql,
        executed_at: now_rfc3339(),
        elapsed_ms: summary.elapsed_ms,
        rows: summary.rows_returned,
    };
    if let Err(error) = state.store.record(entry).await {
        tracing::warn!(error = %error, "no se pudo guardar la consulta en el historial");
    }

    Ok(summary)
}

/// Guarda el perfil en SQLite y la contraseña en el llavero del sistema.
#[tauri::command]
async fn save_connection(
    state: State<'_, AppState>,
    input: ConnectInput,
) -> Result<SaveConnectionResult, String> {
    let config = input.to_config();
    state
        .store
        .upsert_profile(&config)
        .await
        .map_err(String::from)?;

    if input.password.is_empty() {
        return Ok(SaveConnectionResult {
            password_stored: false,
            warning: Some(
                "El perfil se guardó sin contraseña; tendrás que escribirla o usar un \
                 .pgpass al conectar."
                    .into(),
            ),
        });
    }

    match write_secret(&state, &config.id, &input.password).await {
        Ok(()) => Ok(SaveConnectionResult {
            password_stored: true,
            warning: None,
        }),
        Err(error) => {
            state
                .session_secrets
                .lock()
                .await
                .insert(config.id.clone(), input.password);
            Ok(SaveConnectionResult {
                password_stored: false,
                warning: Some(format!(
                    "El perfil se guardó, pero el llavero del sistema falló ({error}). \
                     La contraseña se conservará solo hasta cerrar la aplicación."
                )),
            })
        }
    }
}

#[tauri::command]
async fn list_connections(state: State<'_, AppState>) -> Result<Vec<ConnectionConfig>, String> {
    state.store.list_profiles().await.map_err(String::from)
}

#[tauri::command]
async fn delete_connection(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<(), String> {
    state
        .store
        .delete_profile(&connection_id)
        .await
        .map_err(String::from)?;
    state.session_secrets.lock().await.remove(&connection_id);
    state.ai.lock().await.remove(&connection_id);
    if let Err(error) = state
        .store
        .delete_setting(&ai_policy_key(&connection_id))
        .await
    {
        tracing::warn!(%error, "no se pudo borrar la política de IA del perfil");
    }

    // Borrar del llavero es best-effort: si falla, el perfil ya no existe.
    delete_secret(&state, &connection_id).await;
    delete_secret(&state, &ai_key_account(&connection_id)).await;

    Ok(())
}

#[tauri::command]
async fn list_history(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<HistoryEntry>, String> {
    state
        .store
        .recent(limit.unwrap_or(50))
        .await
        .map_err(String::from)
}

// ---------------------------------------------------------------------------
// Gobernanza de IA
// ---------------------------------------------------------------------------

#[tauri::command]
async fn get_ai_policy(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<AiPolicy, String> {
    ensure_ai_session(&state, &connection_id).await?;
    let sessions = state.ai.lock().await;
    Ok(sessions
        .get(&connection_id)
        .map(|governance| governance.policy().clone())
        .unwrap_or_default())
}

#[tauri::command]
async fn set_ai_policy(
    state: State<'_, AppState>,
    connection_id: String,
    policy: AiPolicy,
) -> Result<AiPolicy, String> {
    policy.validate()?;

    let raw = serde_json::to_string(&policy).map_err(|error| error.to_string())?;
    state
        .store
        .set_setting(&ai_policy_key(&connection_id), &raw)
        .await
        .map_err(String::from)?;

    let mut sessions = state.ai.lock().await;
    sessions
        .entry(connection_id)
        .or_insert_with(|| Governance::new(policy.clone()))
        .set_policy(policy.clone());

    Ok(policy)
}

/// Construye la vista previa exacta del payload, sin llamar a ningún proveedor.
#[tauri::command]
async fn preview_ai_request(
    state: State<'_, AppState>,
    connection_id: String,
    prompt: String,
) -> Result<AiPreview, String> {
    let driver = get_driver(&state, &connection_id).await?;
    let schema = driver
        .introspect()
        .await
        .map_err(|error| error.to_string())?;
    let input = PayloadInput {
        connection_id: connection_id.clone(),
        prompt,
        schema_context: schema_context(&schema),
        sample_rows: None,
    };

    ensure_ai_session(&state, &connection_id).await?;
    let preview = {
        let mut sessions = state.ai.lock().await;
        sessions
            .get_mut(&connection_id)
            .ok_or_else(|| format!("conexión '{connection_id}' no encontrada"))?
            .preview(&input)
    };

    let event = if preview.allowed {
        "preview"
    } else {
        "blocked"
    };
    let _ = record_ai_event(&state, event, &preview, None, preview.reason.clone(), None).await;

    Ok(preview)
}

#[tauri::command]
async fn confirm_ai_request(
    state: State<'_, AppState>,
    connection_id: String,
    payload_hash: String,
) -> Result<(), String> {
    ensure_ai_session(&state, &connection_id).await?;
    let mut sessions = state.ai.lock().await;
    sessions
        .get_mut(&connection_id)
        .ok_or_else(|| format!("conexión '{connection_id}' no encontrada"))?
        .confirm(&connection_id, &payload_hash)
}

/// Envía una petición ya previsualizada y confirmada. Si el esquema cambió
/// desde la vista previa, la huella no coincide y se aborta.
#[tauri::command]
async fn run_ai_request(
    state: State<'_, AppState>,
    connection_id: String,
    prompt: String,
) -> Result<AiRunResult, String> {
    let driver = get_driver(&state, &connection_id).await?;
    let schema = driver
        .introspect()
        .await
        .map_err(|error| error.to_string())?;
    let input = PayloadInput {
        connection_id: connection_id.clone(),
        prompt,
        schema_context: schema_context(&schema),
        sample_rows: None,
    };

    ensure_ai_session(&state, &connection_id).await?;
    let (preview, policy) = {
        let mut sessions = state.ai.lock().await;
        let governance = sessions
            .get_mut(&connection_id)
            .ok_or_else(|| format!("conexión '{connection_id}' no encontrada"))?;
        (governance.preview(&input), governance.policy().clone())
    };

    if !preview.allowed {
        let _ = record_ai_event(
            &state,
            "blocked",
            &preview,
            None,
            preview.reason.clone(),
            None,
        )
        .await;
        return Err(preview
            .reason
            .unwrap_or_else(|| "La política del perfil no permite usar IA.".into()));
    }

    if preview.requires_confirmation {
        return Err(
            "El payload no está confirmado o cambió desde la vista previa. \
             Vuelve a previsualizarlo y confírmalo antes de enviarlo."
                .into(),
        );
    }

    let provider = match provider_for(&state, &connection_id, &policy).await {
        Ok(provider) => provider,
        Err(error) => {
            let _ =
                record_ai_event(&state, "failed", &preview, None, Some(error.clone()), None).await;
            return Err(error);
        }
    };
    // Si no se puede escribir el registro, no se envía: la auditoría es parte
    // del contrato de gobernanza, no un extra.
    record_ai_event(&state, "sent", &preview, None, None, None).await?;

    let started = Instant::now();
    let (tx, _rx) = mpsc::channel(8);
    let request = AiRequest {
        prompt: preview.payload.prompt.clone(),
        schema_context: preview.payload.schema_context.clone(),
        dialect: "postgres".into(),
    };

    match provider.complete(request, tx).await {
        Ok(sql) => {
            let elapsed_ms = elapsed_ms(started);
            record_ai_event(
                &state,
                "completed",
                &preview,
                Some(sql.clone()),
                None,
                Some(elapsed_ms),
            )
            .await?;

            Ok(AiRunResult {
                sql,
                payload_hash: preview.payload_hash,
                destination: preview.destination,
                redactions: preview.payload.redactions,
            })
        }
        Err(error) => {
            let elapsed_ms = elapsed_ms(started);
            let _ = record_ai_event(
                &state,
                "failed",
                &preview,
                None,
                Some(error.to_string()),
                Some(elapsed_ms),
            )
            .await;
            Err(error.to_string())
        }
    }
}

#[tauri::command]
async fn list_ai_audit(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<AuditEntry>, String> {
    state
        .ai_audit
        .recent(limit.unwrap_or(50) as usize)
        .map_err(|error| error.to_string())
}

/// Comprueba la cadena de hashes del registro y devuelve dónde se rompe.
#[tauri::command]
async fn verify_ai_audit(state: State<'_, AppState>) -> Result<VerifyReport, String> {
    state.ai_audit.verify().map_err(|error| error.to_string())
}

/// Indica si el perfil tiene clave guardada, sin devolverla nunca.
#[tauri::command]
async fn get_ai_key_state(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<AiKeyState, String> {
    match read_secret(&state, &ai_key_account(&connection_id)).await {
        Ok(Some(_)) => Ok(AiKeyState {
            stored: true,
            warning: None,
        }),
        Ok(None) => {
            let warning = if env_api_key().is_some() {
                Some(
                    "No hay clave guardada para este perfil; se usará la variable de entorno."
                        .into(),
                )
            } else {
                None
            };
            Ok(AiKeyState {
                stored: false,
                warning,
            })
        }
        Err(error) => Ok(AiKeyState {
            stored: false,
            warning: Some(format!(
                "El llavero no está disponible ({error}). \
                 Puedes usar SQLIDE_AI_API_KEY o OPENAI_API_KEY."
            )),
        }),
    }
}

/// Guarda la clave en el llavero. El valor viaja una vez y no se persiste en
/// SQLite ni se devuelve al WebView.
#[tauri::command]
async fn set_ai_key(
    state: State<'_, AppState>,
    connection_id: String,
    api_key: String,
) -> Result<AiKeyState, String> {
    let api_key = api_key.trim();
    if api_key.is_empty() {
        return Err("La clave del proveedor está vacía.".into());
    }

    write_secret(&state, &ai_key_account(&connection_id), api_key)
        .await
        .map_err(|error| format!("No se pudo guardar la clave en el llavero: {error}"))?;

    Ok(AiKeyState {
        stored: true,
        warning: None,
    })
}

#[tauri::command]
async fn delete_ai_key(
    state: State<'_, AppState>,
    connection_id: String,
) -> Result<AiKeyState, String> {
    delete_secret(&state, &ai_key_account(&connection_id)).await;

    Ok(AiKeyState {
        stored: false,
        warning: env_api_key()
            .map(|_| "Se borró la clave guardada; se usará la variable de entorno.".into()),
    })
}

/// Cuenta del llavero donde vive la clave privada Ed25519 que firma los
/// checkpoints. Es de la organización, no del perfil.
const CHECKPOINT_KEY_ACCOUNT: &str = "ai-audit-signing-key";

#[tauri::command]
async fn get_ai_checkpoint_key_state(
    state: State<'_, AppState>,
) -> Result<AiCheckpointKeyState, String> {
    match read_secret(&state, CHECKPOINT_KEY_ACCOUNT).await {
        Ok(Some(private_key)) => match signing_key_from_hex(&private_key) {
            Ok(signing) => Ok(AiCheckpointKeyState {
                stored: true,
                public_key: Some(verifying_key_hex(&signing)),
                warning: None,
            }),
            Err(error) => Ok(AiCheckpointKeyState {
                stored: false,
                public_key: None,
                warning: Some(format!("La clave guardada no es válida: {error}")),
            }),
        },
        Ok(None) => Ok(AiCheckpointKeyState {
            stored: false,
            public_key: None,
            warning: None,
        }),
        Err(error) => Ok(AiCheckpointKeyState {
            stored: false,
            public_key: None,
            warning: Some(format!("El llavero no está disponible ({error}).")),
        }),
    }
}

/// Guarda la clave privada Ed25519 en el llavero. Se valida antes de escribir
/// y nunca se devuelve al WebView: solo su clave pública.
#[tauri::command]
async fn set_ai_checkpoint_key(
    state: State<'_, AppState>,
    private_key: String,
) -> Result<AiCheckpointKeyState, String> {
    let private_key = private_key.trim();
    if private_key.is_empty() {
        return Err("La clave privada está vacía.".into());
    }
    let signing = signing_key_from_hex(private_key)
        .map_err(|error| format!("La clave privada no es válida: {error}"))?;
    let public_key = verifying_key_hex(&signing);

    write_secret(&state, CHECKPOINT_KEY_ACCOUNT, private_key)
        .await
        .map_err(|error| format!("No se pudo guardar la clave en el llavero: {error}"))?;

    Ok(AiCheckpointKeyState {
        stored: true,
        public_key: Some(public_key),
        warning: None,
    })
}

#[tauri::command]
async fn delete_ai_checkpoint_key(
    state: State<'_, AppState>,
) -> Result<AiCheckpointKeyState, String> {
    delete_secret(&state, CHECKPOINT_KEY_ACCOUNT).await;

    Ok(AiCheckpointKeyState {
        stored: false,
        public_key: None,
        warning: None,
    })
}

/// Firma el estado actual del registro, escribe el checkpoint junto a los
/// datos de la app y devuelve su ruta y JSON. El archivo debe archivarse fuera
/// de la máquina; el checkpoint no impide reescribir el registro, lo delata.
#[tauri::command]
async fn create_ai_checkpoint(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<AiCheckpointView, String> {
    let private_key = read_secret(&state, CHECKPOINT_KEY_ACCOUNT)
        .await
        .map_err(|error| format!("No se pudo leer la clave de firma del llavero: {error}"))?
        .ok_or_else(|| {
            "No hay clave de firma guardada. Genera una con `sqlide-audit keygen` y \
             pégala en «Clave de firma»."
                .to_string()
        })?;
    let signing = signing_key_from_hex(&private_key)
        .map_err(|error| format!("La clave de firma guardada no es válida: {error}"))?;

    let snapshot = state
        .ai_audit
        .snapshot()
        .map_err(|error| error.to_string())?;
    let checkpoint =
        AuditCheckpoint::create(&snapshot, &signing).map_err(|error| error.to_string())?;
    let json = serde_json::to_string_pretty(&checkpoint).map_err(|error| error.to_string())?;

    let dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let path = dir.join(format!("ai-checkpoint-{stamp}.json"));
    std::fs::write(&path, &json).map_err(|error| error.to_string())?;

    Ok(AiCheckpointView {
        path: path.to_string_lossy().to_string(),
        version: checkpoint.version,
        created_at: checkpoint.created_at,
        entries: checkpoint.entries,
        last_hash: checkpoint.last_hash,
        public_key: checkpoint.public_key,
        json,
    })
}

/// Verifica un checkpoint pegado en la UI: firma, clave esperada (si se da) y
/// que el registro actual conserve la entrada anclada.
#[tauri::command]
async fn verify_ai_checkpoint(
    state: State<'_, AppState>,
    checkpoint: String,
    public_key: Option<String>,
) -> Result<AiCheckpointVerify, String> {
    let parsed: AuditCheckpoint = serde_json::from_str(&checkpoint)
        .map_err(|error| format!("El checkpoint no es JSON válido: {error}"))?;

    match public_key
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty())
    {
        Some(expected) => parsed
            .verify_with_key(expected)
            .map_err(|error| error.to_string())?,
        None => parsed.verify().map_err(|error| error.to_string())?,
    }

    let snapshot = state
        .ai_audit
        .snapshot()
        .map_err(|error| error.to_string())?;
    let anchor = if parsed.entries == 0 {
        None
    } else {
        state
            .ai_audit
            .hash_at(parsed.entries - 1)
            .map_err(|error| error.to_string())?
    };

    parsed
        .verify_against(&snapshot, anchor.as_deref())
        .map_err(|error| error.to_string())?;

    Ok(AiCheckpointVerify {
        entries: parsed.entries,
        current_entries: snapshot.report.total,
        public_key: parsed.public_key,
        created_at: parsed.created_at,
    })
}

/// Copia el registro JSONL al directorio de datos de la app y devuelve la ruta.
#[tauri::command]
async fn export_ai_audit(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let dest = dir.join(format!("ai-audit-{stamp}.jsonl"));

    state
        .ai_audit
        .export_to(&dest)
        .map(|path| path.to_string_lossy().to_string())
        .map_err(|error| error.to_string())
}

async fn ensure_ai_session(state: &AppState, connection_id: &str) -> Result<(), String> {
    if state.ai.lock().await.contains_key(connection_id) {
        return Ok(());
    }

    let policy = load_ai_policy(state, connection_id).await?;
    state
        .ai
        .lock()
        .await
        .entry(connection_id.to_string())
        .or_insert_with(|| Governance::new(policy));

    Ok(())
}

async fn load_ai_policy(state: &AppState, connection_id: &str) -> Result<AiPolicy, String> {
    match state
        .store
        .get_setting(&ai_policy_key(connection_id))
        .await
        .map_err(String::from)?
    {
        Some(raw) => serde_json::from_str(&raw)
            .map_err(|error| format!("política de IA inválida para '{connection_id}': {error}")),
        None => Ok(AiPolicy::default()),
    }
}

fn ai_policy_key(connection_id: &str) -> String {
    format!("ai_policy:{connection_id}")
}

async fn record_ai_event(
    state: &AppState,
    event: &str,
    preview: &AiPreview,
    sql: Option<String>,
    detail: Option<String>,
    elapsed_ms: Option<u64>,
) -> Result<(), String> {
    let entry = AuditEntry {
        timestamp: now_rfc3339(),
        connection_id: preview.connection_id.clone(),
        event: event.to_string(),
        mode: preview.mode.label().to_string(),
        destination: preview.destination.clone(),
        payload_hash: preview.payload_hash.clone(),
        redactions: preview.payload.redactions.clone(),
        prompt: Some(preview.payload.prompt.clone()),
        sql,
        detail,
        elapsed_ms,
        prev_hash: String::new(),
        entry_hash: String::new(),
    };

    state
        .ai_audit
        .append(&entry)
        .map_err(|error| format!("no se pudo escribir el registro de IA: {error}"))
}

fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64
}

/// Selecciona el proveedor según la política. La clave se busca primero en el
/// llavero del perfil y, como fallback, en el entorno.
/// `SQLIDE_AI_PROVIDER=echo` permite demostrar la gobernanza sin modelo ni red.
async fn provider_for(
    state: &AppState,
    connection_id: &str,
    policy: &AiPolicy,
) -> Result<Box<dyn AiProvider>, String> {
    if std::env::var("SQLIDE_AI_PROVIDER").as_deref() == Ok("echo") {
        return Ok(Box::new(EchoProvider::default()));
    }

    match policy.mode {
        AiMode::Off => Err("La IA está desactivada para este perfil.".into()),
        AiMode::Local => Ok(Box::new(OllamaProvider::new(
            policy
                .effective_endpoint()
                .ok_or_else(|| "Falta el endpoint local.".to_string())?,
            policy.model.clone().unwrap_or_else(|| "llama3.2".into()),
        ))),
        AiMode::Gateway | AiMode::Cloud => {
            let endpoint = policy
                .effective_endpoint()
                .ok_or_else(|| format!("El modo «{}» requiere endpoint.", policy.mode.label()))?;
            let model = policy
                .model
                .clone()
                .ok_or_else(|| format!("El modo «{}» requiere modelo.", policy.mode.label()))?;

            let api_key = match read_secret(state, &ai_key_account(connection_id)).await {
                Ok(Some(key)) => key,
                Ok(None) | Err(_) => env_api_key().ok_or_else(|| {
                    "Falta la clave del proveedor. Guárdala en el llavero desde el panel \
                     de IA o define SQLIDE_AI_API_KEY (o OPENAI_API_KEY)."
                        .to_string()
                })?,
            };

            Ok(Box::new(OpenAiProvider::new(endpoint, api_key, model)))
        }
    }
}

fn env_api_key() -> Option<String> {
    std::env::var("SQLIDE_AI_API_KEY")
        .or_else(|_| std::env::var("OPENAI_API_KEY"))
        .ok()
        .filter(|key| !key.trim().is_empty())
}

fn ai_key_account(connection_id: &str) -> String {
    format!("ai-key:{connection_id}")
}

/// Resumen compacto del esquema para el contexto de IA. Se acota para no
/// enviar un esquema de 5.000 tablas ni gastar la ventana del modelo, y avisa
/// cuando recorta para que el modelo no invente lo que falta.
fn schema_context(schema: &Schema) -> String {
    const MAX_TABLES: usize = 80;
    const MAX_COLUMNS: usize = 40;
    const MAX_CHARS: usize = 16_000;

    let mut out = String::new();
    let mut included_tables = 0usize;
    let mut truncated = schema.tables.len() > MAX_TABLES;
    let mut columns_truncated = false;

    for table in schema.tables.iter().take(MAX_TABLES) {
        included_tables += 1;
        out.push_str(&table.schema);
        out.push('.');
        out.push_str(&table.name);
        out.push('(');

        for (index, column) in table.columns.iter().take(MAX_COLUMNS).enumerate() {
            if index > 0 {
                out.push_str(", ");
            }
            out.push_str(&column.name);
            out.push(' ');
            out.push_str(&column.data_type);
            if column.primary_key {
                out.push_str(" PK");
            }
            if !column.nullable {
                out.push_str(" NOT NULL");
            }
        }
        if table.columns.len() > MAX_COLUMNS {
            out.push_str(", …");
            columns_truncated = true;
        }

        out.push_str(")\n");
        if out.len() >= MAX_CHARS {
            truncated = true;
            break;
        }
    }

    if truncated {
        out.push_str(&format!(
            "-- esquema truncado: {included_tables} de {} tablas",
            schema.tables.len()
        ));
        if columns_truncated {
            out.push_str(", algunas columnas omitidas");
        }
        out.push('\n');
    } else if columns_truncated {
        out.push_str("-- algunas columnas omitidas\n");
    }

    out
}

async fn open_connection(
    state: &AppState,
    config: ConnectionConfig,
    password: &str,
) -> Result<ConnectionInfo, String> {
    let driver = PostgresDriver::connect(&config, password)
        .await
        .map_err(|e| e.to_string())?;
    let server_version = driver.server_version().await.map_err(|e| e.to_string())?;

    state
        .connections
        .lock()
        .await
        .insert(config.id.clone(), Arc::new(driver));

    Ok(ConnectionInfo {
        id: config.id,
        name: config.name,
        server_version,
    })
}

async fn get_driver(state: &AppState, connection_id: &str) -> Result<Arc<PostgresDriver>, String> {
    state
        .connections
        .lock()
        .await
        .get(connection_id)
        .cloned()
        .ok_or_else(|| format!("conexión '{connection_id}' no encontrada"))
}

async fn write_secret(state: &AppState, account: &str, secret: &str) -> Result<(), String> {
    let store = state.secrets.clone();
    let account = account.to_string();
    let secret = secret.to_string();

    tauri::async_runtime::spawn_blocking(move || store.set(&account, &secret))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

async fn read_secret(state: &AppState, account: &str) -> Result<Option<String>, String> {
    let store = state.secrets.clone();
    let account = account.to_string();

    tauri::async_runtime::spawn_blocking(move || store.get(&account))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

/// Borrado best-effort: si el llavero no está disponible no hay nada que
/// borrar y el flujo del usuario no debe fallar por eso.
async fn delete_secret(state: &AppState, account: &str) {
    let store = state.secrets.clone();
    let target = account.to_string();
    let label = target.clone();

    match tauri::async_runtime::spawn_blocking(move || store.delete(&target)).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!(%error, account = %label, "no se pudo borrar el secreto"),
        Err(error) => tracing::warn!(%error, account = %label, "la tarea de borrado falló"),
    }
}

async fn session_secret(state: &AppState, connection_id: &str) -> Option<String> {
    state
        .session_secrets
        .lock()
        .await
        .get(connection_id)
        .cloned()
}

fn missing_password_message(connection_id: &str) -> String {
    format!(
        "No hay contraseña guardada para '{connection_id}'. Vuelve a conectarte con \
         «Guardar credenciales» o introduce la contraseña manualmente."
    )
}

fn init_state(app: &tauri::AppHandle) -> Result<AppState, Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    let db_path = data_dir.join("sqlide.db");

    let store = match tauri::async_runtime::block_on(SqliteStore::open(&db_path)) {
        Ok(store) => store,
        Err(error) => {
            tracing::error!(
                error = %error,
                path = %db_path.display(),
                "no se pudo abrir la base local; se usa una base efímera"
            );
            tauri::async_runtime::block_on(SqliteStore::open_in_memory())?
        }
    };

    Ok(AppState {
        connections: Mutex::new(HashMap::new()),
        store,
        secrets: KeyringStore::new(),
        session_secrets: Mutex::new(HashMap::new()),
        ai: Mutex::new(HashMap::new()),
        ai_audit: AuditLog::new(data_dir.join("ai-audit.jsonl")),
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    tauri::Builder::default()
        .setup(|app| {
            let state = init_state(app.handle())?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            connect,
            connect_saved,
            disconnect,
            cancel_query,
            list_schema,
            run_query,
            save_connection,
            list_connections,
            delete_connection,
            list_history,
            get_ai_policy,
            set_ai_policy,
            preview_ai_request,
            confirm_ai_request,
            run_ai_request,
            list_ai_audit,
            verify_ai_audit,
            export_ai_audit,
            get_ai_key_state,
            set_ai_key,
            delete_ai_key,
            get_ai_checkpoint_key_state,
            set_ai_checkpoint_key,
            delete_ai_checkpoint_key,
            create_ai_checkpoint,
            verify_ai_checkpoint
        ])
        .run(tauri::generate_context!())
        .expect("error al ejecutar SQL IDE");
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlide_core::Column;

    fn column(name: &str) -> Column {
        Column {
            name: name.into(),
            data_type: "text".into(),
            nullable: true,
            primary_key: false,
        }
    }

    fn table(name: &str, columns: Vec<Column>) -> sqlide_core::Table {
        sqlide_core::Table {
            schema: "public".into(),
            name: name.into(),
            columns,
        }
    }

    #[test]
    fn resumen_incluye_pk_y_not_null() {
        let schema = Schema {
            tables: vec![table(
                "ventas",
                vec![
                    Column {
                        name: "id".into(),
                        data_type: "uuid".into(),
                        nullable: false,
                        primary_key: true,
                    },
                    column("total"),
                ],
            )],
        };

        let context = schema_context(&schema);
        assert!(context.contains("public.ventas(id uuid PK NOT NULL, total text)"));
        assert!(!context.contains("truncado"));
    }

    #[test]
    fn resumen_avisa_cuando_omite_tablas() {
        let tables = (0..85)
            .map(|index| table(&format!("t{index}"), vec![column("id")]))
            .collect();
        let context = schema_context(&Schema { tables });

        assert!(context.contains("public.t79(id text)"));
        assert!(!context.contains("public.t80(id text)"));
        assert!(context.contains("-- esquema truncado: 80 de 85 tablas"));
    }

    #[test]
    fn resumen_avisa_cuando_omite_columnas() {
        let columns = (0..45).map(|index| column(&format!("c{index}"))).collect();
        let context = schema_context(&Schema {
            tables: vec![table("ancha", columns)],
        });

        assert!(context.contains("c39 text"));
        assert!(!context.contains("c40 text"));
        assert!(context.contains("…"));
        assert!(context.contains("-- algunas columnas omitidas"));
    }
}
