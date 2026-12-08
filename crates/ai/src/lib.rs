//! Capa de IA del IDE.
//!
//! El orden de los módulos refleja la prioridad del producto:
//!
//! 1. [`policy`]: qué proveedor está permitido para cada perfil.
//! 2. [`redact`]: qué se elimina antes de construir el payload.
//! 3. [`audit`]: qué queda registrado y cómo se exporta.
//! 4. [`governance`]: une lo anterior y exige vista previa + confirmación.
//! 5. [`providers`]: clientes concretos (Ollama local y API compatible OpenAI).
//!
//! Un proveedor nunca se llama directamente desde la UI: pasa por
//! [`governance::Governance`], que aplica la política y deja rastro.

pub mod audit;
pub mod checkpoint;
pub mod governance;
pub mod policy;
pub mod providers;
pub mod redact;

pub use audit::{AuditEntry, AuditError, AuditLog, AuditSnapshot, VerifyReport, GENESIS_HASH};
pub use checkpoint::{
    generate_signing_key, signing_key_from_hex, signing_key_to_hex, verifying_key_hex,
    AuditCheckpoint, CheckpointError, CHECKPOINT_VERSION,
};
pub use governance::{AiPreview, Governance, PayloadInput, PreparedPayload};
pub use policy::{AiMode, AiPolicy};
pub use redact::{redact, Redaction};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

/// Petición mínima que se envía a un proveedor de IA.
///
/// La construcción del contexto (esquema, redacción de PII, vista previa)
/// vive en la capa de aplicación; el proveedor solo recibe el payload final.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiRequest {
    pub prompt: String,
    pub schema_context: String,
    pub dialect: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiChunk {
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCapabilities {
    pub streaming: bool,
    pub local: bool,
}

#[async_trait]
pub trait AiProvider: Send + Sync {
    fn capabilities(&self) -> AiCapabilities;

    /// Genera una respuesta y, si hay streaming, la emite por `out`.
    async fn complete(&self, req: AiRequest, out: mpsc::Sender<AiChunk>)
        -> Result<String, AiError>;
}

#[derive(Debug, thiserror::Error)]
pub enum AiError {
    #[error("proveedor de IA no configurado")]
    NotConfigured,
    #[error("la política del perfil no permite usar IA")]
    BlockedByPolicy,
    #[error("el payload cambió desde la vista previa; vuelve a previsualizar")]
    PreviewOutdated,
    #[error("{0}")]
    Other(String),
}

/// Proveedor inerte: permite arrancar la app sin configurar IA.
pub struct DisabledProvider;

#[async_trait]
impl AiProvider for DisabledProvider {
    fn capabilities(&self) -> AiCapabilities {
        AiCapabilities {
            streaming: false,
            local: true,
        }
    }

    async fn complete(
        &self,
        _req: AiRequest,
        _out: mpsc::Sender<AiChunk>,
    ) -> Result<String, AiError> {
        Err(AiError::NotConfigured)
    }
}

/// Prompt común para cualquier proveedor. Mantenerlo en un solo sitio evita
/// que Ollama y el proveedor cloud respondan con formatos distintos.
pub(crate) fn build_prompt(req: &AiRequest) -> String {
    format!(
        "Eres un asistente SQL para {dialect}. Responde solo con SQL válido, sin \
         explicaciones ni bloques de código.\n\nEsquema disponible:\n{schema}\n\n\
         Petición del analista:\n{prompt}",
        dialect = req.dialect,
        schema = req.schema_context,
        prompt = req.prompt,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_incluye_dialecto_esquema_y_peticion() {
        let prompt = build_prompt(&AiRequest {
            prompt: "ventas por mes".into(),
            schema_context: "public.ventas(id, total)".into(),
            dialect: "postgres".into(),
        });

        assert!(prompt.contains("postgres"));
        assert!(prompt.contains("public.ventas"));
        assert!(prompt.contains("ventas por mes"));
    }
}
