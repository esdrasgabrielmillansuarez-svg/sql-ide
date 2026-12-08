//! Persistencia local del IDE: perfiles de conexión e historial de consultas.
//!
//! El historial nunca guarda resultados, solo el SQL ejecutado y sus métricas.
//! Las contraseñas **no** se almacenan aquí: viven en el llavero del sistema
//! (ver el crate `sqlide-secrets`).

use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex;

use async_trait::async_trait;
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sqlide_core::{ConnectionConfig, Dialect};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};

/// Marca de tiempo en RFC 3339 con milisegundos y sufijo `Z`.
pub fn now_rfc3339() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    pub connection_id: String,
    pub sql: String,
    pub executed_at: String,
    pub elapsed_ms: u64,
    pub rows: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewHistoryEntry {
    pub connection_id: String,
    pub sql: String,
    pub executed_at: String,
    pub elapsed_ms: u64,
    pub rows: u64,
}

#[async_trait]
pub trait HistoryStore: Send + Sync {
    async fn record(&self, entry: NewHistoryEntry) -> Result<HistoryEntry, StorageError>;
    async fn recent(&self, limit: u32) -> Result<Vec<HistoryEntry>, StorageError>;
}

#[async_trait]
pub trait ProfileStore: Send + Sync {
    async fn upsert_profile(&self, config: &ConnectionConfig) -> Result<(), StorageError>;
    async fn list_profiles(&self) -> Result<Vec<ConnectionConfig>, StorageError>;
    async fn get_profile(&self, id: &str) -> Result<Option<ConnectionConfig>, StorageError>;
    async fn delete_profile(&self, id: &str) -> Result<(), StorageError>;
}

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("no se pudo acceder a la base local: {0}")]
    Database(#[from] sqlx::Error),
    #[error("no se pudo preparar el directorio de datos: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

impl From<StorageError> for String {
    fn from(error: StorageError) -> Self {
        error.to_string()
    }
}

/// Almacén SQLite local (perfiles + historial).
///
/// Se abre con una sola conexión: el patrón de acceso es de escritorio, con
/// pocas consultas y sin contención.
#[derive(Debug, Clone)]
pub struct SqliteStore {
    pool: SqlitePool,
}

impl SqliteStore {
    pub async fn open(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal);

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await?;

        let store = Self { pool };
        store.migrate().await?;
        Ok(store)
    }

    /// Base efímera, útil en pruebas y como último recurso si el directorio de
    /// datos no está disponible.
    pub async fn open_in_memory() -> Result<Self, StorageError> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().in_memory(true))
            .await?;

        let store = Self { pool };
        store.migrate().await?;
        Ok(store)
    }

    async fn migrate(&self) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS connections (
                id          TEXT PRIMARY KEY,
                name        TEXT NOT NULL,
                dialect     TEXT NOT NULL,
                host        TEXT NOT NULL,
                port        INTEGER NOT NULL,
                database    TEXT NOT NULL,
                username    TEXT NOT NULL,
                ssl_mode    TEXT,
                read_only   INTEGER NOT NULL,
                updated_at  TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS history (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                connection_id  TEXT NOT NULL,
                sql            TEXT NOT NULL,
                executed_at    TEXT NOT NULL,
                elapsed_ms     INTEGER NOT NULL,
                rows           INTEGER NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        sqlx::query("CREATE INDEX IF NOT EXISTS idx_history_recent ON history(id DESC)")
            .execute(&self.pool)
            .await?;

        // Ajustes por perfil, incluida la política de IA. Se guarda como JSON
        // opaco: el crate de almacenamiento no necesita conocer su forma.
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS settings (
                key         TEXT PRIMARY KEY,
                value       TEXT NOT NULL,
                updated_at  TEXT NOT NULL
            )
            "#,
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn get_setting(&self, key: &str) -> Result<Option<String>, StorageError> {
        let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|row| row.get("value")))
    }

    pub async fn set_setting(&self, key: &str, value: &str) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            INSERT INTO settings (key, value, updated_at)
            VALUES (?, ?, ?)
            ON CONFLICT(key) DO UPDATE SET
                value = excluded.value,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(key)
        .bind(value)
        .bind(now_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete_setting(&self, key: &str) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM settings WHERE key = ?")
            .bind(key)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

#[async_trait]
impl ProfileStore for SqliteStore {
    async fn upsert_profile(&self, config: &ConnectionConfig) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            INSERT INTO connections
                (id, name, dialect, host, port, database, username, ssl_mode, read_only, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                dialect = excluded.dialect,
                host = excluded.host,
                port = excluded.port,
                database = excluded.database,
                username = excluded.username,
                ssl_mode = excluded.ssl_mode,
                read_only = excluded.read_only,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(&config.id)
        .bind(&config.name)
        .bind(dialect_to_str(config.dialect))
        .bind(&config.host)
        .bind(i64::from(config.port))
        .bind(&config.database)
        .bind(&config.username)
        .bind(config.ssl_mode.as_deref())
        .bind(i64::from(config.read_only))
        .bind(now_rfc3339())
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    async fn list_profiles(&self) -> Result<Vec<ConnectionConfig>, StorageError> {
        let rows = sqlx::query(
            r#"
            SELECT id, name, dialect, host, port, database, username, ssl_mode, read_only
            FROM connections
            ORDER BY name COLLATE NOCASE
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        rows.iter().map(row_to_config).collect()
    }

    async fn get_profile(&self, id: &str) -> Result<Option<ConnectionConfig>, StorageError> {
        let row = sqlx::query(
            r#"
            SELECT id, name, dialect, host, port, database, username, ssl_mode, read_only
            FROM connections
            WHERE id = ?
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        row.as_ref().map(row_to_config).transpose()
    }

    async fn delete_profile(&self, id: &str) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM connections WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

#[async_trait]
impl HistoryStore for SqliteStore {
    async fn record(&self, entry: NewHistoryEntry) -> Result<HistoryEntry, StorageError> {
        let result = sqlx::query(
            r#"
            INSERT INTO history (connection_id, sql, executed_at, elapsed_ms, rows)
            VALUES (?, ?, ?, ?, ?)
            "#,
        )
        .bind(&entry.connection_id)
        .bind(&entry.sql)
        .bind(&entry.executed_at)
        .bind(entry.elapsed_ms as i64)
        .bind(entry.rows as i64)
        .execute(&self.pool)
        .await?;

        Ok(HistoryEntry {
            id: result.last_insert_rowid(),
            connection_id: entry.connection_id,
            sql: entry.sql,
            executed_at: entry.executed_at,
            elapsed_ms: entry.elapsed_ms,
            rows: entry.rows,
        })
    }

    async fn recent(&self, limit: u32) -> Result<Vec<HistoryEntry>, StorageError> {
        let rows = sqlx::query(
            r#"
            SELECT id, connection_id, sql, executed_at, elapsed_ms, rows
            FROM history
            ORDER BY id DESC
            LIMIT ?
            "#,
        )
        .bind(i64::from(limit.clamp(1, 500)))
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .iter()
            .map(|row| HistoryEntry {
                id: row.get("id"),
                connection_id: row.get("connection_id"),
                sql: row.get("sql"),
                executed_at: row.get("executed_at"),
                elapsed_ms: row.get::<i64, _>("elapsed_ms").max(0) as u64,
                rows: row.get::<i64, _>("rows").max(0) as u64,
            })
            .collect())
    }
}

fn row_to_config(row: &sqlx::sqlite::SqliteRow) -> Result<ConnectionConfig, StorageError> {
    let dialect: String = row.get("dialect");
    Ok(ConnectionConfig {
        id: row.get("id"),
        name: row.get("name"),
        dialect: dialect_from_str(&dialect)
            .ok_or_else(|| StorageError::Other(format!("dialecto desconocido: {dialect}")))?,
        host: row.get("host"),
        port: row.get::<i64, _>("port").clamp(0, u16::MAX as i64) as u16,
        database: row.get("database"),
        username: row.get("username"),
        ssl_mode: row.get("ssl_mode"),
        read_only: row.get::<i64, _>("read_only") != 0,
    })
}

fn dialect_to_str(dialect: Dialect) -> &'static str {
    match dialect {
        Dialect::Postgres => "postgres",
        Dialect::MySql => "mysql",
        Dialect::SqlServer => "sqlserver",
        Dialect::Snowflake => "snowflake",
        Dialect::BigQuery => "bigquery",
    }
}

fn dialect_from_str(value: &str) -> Option<Dialect> {
    match value {
        "postgres" => Some(Dialect::Postgres),
        "mysql" => Some(Dialect::MySql),
        "sqlserver" => Some(Dialect::SqlServer),
        "snowflake" => Some(Dialect::Snowflake),
        "bigquery" => Some(Dialect::BigQuery),
        _ => None,
    }
}

/// Implementación en memoria para pruebas y para el modo sin persistencia.
#[derive(Default)]
pub struct InMemoryHistory {
    next_id: AtomicI64,
    entries: Mutex<Vec<HistoryEntry>>,
}

impl InMemoryHistory {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl HistoryStore for InMemoryHistory {
    async fn record(&self, entry: NewHistoryEntry) -> Result<HistoryEntry, StorageError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let stored = HistoryEntry {
            id,
            connection_id: entry.connection_id,
            sql: entry.sql,
            executed_at: entry.executed_at,
            elapsed_ms: entry.elapsed_ms,
            rows: entry.rows,
        };
        self.entries
            .lock()
            .map_err(|_| StorageError::Other("historial bloqueado".into()))?
            .push(stored.clone());
        Ok(stored)
    }

    async fn recent(&self, limit: u32) -> Result<Vec<HistoryEntry>, StorageError> {
        let entries = self
            .entries
            .lock()
            .map_err(|_| StorageError::Other("historial bloqueado".into()))?;
        Ok(entries.iter().rev().take(limit as usize).cloned().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(id: &str) -> ConnectionConfig {
        ConnectionConfig {
            id: id.to_string(),
            name: format!("Conexión {id}"),
            dialect: Dialect::Postgres,
            host: "localhost".into(),
            port: 5432,
            database: "analytics".into(),
            username: "analyst".into(),
            ssl_mode: Some("prefer".into()),
            read_only: true,
        }
    }

    fn entry(sql: &str) -> NewHistoryEntry {
        NewHistoryEntry {
            connection_id: "pg-local".into(),
            sql: sql.into(),
            executed_at: now_rfc3339(),
            elapsed_ms: 12,
            rows: 3,
        }
    }

    #[tokio::test]
    async fn profile_roundtrip() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        assert!(store.list_profiles().await.unwrap().is_empty());

        store.upsert_profile(&config("pg-local")).await.unwrap();
        let profiles = store.list_profiles().await.unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].name, "Conexión pg-local");
        assert_eq!(profiles[0].port, 5432);
        assert!(profiles[0].read_only);

        // El upsert actualiza, no duplica.
        let mut updated = config("pg-local");
        updated.name = "Producción".into();
        updated.read_only = false;
        store.upsert_profile(&updated).await.unwrap();

        let profiles = store.list_profiles().await.unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].name, "Producción");
        assert!(!profiles[0].read_only);

        store.delete_profile("pg-local").await.unwrap();
        assert!(store.get_profile("pg-local").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn history_is_ordered_newest_first() {
        let store = SqliteStore::open_in_memory().await.unwrap();

        for sql in ["select 1", "select 2", "select 3"] {
            store.record(entry(sql)).await.unwrap();
        }

        let recent = store.recent(2).await.unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].sql, "select 3");
        assert_eq!(recent[1].sql, "select 2");
    }

    #[tokio::test]
    async fn history_survives_reopen() {
        let dir = std::env::temp_dir().join(format!("sqlide-test-{}", now_rfc3339()));
        let path = dir.join("sqlide.db");

        {
            let store = SqliteStore::open(&path).await.unwrap();
            store.record(entry("select 42")).await.unwrap();
        }

        let reopened = SqliteStore::open(&path).await.unwrap();
        let recent = reopened.recent(10).await.unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].rows, 3);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn settings_guardan_politica_y_se_borran() {
        let store = SqliteStore::open_in_memory().await.unwrap();
        assert!(store
            .get_setting("ai_policy:pg-local")
            .await
            .unwrap()
            .is_none());

        store
            .set_setting("ai_policy:pg-local", r#"{"mode":"local"}"#)
            .await
            .unwrap();
        assert_eq!(
            store
                .get_setting("ai_policy:pg-local")
                .await
                .unwrap()
                .as_deref(),
            Some(r#"{"mode":"local"}"#)
        );

        // Upsert, no duplicado.
        store
            .set_setting("ai_policy:pg-local", r#"{"mode":"off"}"#)
            .await
            .unwrap();
        assert_eq!(
            store
                .get_setting("ai_policy:pg-local")
                .await
                .unwrap()
                .as_deref(),
            Some(r#"{"mode":"off"}"#)
        );

        store.delete_setting("ai_policy:pg-local").await.unwrap();
        assert!(store
            .get_setting("ai_policy:pg-local")
            .await
            .unwrap()
            .is_none());
    }
}
