use async_trait::async_trait;
use tokio::sync::mpsc;

use crate::error::CoreError;
use crate::model::{ExecOptions, QuerySummary, ResultBatch, Schema};

/// Contrato que debe implementar cada motor de base de datos.
///
/// El objetivo es que la UI y el motor de consultas no sepan si hablan
/// con Postgres, MySQL o Snowflake: solo con este trait.
#[async_trait]
pub trait Driver: Send + Sync {
    /// Lee tablas, columnas, tipos y claves primarias.
    async fn introspect(&self) -> Result<Schema, CoreError>;

    /// Ejecuta SQL y envía los resultados por lotes a `out`.
    async fn execute(
        &self,
        sql: &str,
        opts: &ExecOptions,
        out: mpsc::Sender<ResultBatch>,
    ) -> Result<QuerySummary, CoreError>;

    /// Cancela la consulta en curso, si el motor lo permite.
    async fn cancel(&self) -> Result<(), CoreError>;
}
