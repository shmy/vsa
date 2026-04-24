use std::time::Duration;

use bb8_redis::{RedisConnectionManager, bb8::Pool, redis};
use rootcause::Result;

pub type RedisPool = Pool<RedisConnectionManager>;

pub struct RedisConfig {
    pub url: String,
    pub max_size: u32,
    pub min_idle: u32,
    pub connection_timeout: Duration,
    pub max_lifetime: Duration,
    pub idle_timeout: Duration,
}

pub async fn connect(config: RedisConfig) -> Result<Pool<RedisConnectionManager>> {
    let manager = RedisConnectionManager::new(config.url)?;
    let pool = Pool::builder()
        .max_size(config.max_size)
        .min_idle(config.min_idle)
        .connection_timeout(config.connection_timeout)
        .max_lifetime(config.max_lifetime)
        .idle_timeout(config.idle_timeout)
        .build(manager)
        .await?;
    print_info(&pool).await?;
    Ok(pool)
}

async fn print_info(pool: &Pool<RedisConnectionManager>) -> Result<()> {
    let mut conn = pool.get().await?;
    let info: String = redis::cmd("INFO")
        .arg("server")
        .query_async(&mut *conn)
        .await?;
    let mut version = String::new();
    let mut mode = String::new();
    let mut os = String::new();
    let mut gcc = String::new();
    let mut bit = String::new();
    for line in info.lines() {
        if line.starts_with("redis_version:") {
            version.push_str(line.trim_start_matches("redis_version:"));
        }
        if line.starts_with("redis_mode:") {
            mode.push_str(line.trim_start_matches("redis_mode:"));
        }
        if line.starts_with("os:") {
            os.push_str(line.trim_start_matches("os:"));
        }
        if line.starts_with("gcc_version:") {
            gcc.push_str(line.trim_start_matches("gcc_version:"));
        }
        if line.starts_with("arch_bits:") {
            bit.push_str(line.trim_start_matches("arch_bits:"));
        }
    }
    tracing::info!(
        "Redis {} ({}) on {}, compiled by gcc ({}) {}-bit",
        version,
        mode,
        os,
        gcc,
        bit
    );
    Ok(())
}
