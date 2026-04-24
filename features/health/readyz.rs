use app_state::{JetStream, RedisPool};
use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};
use bb8_redis::redis;
use postgresql::PgPool;
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub(crate) struct ReadyzResponse {
    pub ready: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

async fn check(pg: &PgPool, redis_pool: &RedisPool, js: &JetStream) -> Result<(), &'static str> {
    let pg_f = async {
        let conn = pg.get().await.map_err(|_| "postgres_pool")?;
        conn.query_one("SELECT 1", &[])
            .await
            .map_err(|_| "postgres")
    };
    let redis_f = async {
        let mut conn = redis_pool.get().await.map_err(|_| "redis_pool")?;
        redis::cmd("PING")
            .query_async::<String>(&mut *conn)
            .await
            .map_err(|_| "redis")
    };
    let nats_f = async {
        js.context()
            .get_stream(js.stream_name())
            .await
            .map_err(|_| "nats")
    };

    let (pg_r, redis_r, nats_r) = tokio::join!(pg_f, redis_f, nats_f);
    pg_r?;
    redis_r?;
    nats_r?;
    Ok(())
}

#[utoipa::path(
    get,
    path = "/readyz",
    operation_id = "readyz",
    tag = "health",
    responses(
        (status = 200, description = "依赖可用", body = ReadyzResponse),
        (status = 503, description = "依赖不可用", body = ReadyzResponse),
    ),
)]
pub(crate) async fn handler(
    State(pg): State<PgPool>,
    State(redis): State<RedisPool>,
    State(js): State<JetStream>,
) -> impl IntoResponse {
    match check(&pg, &redis, &js).await {
        Ok(()) => Json(ReadyzResponse {
            ready: true,
            reason: None,
        })
        .into_response(),
        Err(reason) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ReadyzResponse {
                ready: false,
                reason: Some(reason.into()),
            }),
        )
            .into_response(),
    }
}
