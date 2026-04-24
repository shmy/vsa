use humantime::parse_duration;
use std::{str::FromStr, time::Duration};

use clap::Parser;

#[derive(Clone, Parser)]
#[command(version, about, long_about = None)]
pub struct Cli {
    /// Log level: trace, debug, info, warn, error
    #[arg(long, default_value = "info", env = "LOG_LEVEL")]
    pub log_level: String,

    /// Server instance is master
    #[arg(long, default_value = "false", env = "SERVER_MASTER")]
    pub server_master: bool,

    /// Listen address
    #[arg(long, default_value = "0.0.0.0:8080", env = "LISTEN_ADDR")]
    pub listen_addr: String,

    /// Upper bound for handling one HTTP request (from dispatch until response is ready).
    /// Does not cancel in-flight DB work unless the driver respects task cancellation.
    #[arg(long, default_value = "60s", env = "REQUEST_TIMEOUT")]
    pub request_timeout: HumanDuration,

    /// Database connection DSN url
    #[arg(long, env = "DATABASE_URL")]
    pub database_url: String,

    /// Maximum number of database connections
    #[arg(long, default_value = "200", env = "DATABASE_MAX_CONNECTIONS")]
    pub database_max_connections: u32,

    /// Minimum number of database connections
    #[arg(long, default_value = "1", env = "DATABASE_MIN_CONNECTIONS")]
    pub database_min_connections: u32,

    /// Maximum lifetime of a database connection
    #[arg(long, default_value = "15min", env = "DATABASE_MAX_LIFETIME")]
    pub database_max_lifetime: HumanDuration,

    /// Maximum idle timeout of a database connection
    #[arg(long, default_value = "5min", env = "DATABASE_IDLE_TIMEOUT")]
    pub database_idle_timeout: HumanDuration,

    /// Maximum wait time to connect a database connection
    #[arg(long, default_value = "5s", env = "DATABASE_CONNECTION_TIMEOUT")]
    pub database_connection_timeout: HumanDuration,

    /// Redis connection URL
    #[arg(long, env = "REDIS_URL")]
    pub redis_url: String,

    /// NATS server URL (e.g. nats://127.0.0.1:4222 or demo.nats.io)
    #[arg(long, env = "NATS_URL")]
    pub nats_url: String,

    /// NATS username (optional; if set, `NATS_PASSWORD` must also be set — uses ConnectOptions instead of URL userinfo)
    #[arg(long, env = "NATS_USER")]
    pub nats_user: Option<String>,

    /// NATS password (optional; pair with `NATS_USER`)
    #[arg(long, env = "NATS_PASSWORD")]
    pub nats_password: Option<String>,

    /// JetStream stream name (created if missing at startup)
    #[arg(long, env = "NATS_JETSTREAM_STREAM", default_value = "vsa")]
    pub nats_jetstream_stream: String,

    /// JetStream stream subjects, comma-separated (e.g. `vsa.>,events.>`)
    /// If not set, defaults to `$NATS_JETSTREAM_STREAM.>`
    #[arg(long, env = "NATS_JETSTREAM_SUBJECTS")]
    pub nats_jetstream_subjects: Option<String>,

    /// Maximum number of Redis connections
    #[arg(long, default_value = "500", env = "REDIS_MAX_SIZE")]
    pub redis_max_size: u32,

    /// Minimum number of idle Redis connections
    #[arg(long, default_value = "1", env = "REDIS_MIN_IDLE")]
    pub redis_min_idle: u32,

    /// Redis connection establishment timeout
    #[arg(long, default_value = "10s", env = "REDIS_CONNECTION_TIMEOUT")]
    pub redis_connection_timeout: HumanDuration,

    /// Maximum lifetime of a Redis connection
    #[arg(long, default_value = "15min", env = "REDIS_MAX_LIFETIME")]
    pub redis_max_lifetime: HumanDuration,

    /// Maximum idle timeout of a Redis connection
    #[arg(long, default_value = "5min", env = "REDIS_IDLE_TIMEOUT")]
    pub redis_idle_timeout: HumanDuration,

    /// JWT signing secret
    #[arg(long, env = "JWT_SECRET")]
    pub jwt_secret: String,

    /// Access token TTL
    #[arg(long, default_value = "15min", env = "ACCESS_TOKEN_TTL")]
    pub access_token_ttl: HumanDuration,

    /// Refresh token TTL
    #[arg(long, default_value = "30d", env = "REFRESH_TOKEN_TTL")]
    pub refresh_token_ttl: HumanDuration,

    /// S3 endpoint
    #[arg(long, env = "S3_ENDPOINT")]
    pub s3_endpoint: String,

    /// S3 secret id
    #[arg(long, env = "S3_SECRET_ID")]
    pub s3_secret_id: String,

    /// S3 secret key
    #[arg(long, env = "S3_SECRET_KEY")]
    pub s3_secret_key: String,

    /// S3 bucket
    #[arg(long, env = "S3_BUCKET")]
    pub s3_bucket: String,

    /// S3 domain
    #[arg(long, env = "S3_DOMAIN")]
    pub s3_domain: String,

    /// OTLP endpoint
    #[arg(long, env = "OTLP_ENDPOINT")]
    pub otlp_endpoint: String,

    /// OTLP service name
    #[arg(long, env = "OTLP_SERVICE_NAME")]
    pub otlp_service_name: String,

    /// OTLP metadata
    #[arg(long, env = "OTLP_METADATA")]
    pub otlp_metadata: String,

    /// Scalar ui enabled
    #[arg(long, default_value = "false", env = "SCALAR_UI_ENABLED")]
    pub scalar_ui_enabled: bool,
}

#[derive(Debug, Clone)]
pub struct HumanDuration(Duration);

impl HumanDuration {
    pub fn duration(&self) -> Duration {
        self.0
    }
}

impl FromStr for HumanDuration {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_duration(s)
            .map(HumanDuration)
            .map_err(|e| format!("invalid duration '{}': {}", s, e))
    }
}
