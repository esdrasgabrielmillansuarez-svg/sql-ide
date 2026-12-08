use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::policy::{AiMode, AiPolicy};
use crate::redact::{merge_redactions, redact, Redaction};

/// Datos que el analista quiere enviar. La política decide si se puede.
#[derive(Debug, Clone)]
pub struct PayloadInput {
    pub connection_id: String,
    pub prompt: String,
    pub schema_context: String,
    /// Filas de muestra opcionales. Solo se incluyen si la política lo permite.
    pub sample_rows: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedPayload {
    pub prompt: String,
    pub schema_context: String,
    pub sample_rows: Option<String>,
    pub redactions: Vec<Redaction>,
}

/// Resultado de previsualizar: exactamente lo que saldría de la máquina.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiPreview {
    pub connection_id: String,
    pub allowed: bool,
    pub reason: Option<String>,
    pub mode: AiMode,
    pub destination: String,
    pub payload: PreparedPayload,
    /// Huella del payload redactado. El envío exige confirmar esta huella,
    /// así que si el texto o el esquema cambian hay que volver a previsualizar.
    pub payload_hash: String,
    pub requires_confirmation: bool,
}

/// Máquina de estados de gobernanza por conexión.
///
/// No envía nada: construye la vista previa, exige confirmación y deja que la
/// capa de aplicación llame al proveedor solo cuando `is_confirmed` es cierto.
#[derive(Debug, Clone)]
pub struct Governance {
    policy: AiPolicy,
    /// conexión -> huella confirmada. Se borra al cambiar la política.
    confirmed: HashMap<String, String>,
}

impl Governance {
    pub fn new(policy: AiPolicy) -> Self {
        Self {
            policy,
            confirmed: HashMap::new(),
        }
    }

    pub fn policy(&self) -> &AiPolicy {
        &self.policy
    }

    /// Cambiar la política invalida cualquier confirmación anterior: un
    /// payload aprobado para «local» no debe reutilizarse para «cloud».
    pub fn set_policy(&mut self, policy: AiPolicy) {
        self.policy = policy;
        self.confirmed.clear();
    }

    pub fn preview(&self, input: &PayloadInput) -> AiPreview {
        let policy_error = self.policy.validate().err();
        let mut reason = policy_error.clone();

        if reason.is_none() && !self.policy.mode.uses_provider() {
            reason = Some("La IA está desactivada para este perfil.".to_string());
        }

        let (prompt, prompt_redactions) = redact(&input.prompt);
        let (schema_context, schema_redactions) = redact(&input.schema_context);
        let mut redactions = merge_redactions(prompt_redactions, schema_redactions);

        let sample_rows = if self.policy.allow_samples {
            input.sample_rows.as_deref().map(|rows| {
                let (cleaned, extra) = redact(rows);
                redactions = merge_redactions(redactions.clone(), extra);
                cleaned
            })
        } else {
            None
        };

        let payload_hash = hash_payload(
            &input.connection_id,
            &prompt,
            &schema_context,
            sample_rows.as_deref(),
        );
        let allowed = reason.is_none();
        let requires_confirmation =
            allowed && self.confirmed.get(&input.connection_id) != Some(&payload_hash);

        AiPreview {
            connection_id: input.connection_id.clone(),
            allowed,
            reason,
            mode: self.policy.mode,
            destination: self.policy.destination(),
            payload: PreparedPayload {
                prompt,
                schema_context,
                sample_rows,
                redactions,
            },
            payload_hash,
            requires_confirmation,
        }
    }

    /// Marca como aprobada la huella concreta que el usuario vio.
    pub fn confirm(&mut self, connection_id: &str, payload_hash: &str) -> Result<(), String> {
        if payload_hash.trim().is_empty() {
            return Err("La huella del payload está vacía.".into());
        }
        self.confirmed
            .insert(connection_id.to_string(), payload_hash.to_string());
        Ok(())
    }

    pub fn is_confirmed(&self, connection_id: &str, payload_hash: &str) -> bool {
        self.confirmed.get(connection_id).map(String::as_str) == Some(payload_hash)
    }

    /// Revoca la confirmación de una conexión (al desconectar o al cerrar la
    /// app). La política se conserva.
    pub fn revoke(&mut self, connection_id: &str) {
        self.confirmed.remove(connection_id);
    }
}

