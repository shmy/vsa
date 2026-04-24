use std::sync::LazyLock;
use std::time::Instant;

use app_state::{JetStream, RedisPool};
use axum::{Json, extract::State};
use postgresql::PgPool;
use serde::Serialize;
use utoipa::ToSchema;

static PROCESS_START: LazyLock<Instant> = LazyLock::new(Instant::now);

/// 进程级信息（不访问外部依赖）。
#[derive(Serialize, ToSchema)]
pub(crate) struct HealthzProcess {
    /// 自进程启动以来的秒数（取整）。
    pub uptime_seconds: u64,
}

/// 部署/构建侧元数据（来自环境变量，未设置则省略）。
#[derive(Serialize, ToSchema)]
pub(crate) struct HealthzBuild {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_tag: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct HealthzPostgres {
    pub size: u32,
    pub num_idle: u32,
    pub max_connections: u32,
    /// 连接池是否已开始关闭（如 graceful shutdown 期间）。
    pub is_closed: bool,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct HealthzRedis {
    pub connections: u32,
    pub idle_connections: u32,
    pub max_size: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_idle: Option<u32>,
    pub get_timed_out: u64,
    pub pending_gets: u64,
    pub get_wait_time_ms: u128,
}

/// 来自 NATS 客户端缓存的 `INFO`（与当前连接一致，非实时 RPC）。
#[derive(Serialize, ToSchema)]
pub(crate) struct HealthzNats {
    pub stream_name: String,
    pub jetstream: bool,
    pub server_id: String,
    pub server_name: String,
    pub server_version: String,
    pub lame_duck_mode: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cluster: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct HealthzResponse {
    pub process: HealthzProcess,
    pub build: HealthzBuild,
    pub postgres: HealthzPostgres,
    pub redis: HealthzRedis,
    pub nats: HealthzNats,
}

#[utoipa::path(
    get,
    path = "/healthz",
    operation_id = "healthz",
    tag = "health",
    responses((status = 200, body = HealthzResponse)),
)]
pub(crate) async fn handler(
    State(pg): State<PgPool>,
    State(redis): State<RedisPool>,
    State(js): State<JetStream>,
) -> Json<HealthzResponse> {
    let config = pg.config();
    let postgres_state = pg.state();
    let postgres_size = postgres_state.connections;
    let postgres_num_idle = postgres_state.idle_connections;
    let postgres_max_connections = config.max_size;

    let redis_state = redis.state();
    let redis_cfg = redis.config();
    let st = &redis_state.statistics;

    let nats_info = js.client().server_info();

    Json(HealthzResponse {
        process: HealthzProcess {
            uptime_seconds: PROCESS_START.elapsed().as_secs(),
        },
        build: HealthzBuild {
            image_tag: std::env::var("IMAGE_TAG").ok(),
        },
        postgres: HealthzPostgres {
            size: postgres_size,
            num_idle: postgres_num_idle,
            max_connections: postgres_max_connections,
            is_closed: false,
        },
        redis: HealthzRedis {
            connections: redis_state.connections,
            idle_connections: redis_state.idle_connections,
            max_size: redis_cfg.max_size,
            min_idle: redis_cfg.min_idle,
            get_timed_out: st.get_timed_out,
            pending_gets: st.pending_gets(),
            get_wait_time_ms: st.get_wait_time.as_millis(),
        },
        nats: HealthzNats {
            stream_name: js.stream_name().to_string(),
            jetstream: nats_info.jetstream,
            server_id: nats_info.server_id,
            server_name: nats_info.server_name,
            server_version: nats_info.version,
            lame_duck_mode: nats_info.lame_duck_mode,
            cluster: nats_info.cluster,
            domain: nats_info.domain,
        },
    })
}
