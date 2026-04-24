use std::net::SocketAddr;

use app_state::{AppState, HttpClient, RedisPool, TokenHelper, TokenRealm};
use app_state::{PgPool, TokenBundle};
use axum::Router;
use lazy_limit::{Duration, RuleConfig};
use nats_client::{self, NatsConfig};
use order_worker::user_created::UserCreatedContext;
use order_worker::user_logged_in::UserLoggedInContext;
use postgresql::{PostgresqlConfig, connect};
use redis_client::{self, RedisConfig};
use rootcause::{Report, Result, report};
use s3::{S3, S3Config};
use tokio::net::TcpListener;
use tokio::sync::watch::{self, Receiver};

use crate::app::build;
use crate::cli::Cli;
use crate::scheduler;

pub async fn serve(cli: Cli) -> Result<()> {
    let listener = TcpListener::bind(&cli.listen_addr).await?;
    let addr = listener.local_addr()?;

    let state = {
        let (redis, pg, jetstream, s3) = tokio::try_join!(
            connect_redis(&cli),
            connect_postgresql(&cli),
            connect_nats(&cli),
            connect_s3(&cli),
        )?;
        AppState {
            pg,
            redis,
            js: jetstream,
            token_bundle: TokenBundle::new(
                TokenHelper::new(
                    TokenRealm::User,
                    cli.jwt_secret.clone(),
                    cli.access_token_ttl.duration().as_secs(),
                    cli.refresh_token_ttl.duration().as_secs(),
                ),
                TokenHelper::new(
                    TokenRealm::Manager,
                    cli.jwt_secret.clone(),
                    cli.access_token_ttl.duration().as_secs(),
                    cli.refresh_token_ttl.duration().as_secs(),
                ),
            ),
            http_client: HttpClient::default(),
            s3,
        }
    };
    migration::run_migrations(&state.pg).await?;

    let app = build(
        state.clone(),
        cli.request_timeout.duration(),
        cli.scalar_ui_enabled,
    );

    tracing::info!("🚀 Server is running on http://{addr}");

    let shutdown = ShutdownCoordinator::new();

    let server_fut = tokio::spawn(start_http_server(listener, app, shutdown.subscribe()));
    let background_fut = tokio::spawn(start_background_tasks(
        cli.server_master,
        state.clone(),
        shutdown.subscribe(),
    ));
    let jetstream_fut = tokio::spawn(start_jetstream_consumers(
        state.clone(),
        shutdown.subscribe(),
    ));
    shutdown_signal().await;
    shutdown.broadcast_shutdown();

    let (http_join, bg_join, jetstream_join) =
        tokio::join!(server_fut, background_fut, jetstream_fut);
    join_task("HTTP server", http_join)?;
    join_task("Background tasks", bg_join)?;
    join_task("JetStream consumers", jetstream_join)?;

    tracing::info!("Draining NATS connection...");
    if let Err(e) = state.js.client().drain().await {
        tracing::warn!(error = %e, "NATS drain failed");
    }

    tracing::info!("Closing database pool...");
    tracing::info!("Dropping AppState instance...");
    drop(state);
    tracing::info!("👋 Goodbye!");
    Ok(())
}

async fn start_http_server(listener: TcpListener, app: Router, rx: Receiver<bool>) -> Result<()> {
    lazy_limit::init_rate_limiter!(
        default: RuleConfig::new(Duration::seconds(1), 24),
        routes: [
            // ("/api/v1/auth/send_code", RuleConfig::new(Duration::minutes(1), 3)),
        ]
    )
    .await;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        until_shutdown(rx).await;
        tracing::info!("HTTP server draining connections...");
    })
    .await?;
    Ok(())
}

async fn start_background_tasks(
    server_master: bool,
    state: AppState,
    rx: Receiver<bool>,
) -> Result<()> {
    scheduler::start(server_master, state, until_shutdown(rx)).await?;
    Ok(())
}

async fn start_jetstream_consumers(state: AppState, rx: Receiver<bool>) -> Result<()> {
    let js = state.js;
    let pg = state.pg;
    tokio::try_join!(
        order_worker::user_created::run(
            js.clone(),
            UserCreatedContext { pg: pg.clone() },
            rx.clone()
        ),
        order_worker::user_logged_in::run(js, UserLoggedInContext { pg }, rx.clone()),
    )?;
    Ok(())
}

fn join_task(
    name: &'static str,
    join: std::result::Result<std::result::Result<(), Report>, tokio::task::JoinError>,
) -> Result<()> {
    match join {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(e),
        Err(e) => {
            if e.is_panic() {
                std::panic::resume_unwind(e.into_panic());
            }
            Err(report!("{name} task join failed: {e}"))
        }
    }
}

async fn connect_redis(cli: &Cli) -> Result<RedisPool> {
    let redis = redis_client::connect(RedisConfig {
        url: cli.redis_url.clone(),
        max_size: cli.redis_max_size,
        min_idle: cli.redis_min_idle,
        connection_timeout: cli.redis_connection_timeout.duration(),
        max_lifetime: cli.redis_max_lifetime.duration(),
        idle_timeout: cli.redis_idle_timeout.duration(),
    })
    .await?;
    Ok(redis)
}

async fn connect_nats(cli: &Cli) -> Result<app_state::JetStream> {
    let js = nats_client::connect(NatsConfig {
        url: cli.nats_url.clone(),
        username: cli.nats_user.clone(),
        password: cli.nats_password.clone(),
        stream_name: cli.nats_jetstream_stream.clone(),
        stream_subjects: cli.nats_jetstream_subjects.clone(),
    })
    .await?;
    Ok(js)
}

async fn connect_postgresql(cli: &Cli) -> Result<PgPool> {
    connect(PostgresqlConfig {
        url: cli.database_url.clone(),
        max_connections: cli.database_max_connections,
        min_connections: cli.database_min_connections,
        max_lifetime: cli.database_max_lifetime.duration(),
        idle_timeout: cli.database_idle_timeout.duration(),
        connection_timeout: cli.database_connection_timeout.duration(),
    })
    .await
}

async fn connect_s3(cli: &Cli) -> Result<S3> {
    S3::try_new(S3Config {
        endpoint: &cli.s3_endpoint,
        domain: &cli.s3_domain,
        bucket: &cli.s3_bucket,
        secret_id: &cli.s3_secret_id,
        secret_key: &cli.s3_secret_key,
    })
    .await
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
        tracing::warn!("Received Ctrl+C");
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal;
        use tracing::warn;

        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
        warn!("Received SIGTERM");
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

async fn until_shutdown(mut rx: Receiver<bool>) {
    if *rx.borrow() {
        return;
    }
    let _ = rx.changed().await;
}

struct ShutdownCoordinator {
    tx: watch::Sender<bool>,
}

impl ShutdownCoordinator {
    fn new() -> Self {
        let (tx, _) = watch::channel(false);
        Self { tx }
    }

    fn subscribe(&self) -> Receiver<bool> {
        self.tx.subscribe()
    }

    fn broadcast_shutdown(&self) {
        let _ = self.tx.send(true);
    }
}
