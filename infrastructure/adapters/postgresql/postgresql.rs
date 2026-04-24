use std::time::Duration;

use bb8_postgres::{PostgresConnectionManager, bb8::Pool};
use rootcause::Result;
use tokio_postgres::NoTls;
use tokio_postgres_utils::FromRow;

pub struct PostgresqlConfig {
    pub url: String,
    pub max_connections: u32,
    pub min_connections: u32,
    pub max_lifetime: Duration,
    pub idle_timeout: Duration,
    pub connection_timeout: Duration,
}

pub type PgPool = Pool<PostgresConnectionManager<NoTls>>;

pub async fn connect(config: PostgresqlConfig) -> Result<PgPool> {
    let manager = PostgresConnectionManager::new_from_stringlike(config.url, NoTls)?;
    let pool = Pool::builder()
        .max_size(config.max_connections)
        .min_idle(config.min_connections)
        .connection_timeout(config.connection_timeout)
        .max_lifetime(config.max_lifetime)
        .idle_timeout(config.idle_timeout)
        .build(manager)
        .await?;
    let conn = pool.get().await?;
    let row = conn
        .query_one(
            r#"SELECT version() AS version, current_setting('TimeZone') AS timezone"#,
            &[],
        )
        .await?;
    let info = PostgresqlInfo::from(&row);
    tracing::info!(
        "tokio_postgres: {} connected, timezone: {}",
        info.version,
        info.timezone
    );
    drop(conn);
    Ok(pool)
}

#[derive(FromRow)]
struct PostgresqlInfo {
    version: String,
    timezone: String,
}
