use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures_util::TryStreamExt;
use sqlx::postgres::{PgConnectOptions, PgPool, PgPoolOptions, PgRow};
use sqlx::{Column as SqlxColumn, Row, TypeInfo};
use tokio::sync::mpsc;
use url::Url;

use sqlide_core::{
    Column, ConnectionConfig, CoreError, Driver, ExecOptions, QuerySummary, ResultBatch, Schema,
    Table,
};

/// Driver de PostgreSQL basado en `sqlx`.
pub struct PostgresDriver {
    pool: PgPool,
    /// Pool de una sola conexión dedicado a cancelar. Va aparte del pool de
    /// consultas para que `pg_cancel_backend` no espere a que se libere una
    /// conexión ocupada por la propia consulta que se quiere cancelar.
    cancel_pool: PgPool,
    /// `application_name` único de esta conexión. Se usa como salvaguarda al
    /// cancelar: solo se cancela un backend que sea de esta app y esté activo,
    /// así un PID reciclado no mata la consulta de otro usuario.
    app_name: String,
    /// PID del backend que está ejecutando la consulta en curso (0 si no hay).
    active_pid: AtomicI32,
    /// Marca que la próxima cancelación viene del usuario (y no del timeout).
    cancel_requested: AtomicBool,
}

impl PostgresDriver {
    /// Abre el pool y aplica los ajustes de sesión.
    ///
    /// La contraseña se recibe como argumento y nunca se guarda en la
    /// configuración ni en los logs.
    pub async fn connect(cfg: &ConnectionConfig, password: &str) -> Result<Self, CoreError> {
        let url = build_url(cfg, password)?;
        let app_name = format!("sqlide-{}", uuid::Uuid::new_v4().simple());

        // `application_name`, timeout y solo lectura se envían como parámetros
        // de arranque (`options`), no con `SET` sobre el pool: `SET` solo afecta
        // a la conexión que lo ejecuta, y el pool abre hasta 5. Así la garantía
        // de solo lectura y el timeout valen para todas.
        let base = base_options(&url, &app_name)?;

        let pool = PgPoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(10))
            .connect_with(query_options(base.clone(), cfg.read_only))
            .await
            .map_err(|e| CoreError::Connection(sanitize(e)))?;

        let cancel_pool = PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(cancel_options(base))
            .await
            .map_err(|e| CoreError::Connection(sanitize(e)))?;

        Ok(Self {
            pool,
            cancel_pool,
            app_name,
            active_pid: AtomicI32::new(0),
            cancel_requested: AtomicBool::new(false),
        })
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn server_version(&self) -> Result<String, CoreError> {
        sqlx::query_scalar::<_, String>("SHOW server_version")
            .fetch_one(&self.pool)
            .await
            .map_err(|e| CoreError::Query(sanitize(e)))
    }
}

#[async_trait]
impl Driver for PostgresDriver {
    async fn introspect(&self) -> Result<Schema, CoreError> {
        let rows = sqlx::query(
            r#"
            SELECT
                c.table_schema,
                c.table_name,
                c.column_name,
                c.data_type,
                c.is_nullable,
                COALESCE(pk.is_pk, false) AS is_pk
            FROM information_schema.columns c
            LEFT JOIN (
                SELECT tc.table_schema, tc.table_name, kcu.column_name, true AS is_pk
                FROM information_schema.table_constraints tc
                JOIN information_schema.key_column_usage kcu
                  ON tc.constraint_name = kcu.constraint_name
                 AND tc.table_schema = kcu.table_schema
                WHERE tc.constraint_type = 'PRIMARY KEY'
            ) pk
              ON pk.table_schema = c.table_schema
             AND pk.table_name = c.table_name
             AND pk.column_name = c.column_name
            WHERE c.table_schema NOT IN ('pg_catalog', 'information_schema')
            ORDER BY c.table_schema, c.table_name, c.ordinal_position
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| CoreError::Query(sanitize(e)))?;

        let mut tables: Vec<Table> = Vec::new();

        for row in rows {
            let schema: String = row
                .try_get("table_schema")
                .map_err(|e| CoreError::Query(e.to_string()))?;
            let table_name: String = row
                .try_get("table_name")
                .map_err(|e| CoreError::Query(e.to_string()))?;
            let column = Column {
                name: row
                    .try_get("column_name")
                    .map_err(|e| CoreError::Query(e.to_string()))?,
                data_type: row
                    .try_get("data_type")
                    .map_err(|e| CoreError::Query(e.to_string()))?,
                nullable: row
                    .try_get::<String, _>("is_nullable")
                    .map(|v| v == "YES")
                    .unwrap_or(true),
                primary_key: row.try_get::<bool, _>("is_pk").unwrap_or(false),
            };

            if let Some(existing) = tables
                .iter_mut()
                .find(|t| t.schema == schema && t.name == table_name)
            {
                existing.columns.push(column);
            } else {
                tables.push(Table {
                    schema,
                    name: table_name,
                    columns: vec![column],
                });
            }
        }

        Ok(Schema { tables })
    }

