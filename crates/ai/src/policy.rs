use serde::{Deserialize, Serialize};

/// Endpoint local por defecto. Ollama escucha aquí si está instalado.
pub const DEFAULT_OLLAMA_URL: &str = "http://127.0.0.1:11434";

/// Modo de IA permitido por un perfil de conexión.
///
/// La política se guarda por conexión para que un analista pueda tener IA
/// local contra el warehouse y IA desactivada contra producción.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AiMode {
    /// Sin proveedor. La UI debe decirlo antes de escribir una pregunta.
    Off,
    /// Ollama u otro modelo en la máquina. Nada sale a Internet.
    Local,
    /// Gateway corporativo (Azure OpenAI, Vertex, Bedrock o proxy propio).
    Gateway,
    /// API externa con clave propia del usuario.
    Cloud,
}

impl AiMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "desactivada",
            Self::Local => "local",
            Self::Gateway => "gateway",
            Self::Cloud => "cloud",
        }
    }

    /// `true` si el modo puede enviar texto a un proceso o servicio externo.
    /// Local también lo hace (a Ollama), aunque no salga de la máquina.
    pub fn uses_provider(self) -> bool {
        !matches!(self, Self::Off)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiPolicy {
    pub mode: AiMode,
    /// URL del proveedor. Obligatoria en `gateway` y `cloud`; opcional en
    /// `local` (por defecto, Ollama en `127.0.0.1:11434`).
    #[serde(default)]
    pub endpoint: Option<String>,
    /// Modelo a usar. Si falta, el proveedor elige su valor por defecto.
    #[serde(default)]
    pub model: Option<String>,
    /// Enviar filas de muestra. Nunca se activa solo: es una decisión explícita
    /// del analista y se puede bloquear desde la política de equipo.
    #[serde(default)]
    pub allow_samples: bool,
}

impl Default for AiPolicy {
    fn default() -> Self {
        Self {
            mode: AiMode::Off,
            endpoint: None,
            model: None,
            allow_samples: false,
        }
    }
}

impl AiPolicy {
    pub fn off() -> Self {
        Self::default()
    }

    pub fn local(endpoint: Option<String>, model: Option<String>) -> Self {
        Self {
            mode: AiMode::Local,
            endpoint,
            model,
            allow_samples: false,
        }
    }

    /// Valida que la política se pueda ejecutar. La app falla cerrada: si la
    /// política no es válida, no se llama a ningún proveedor.
    pub fn validate(&self) -> Result<(), String> {
        match self.mode {
            AiMode::Off => Ok(()),
            AiMode::Local => Ok(()),
            AiMode::Gateway | AiMode::Cloud => {
                if self
                    .endpoint
                    .as_deref()
                    .map(str::trim)
                    .is_none_or(str::is_empty)
                {
                    return Err(format!(
                        "El modo «{}» requiere un endpoint configurado.",
                        self.mode.label()
                    ));
                }
                if self
                    .model
                    .as_deref()
                    .map(str::trim)
                    .is_none_or(str::is_empty)
                {
                    return Err(format!(
                        "El modo «{}» requiere un modelo configurado.",
                        self.mode.label()
                    ));
                }
                Ok(())
            }
        }
    }

    /// Destino legible para la vista previa y el registro de auditoría.
    pub fn destination(&self) -> String {
        match self.mode {
            AiMode::Off => "ninguno (IA desactivada)".to_string(),
            AiMode::Local => format!(
                "local:{}",
                self.endpoint
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .unwrap_or(DEFAULT_OLLAMA_URL)
            ),
            AiMode::Gateway => format!(
                "gateway:{}",
                self.endpoint.as_deref().unwrap_or("(sin endpoint)").trim()
            ),
            AiMode::Cloud => format!(
                "cloud:{}",
                self.endpoint.as_deref().unwrap_or("(sin endpoint)").trim()
            ),
        }
    }

    /// Endpoint efectivo después de aplicar el valor por defecto de Ollama.
    pub fn effective_endpoint(&self) -> Option<String> {
        match self.mode {
            AiMode::Off => None,
            AiMode::Local => Some(
                self.endpoint
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .unwrap_or(DEFAULT_OLLAMA_URL)
                    .to_string(),
            ),
            AiMode::Gateway | AiMode::Cloud => self
                .endpoint
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToString::to_string),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn por_defecto_la_ia_esta_desactivada() {
        let policy = AiPolicy::default();
        assert_eq!(policy.mode, AiMode::Off);
        assert!(!policy.mode.uses_provider());
        assert!(policy.validate().is_ok());
        assert!(!policy.allow_samples);
    }

    #[test]
    fn cloud_sin_endpoint_falla_cerrado() {
        let policy = AiPolicy {
            mode: AiMode::Cloud,
            endpoint: None,
            model: Some("gpt-4.1-mini".into()),
            allow_samples: false,
        };
        assert!(policy.validate().is_err());
        assert!(policy.effective_endpoint().is_none());
    }

    #[test]
    fn cloud_sin_modelo_falla_cerrado() {
        let policy = AiPolicy {
            mode: AiMode::Cloud,
            endpoint: Some("https://api.openai.com/v1".into()),
            model: None,
            allow_samples: false,
        };
        assert!(policy.validate().is_err());
    }

    #[test]
    fn local_usa_ollama_por_defecto() {
        let policy = AiPolicy::local(None, Some("llama3.2".into()));
        assert_eq!(
            policy.effective_endpoint().as_deref(),
            Some(DEFAULT_OLLAMA_URL)
        );
        assert_eq!(policy.destination(), format!("local:{DEFAULT_OLLAMA_URL}"));
    }

    #[test]
    fn gateway_expone_su_destino_sin_credenciales() {
        let policy = AiPolicy {
            mode: AiMode::Gateway,
            endpoint: Some("https://ai.corp.example/v1".into()),
            model: Some("gpt-4o".into()),
            allow_samples: false,
        };
        assert_eq!(policy.destination(), "gateway:https://ai.corp.example/v1");
    }
}