fn hash_payload(
    connection_id: &str,
    prompt: &str,
    schema_context: &str,
    sample_rows: Option<&str>,
) -> String {
    let mut hasher = Sha256::new();
    for part in [
        connection_id,
        prompt,
        schema_context,
        sample_rows.unwrap_or(""),
    ] {
        hasher.update(part.as_bytes());
        hasher.update([0u8]);
    }
    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(prompt: &str) -> PayloadInput {
        PayloadInput {
            connection_id: "pg-local".into(),
            prompt: prompt.into(),
            schema_context: "public.ventas(id uuid, total numeric)".into(),
            sample_rows: Some("ana@example.com".into()),
        }
    }

    #[test]
    fn modo_off_bloquea_y_explica() {
        let governance = Governance::new(AiPolicy::default());
        let preview = governance.preview(&input("ventas por mes"));

        assert!(!preview.allowed);
        assert!(preview.reason.unwrap().contains("desactivada"));
        assert!(!preview.requires_confirmation);
        assert_eq!(preview.destination, "ninguno (IA desactivada)");
    }

    #[test]
    fn local_exige_confirmacion_la_primera_vez() {
        let mut governance = Governance::new(AiPolicy::local(None, None));
        let preview = governance.preview(&input("ventas por mes"));

        assert!(preview.allowed);
        assert!(preview.requires_confirmation);

        governance
            .confirm("pg-local", &preview.payload_hash)
            .unwrap();
        let second = governance.preview(&input("ventas por mes"));
        assert!(!second.requires_confirmation);
        assert!(governance.is_confirmed("pg-local", &second.payload_hash));
    }

    #[test]
    fn cambiar_texto_invalida_la_confirmacion() {
        let mut governance = Governance::new(AiPolicy::local(None, None));
        let first = governance.preview(&input("ventas por mes"));
        governance.confirm("pg-local", &first.payload_hash).unwrap();

        let changed = governance.preview(&input("ventas por trimestre"));
        assert!(changed.requires_confirmation);
        assert_ne!(first.payload_hash, changed.payload_hash);
    }

    #[test]
    fn cambiar_politica_borra_confirmaciones() {
        let mut governance = Governance::new(AiPolicy::local(None, None));
        let preview = governance.preview(&input("ventas"));
        governance
            .confirm("pg-local", &preview.payload_hash)
            .unwrap();

        governance.set_policy(AiPolicy {
            mode: AiMode::Gateway,
            endpoint: Some("https://ai.corp.example/v1".into()),
            model: Some("gpt-4o".into()),
            allow_samples: false,
        });

        let after = governance.preview(&input("ventas"));
        assert!(after.requires_confirmation);
    }

    #[test]
    fn muestras_van_redactadas_y_solo_si_se_permiten() {
        let mut policy = AiPolicy::local(None, None);
        policy.allow_samples = false;
        let governance = Governance::new(policy);
        let preview = governance.preview(&input("ventas"));
        assert!(preview.payload.sample_rows.is_none());

        let mut policy = AiPolicy::local(None, None);
        policy.allow_samples = true;
        let governance = Governance::new(policy);
        let preview = governance.preview(&input("ventas"));
        assert_eq!(preview.payload.sample_rows.as_deref(), Some("<email>"));
        assert!(preview
            .payload
            .redactions
            .iter()
            .any(|r| r.kind == "email" && r.count == 1));
    }

    #[test]
    fn el_hash_cubre_la_conexion() {
        let governance = Governance::new(AiPolicy::local(None, None));
        let mut other = input("ventas");
        other.connection_id = "pg-prod".into();

        assert_ne!(
            governance.preview(&input("ventas")).payload_hash,
            governance.preview(&other).payload_hash
        );
    }

    #[test]
    fn la_vista_previa_serializa_en_camel_case_para_la_ui() {
        let governance = Governance::new(AiPolicy::local(None, None));
        let json = serde_json::to_value(governance.preview(&input("ventas"))).unwrap();

        assert!(json.get("connectionId").is_some());
        assert!(json.get("payloadHash").is_some());
        assert!(json.get("requiresConfirmation").is_some());
        assert!(json.pointer("/payload/schemaContext").is_some());
        assert!(json.pointer("/payload/sampleRows").is_some());
    }
}