    async fn execute(
        &self,
        sql: &str,
        opts: &ExecOptions,
        out: mpsc::Sender<ResultBatch>,
    ) -> Result<QuerySummary, CoreError> {
        let started = Instant::now();
        let batch_size = opts.batch_size.max(1);

        // Conexión exclusiva: el PID del backend tiene que ser estable durante
        // toda la consulta para poder cancelarla desde otra conexión.
        let mut conn = self
            .pool
            .acquire()
            .await
            .map_err(|e| CoreError::Query(sanitize(e)))?;

        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *conn)
            .await
            .map_err(|e| CoreError::Query(sanitize(e)))?;

        self.cancel_requested.store(false, Ordering::SeqCst);
        self.active_pid.store(pid, Ordering::SeqCst);
        let _active = ActiveQuery::new(&self.active_pid, &self.cancel_requested);

        let mut rows = sqlx::query(sql).fetch(&mut *conn);
        let mut columns: Option<Vec<String>> = None;
        let mut batch: Vec<Vec<serde_json::Value>> = Vec::with_capacity(batch_size);
        let mut total: u64 = 0;
        let mut truncated = false;
        let mut cancelled = false;

        loop {
            let row = match rows.try_next().await {
                Ok(Some(row)) => row,
                Ok(None) => break,
                Err(error) if self.is_user_cancel(&error) => {
                    cancelled = true;
                    break;
                }
                Err(error) => return Err(CoreError::Query(sanitize(error))),
            };

            if total >= opts.max_rows {
                truncated = true;
                break;
            }

            if columns.is_none() {
                columns = Some(row.columns().iter().map(|c| c.name().to_string()).collect());
            }

            let values = (0..row.columns().len())
                .map(|i| pg_value_to_json(&row, i))
                .collect();

            batch.push(values);
            total += 1;

            if batch.len() >= batch_size {
                let cols = columns.clone().unwrap_or_default();
                let chunk = ResultBatch {
                    columns: cols,
                    rows: std::mem::take(&mut batch),
                };
                if out.send(chunk).await.is_err() {
                    break;
                }
            }
        }

        if !batch.is_empty() {
            let chunk = ResultBatch {
                columns: columns.unwrap_or_default(),
                rows: batch,
            };
            let _ = out.send(chunk).await;
        }

        Ok(QuerySummary {
            rows_returned: total,
            elapsed_ms: started.elapsed().as_millis() as u64,
            truncated,
            cancelled,
        })
    }

    async fn cancel(&self) -> Result<(), CoreError> {
        let pid = self.active_pid.load(Ordering::SeqCst);
        if pid == 0 {
            // No hay consulta en curso: cancelar es un no-op, no un error.
            return Ok(());
        }

        self.cancel_requested.store(true, Ordering::SeqCst);

        // Se comprueba `application_name` y `state` para no cancelar un PID
        // reciclado por otro cliente. Si la consulta ya terminó no hay fila.
        let cancelled: Option<bool> = sqlx::query_scalar(
            r#"
            SELECT pg_cancel_backend(pid)
            FROM pg_stat_activity
            WHERE pid = $1
              AND application_name = $2
              AND state = 'active'
            "#,
        )
        .bind(pid)
        .bind(&self.app_name)
        .fetch_optional(&self.cancel_pool)
        .await
        .map_err(|e| CoreError::Query(sanitize(e)))?;

        if cancelled != Some(true) {
            // Llegó tarde: la consulta ya no está activa. Se limpia la marca
            // para que no se confunda con el timeout de la siguiente.
            self.cancel_requested.store(false, Ordering::SeqCst);
            tracing::debug!(pid, "la consulta ya había terminado al cancelar");
        }

        Ok(())
    }
}

