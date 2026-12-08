use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Value};
use tokio::sync::mpsc;

use crate::{build_prompt, AiCapabilities, AiChunk, AiError, AiProvider, AiRequest};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .unwrap_or_default()
}

/// Proveedor local compatible con Ollama (`/api/generate`).
#[derive(Debug, Clone)]
pub struct OllamaProvider {
    client: reqwest::Client,
    base_url: String,
    model: String,
}

impl OllamaProvider {
    pub fn new(base_url: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            client: http_client(),
            base_url: base_url.into().trim_end_matches('/').to_string(),
            model: model.into(),
        }
    }
}

#[async_trait]
impl AiProvider for OllamaProvider {
    fn capabilities(&self) -> AiCapabilities {
        AiCapabilities {
            streaming: false,
            local: true,
        }
    }

    async fn complete(
        &self,
        req: AiRequest,
        out: mpsc::Sender<AiChunk>,
    ) -> Result<String, AiError> {
        let response = self
            .client
            .post(format!("{}/api/generate", self.base_url))
            .json(&json!({
                "model": self.model,
                "prompt": build_prompt(&req),
                "stream": false,
            }))
            .send()
            .await
            .map_err(|error| AiError::Other(format!("no se pudo contactar con Ollama: {error}")))?;

        if !response.status().is_success() {
            return Err(AiError::Other(format!(
                "Ollama respondió con estado {}",
                response.status()
            )));
        }

        let body: Value = response
            .json()
            .await
            .map_err(|error| AiError::Other(format!("respuesta inválida de Ollama: {error}")))?;

        let text = body
            .get("response")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| AiError::Other("Ollama no devolvió SQL".into()))?
            .to_string();

        let _ = out
            .send(AiChunk {
                text: text.clone(),
                done: true,
            })
            .await;

        Ok(text)
    }
}

/// Proveedor compatible con la API de chat de OpenAI. Sirve tanto para cloud
/// (api.openai.com, Anthropic vía proxy, etc.) como para un gateway corporativo.
#[derive(Debug, Clone)]
pub struct OpenAiProvider {
    client: reqwest::Client,
    base_url: String,
    api_key: String,
    model: String,
}

impl OpenAiProvider {
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Self {
        Self {
            client: http_client(),
            base_url: base_url.into().trim_end_matches('/').to_string(),
            api_key: api_key.into(),
            model: model.into(),
        }
    }
}

#[async_trait]
impl AiProvider for OpenAiProvider {
    fn capabilities(&self) -> AiCapabilities {
        AiCapabilities {
            streaming: false,
            local: false,
        }
    }

    async fn complete(
        &self,
        req: AiRequest,
        out: mpsc::Sender<AiChunk>,
    ) -> Result<String, AiError> {
        let response = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .bearer_auth(&self.api_key)
            .json(&json!({
                "model": self.model,
                "temperature": 0,
                "messages": [
                    { "role": "user", "content": build_prompt(&req) }
                ],
            }))
            .send()
            .await
            .map_err(|error| {
                AiError::Other(format!("no se pudo contactar con el proveedor: {error}"))
            })?;

        if !response.status().is_success() {
            return Err(AiError::Other(format!(
                "el proveedor respondió con estado {}",
                response.status()
            )));
        }

        let body: Value = response.json().await.map_err(|error| {
            AiError::Other(format!("respuesta inválida del proveedor: {error}"))
        })?;

        let text = body
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| AiError::Other("el proveedor no devolvió SQL".into()))?
            .to_string();

        let _ = out
            .send(AiChunk {
                text: text.clone(),
                done: true,
            })
            .await;

        Ok(text)
    }
}

/// Proveedor determinista para demos y pruebas. No hace red y devuelve el SQL
/// configurado, así se puede validar toda la gobernanza sin depender de un
/// modelo real.
#[derive(Debug, Clone)]
pub struct EchoProvider {
    pub response: String,
}

impl Default for EchoProvider {
    fn default() -> Self {
        Self {
            response: "SELECT 1 AS demo;".to_string(),
        }
    }
}

#[async_trait]
impl AiProvider for EchoProvider {
    fn capabilities(&self) -> AiCapabilities {
        AiCapabilities {
            streaming: true,
            local: true,
        }
    }

