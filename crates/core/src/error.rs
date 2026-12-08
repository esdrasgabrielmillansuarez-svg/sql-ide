#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("conexión: {0}")]
    Connection(String),
    #[error("consulta: {0}")]
    Query(String),
    #[error("no soportado: {0}")]
    Unsupported(String),
    #[error("{0}")]
    Other(String),
}