impl PostgresDriver {
    fn is_user_cancel(&self, error: &sqlx::Error) -> bool {
        // 57014 = query_canceled. Lo comparten la cancelación del usuario y el
        // statement_timeout; la marca distingue una de otra.
        error
            .as_database_error()
            .and_then(|db| db.code())
            .as_deref()
            == Some("57014")
            && self.cancel_requested.load(Ordering::SeqCst)
    }
}

/// Limpia el PID y la marca de cancelación al salir de `execute`, incluso si
/// retorna antes por un error.
struct ActiveQuery<'a> {
    pid: &'a AtomicI32,
    cancel_requested: &'a AtomicBool,
}

impl<'a> ActiveQuery<'a> {
    fn new(pid: &'a AtomicI32, cancel_requested: &'a AtomicBool) -> Self {
        Self {
            pid,
            cancel_requested,
        }
    }
}

impl Drop for ActiveQuery<'_> {
    fn drop(&mut self) {
        self.pid.store(0, Ordering::SeqCst);
        self.cancel_requested.store(false, Ordering::SeqCst);
    }
}

/// Timeout de sentencia por defecto.
///
/// TODO: leerlo de `ConnectionConfig`/`ExecOptions`; los parámetros de arranque
/// son fijos por conexión, así que un valor por consulta exige `SET LOCAL`
/// dentro de una transacción.
fn timeout_ms() -> u64 {
    30_000
}

fn base_options(url: &str, app_name: &str) -> Result<PgConnectOptions, CoreError> {
    Ok(PgConnectOptions::from_str(url)
        .map_err(|e| CoreError::Connection(sanitize(e)))?
        .application_name(app_name))
}

fn query_options(base: PgConnectOptions, read_only: bool) -> PgConnectOptions {
    let mut options = base.options([("statement_timeout", timeout_ms().to_string())]);
    if read_only {
        options = options.options([("default_transaction_read_only", "on")]);
    }
    options
}

fn cancel_options(base: PgConnectOptions) -> PgConnectOptions {
    base.options([("statement_timeout", "5000")])
}

fn build_url(cfg: &ConnectionConfig, password: &str) -> Result<String, CoreError> {
    let mut url =
        Url::parse("postgres://localhost").map_err(|e| CoreError::Connection(e.to_string()))?;

    url.set_host(Some(&cfg.host))
        .map_err(|_| CoreError::Connection("host inválido".into()))?;
    url.set_port(Some(cfg.port))
        .map_err(|_| CoreError::Connection("puerto inválido".into()))?;
    url.set_username(&cfg.username)
        .map_err(|_| CoreError::Connection("usuario inválido".into()))?;
    url.set_password(Some(password))
        .map_err(|_| CoreError::Connection("contraseña inválida".into()))?;
    url.set_path(&format!("/{}", cfg.database));

    if let Some(mode) = &cfg.ssl_mode {
        url.query_pairs_mut().append_pair("sslmode", mode);
    }

    Ok(url.to_string())
}