    async fn complete(
        &self,
        _req: AiRequest,
        out: mpsc::Sender<AiChunk>,
    ) -> Result<String, AiError> {
        let _ = out
            .send(AiChunk {
                text: self.response.clone(),
                done: true,
            })
            .await;
        Ok(self.response.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::governance::{Governance, PayloadInput};
    use crate::policy::AiPolicy;
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Servidor HTTP mínimo: acepta una petición, guarda lo recibido y responde
    /// el cuerpo indicado. Suficiente para probar los clientes sin red externa.
    async fn spawn_mock(body: &'static str) -> (String, Arc<Mutex<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let captured = Arc::new(Mutex::new(String::new()));
        let captured_clone = Arc::clone(&captured);

        tokio::spawn(async move {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let mut buffer = vec![0u8; 65_536];
            let read = socket.read(&mut buffer).await.unwrap_or(0);
            *captured_clone.lock().unwrap() = String::from_utf8_lossy(&buffer[..read]).to_string();

            let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(response.as_bytes()).await;
        });

        (format!("http://{address}"), captured)
    }

    #[tokio::test]
    async fn ollama_devuelve_el_sql_del_mock() {
        let (url, captured) = spawn_mock(r#"{"response":"SELECT 42;"}"#).await;
        let provider = OllamaProvider::new(&url, "llama3.2");
        let (tx, _rx) = mpsc::channel(4);

        let sql = provider
            .complete(
                AiRequest {
                    prompt: "la respuesta".into(),
                    schema_context: "public.t(id)".into(),
                    dialect: "postgres".into(),
                },
                tx,
            )
            .await
            .unwrap();

        assert_eq!(sql, "SELECT 42;");
        let request = captured.lock().unwrap().clone();
        assert!(request.contains("POST /api/generate"));
        assert!(request.contains("llama3.2"));
    }

    #[tokio::test]
    async fn openai_envia_bearer_y_parsea_choices() {
        let (url, captured) =
            spawn_mock(r#"{"choices":[{"message":{"content":"SELECT 7;"}}]}"#).await;
        let provider = OpenAiProvider::new(&url, "clave-de-prueba", "gpt-4.1-mini");
        let (tx, _rx) = mpsc::channel(4);

        let sql = provider
            .complete(
                AiRequest {
                    prompt: "siete".into(),
                    schema_context: "public.t(id)".into(),
                    dialect: "postgres".into(),
                },
                tx,
            )
            .await
            .unwrap();

        assert_eq!(sql, "SELECT 7;");
        let request = captured.lock().unwrap().clone();
        assert!(request.contains("POST /chat/completions"));
        assert!(request.contains("Bearer clave-de-prueba"));
    }

    #[tokio::test]
    async fn gobernanza_completa_preview_confirmacion_y_envio() {
        let (url, _captured) = spawn_mock(r#"{"response":"SELECT count(*) FROM ventas;"}"#).await;
        let policy = AiPolicy::local(Some(url.clone()), Some("llama3.2".into()));
        let mut governance = Governance::new(policy);
        let input = PayloadInput {
            connection_id: "pg-local".into(),
            prompt: "¿cuántas ventas hay? escribe a ana@example.com".into(),
            schema_context: "public.ventas(id, total)".into(),
            sample_rows: None,
        };

        let preview = governance.preview(&input);
        assert!(preview.allowed);
        assert!(preview.requires_confirmation);
        assert!(!preview.payload.prompt.contains("ana@example.com"));

        // Sin confirmar, la capa de aplicación no debe llamar al proveedor.
        assert!(!governance.is_confirmed("pg-local", &preview.payload_hash));

        governance
            .confirm("pg-local", &preview.payload_hash)
            .unwrap();
        let confirmed = governance.preview(&input);
        assert!(!confirmed.requires_confirmation);

        let provider = OllamaProvider::new(url, "llama3.2");
        let (tx, _rx) = mpsc::channel(4);
        let sql = provider
            .complete(
                AiRequest {
                    prompt: confirmed.payload.prompt.clone(),
                    schema_context: confirmed.payload.schema_context.clone(),
                    dialect: "postgres".into(),
                },
                tx,
            )
            .await
            .unwrap();

        assert_eq!(sql, "SELECT count(*) FROM ventas;");
    }

    #[tokio::test]
    async fn echo_provider_no_necesita_red() {
        let provider = EchoProvider {
            response: "SELECT 1;".into(),
        };
        let (tx, mut rx) = mpsc::channel(4);
        let sql = provider
            .complete(
                AiRequest {
                    prompt: "uno".into(),
                    schema_context: String::new(),
                    dialect: "postgres".into(),
                },
                tx,
            )
            .await
            .unwrap();

        assert_eq!(sql, "SELECT 1;");
        let chunk = rx.recv().await.unwrap();
        assert!(chunk.done);
    }
}
