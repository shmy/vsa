use std::fmt::Debug;

use axum::extract::FromRef;
pub use http_client::HttpClient;
pub use jwt::{TokenBundle, TokenHelper, TokenRealm};
pub use nats_client::JetStream;
pub use postgresql::PgPool;
pub use redis_client::RedisPool;
pub use s3::S3;

#[derive(Clone, FromRef)]
pub struct AppState {
    pub pg: PgPool,
    pub redis: RedisPool,
    pub js: JetStream,
    pub token_bundle: TokenBundle,
    pub http_client: HttpClient,
    pub s3: S3,
}

impl Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState").finish()
    }
}