/// Convierte una columna de Postgres a JSON para el grid.
///
/// TODO: cubrir arrays, enums, rangos y tipos compuestos. Por ahora los
/// tipos no soportados se devuelven como `null` en lugar de romper la fila.
fn pg_value_to_json(row: &PgRow, idx: usize) -> serde_json::Value {
    use serde_json::Value;

    let type_name = row.column(idx).type_info().name();

    macro_rules! get {
        ($ty:ty) => {
            row.try_get::<Option<$ty>, _>(idx).ok().flatten()
        };
    }

    match type_name {
        "BOOL" => get!(bool).map(Value::Bool).unwrap_or(Value::Null),
        "INT2" => get!(i16)
            .map(|v| Value::Number(v.into()))
            .unwrap_or(Value::Null),
        "INT4" => get!(i32)
            .map(|v| Value::Number(v.into()))
            .unwrap_or(Value::Null),
        "INT8" => get!(i64)
            .map(|v| Value::Number(v.into()))
            .unwrap_or(Value::Null),
        "FLOAT4" => get!(f32)
            .and_then(|v| serde_json::Number::from_f64(v as f64))
            .map(Value::Number)
            .unwrap_or(Value::Null),
        "FLOAT8" => get!(f64)
            .and_then(serde_json::Number::from_f64)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        "NUMERIC" => get!(sqlx::types::BigDecimal)
            .map(|v| Value::String(v.to_string()))
            .unwrap_or(Value::Null),
        "JSON" | "JSONB" => get!(serde_json::Value).unwrap_or(Value::Null),
        "UUID" => get!(uuid::Uuid)
            .map(|v| Value::String(v.to_string()))
            .unwrap_or(Value::Null),
        "DATE" => get!(chrono::NaiveDate)
            .map(|v| Value::String(v.to_string()))
            .unwrap_or(Value::Null),
        "TIME" => get!(chrono::NaiveTime)
            .map(|v| Value::String(v.to_string()))
            .unwrap_or(Value::Null),
        "TIMESTAMP" => get!(chrono::NaiveDateTime)
            .map(|v| Value::String(v.to_string()))
            .unwrap_or(Value::Null),
        "TIMESTAMPTZ" => get!(chrono::DateTime<chrono::Utc>)
            .map(|v| Value::String(v.to_rfc3339()))
            .unwrap_or(Value::Null),
        "BYTEA" => get!(Vec<u8>)
            .map(|v| Value::String(format!("\\x{}", hex(&v))))
            .unwrap_or(Value::Null),
        _ => get!(String).map(Value::String).unwrap_or(Value::Null),
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// TODO: redactar credenciales si `sqlx` las incluye en el mensaje.
fn sanitize(err: sqlx::Error) -> String {
    err.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "postgres://analyst:secret@db.example:5432/analytics?sslmode=require";

    /// El modo solo lectura y el timeout deben viajar en los parámetros de
    /// arranque, para que los reciba *cada* conexión del pool. Con `SET` sobre
    /// el pool solo se configuraba una de las cinco.
    #[test]
    fn solo_lectura_y_timeout_van_en_los_parametros_de_arranque() {
        let base = base_options(URL, "sqlide-test").expect("URL válida");

        assert_eq!(base.get_application_name(), Some("sqlide-test"));
        assert_eq!(base.get_database(), Some("analytics"));
        assert_eq!(base.get_username(), "analyst");

        let read_only = query_options(base.clone(), true);
        let opts = read_only.get_options().expect("hay opciones");
        assert!(opts.contains("statement_timeout=30000"), "{opts}");
        assert!(opts.contains("default_transaction_read_only=on"), "{opts}");

        let writable = query_options(base, false);
        let opts = writable.get_options().expect("hay opciones");
        assert!(!opts.contains("default_transaction_read_only"), "{opts}");
    }

    /// El pool de cancelación no hereda el modo solo lectura, pero sí un
    /// timeout corto para que cancelar nunca se quede colgado.
    #[test]
    fn el_pool_de_cancelacion_tiene_timeout_corto() {
        let options = cancel_options(base_options(URL, "sqlide-test").expect("URL válida"));
        let opts = options.get_options().expect("hay opciones");
        assert_eq!(opts, "-c statement_timeout=5000");
    }

    /// Al terminar (o fallar) una consulta se limpian PID y marca; si no, una
    /// cancelación tardía podría matar la consulta siguiente o un PID reciclado.
    #[test]
    fn el_guard_limpia_pid_y_marca_al_salir() {
        let pid = AtomicI32::new(4242);
        let flag = AtomicBool::new(true);

        {
            let _guard = ActiveQuery::new(&pid, &flag);
            assert_eq!(pid.load(Ordering::SeqCst), 4242);
        }

        assert_eq!(pid.load(Ordering::SeqCst), 0);
        assert!(!flag.load(Ordering::SeqCst));
    }
}
