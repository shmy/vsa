mod postgres {
    use std::time::Duration;

    use migration::run_migrations;
    use postgresql::{PgPool, PostgresqlConfig};
    use testcontainers::{ContainerAsync, ImageExt, runners::AsyncRunner};
    use testcontainers_modules::postgres::Postgres;

    pub struct TestPostgresql {
        container: ContainerAsync<Postgres>,
        dsn_url: String,
    }

    async fn build_postgresql_container() -> TestPostgresql {
        let container = Postgres::default()
            .with_tag("18-alpine")
            .start()
            .await
            .expect("start postgres test container");
        let (host, port) =
            tokio::try_join!(container.get_host(), container.get_host_port_ipv4(5432))
                .expect("resolve postgres container host and port");
        let dsn_url = format!("postgres://postgres:postgres@{host}:{port}/postgres");

        TestPostgresql { container, dsn_url }
    }

    pub async fn build_pg_pool() -> (PgPool, ContainerAsync<Postgres>) {
        let test_database = build_postgresql_container().await;
        let pool = postgresql::connect(PostgresqlConfig {
            url: test_database.dsn_url,
            max_connections: 8,
            min_connections: 1,
            max_lifetime: Duration::from_secs(300),
            idle_timeout: Duration::from_secs(60),
            connection_timeout: Duration::from_secs(5),
        })
        .await
        .expect("connect test postgres");

        run_migrations(&pool).await.expect("run test migrations");
        (pool, test_database.container)
    }
}

mod redis {
    use std::time::Duration;

    use redis_client::{RedisConfig, RedisPool, connect};
    use testcontainers::{ContainerAsync, ImageExt, runners::AsyncRunner};
    use testcontainers_modules::redis::Redis;

    pub struct TestRedis {
        container: ContainerAsync<Redis>,
        dsn_url: String,
    }

    async fn build_redis_container() -> TestRedis {
        let container = Redis::default()
            .with_tag("7-alpine")
            .start()
            .await
            .expect("start redis test container");
        let (host, port) =
            tokio::try_join!(container.get_host(), container.get_host_port_ipv4(6379))
                .expect("resolve postgres container host and port");
        let dsn_url = format!("redis://{host}:{port}/0");
        TestRedis { container, dsn_url }
    }

    pub async fn build_redis_pool() -> (RedisPool, ContainerAsync<Redis>) {
        let test_redis = build_redis_container().await;
        let pool = connect(RedisConfig {
            url: test_redis.dsn_url,
            max_size: 8,
            min_idle: 1,
            connection_timeout: Duration::from_secs(5),
            max_lifetime: Duration::from_secs(300),
            idle_timeout: Duration::from_secs(60),
        })
        .await
        .expect("connect test redis");
        (pool, test_redis.container)
    }
}

mod nats {
    use std::time::Duration;

    use nats_client::{JetStream, NatsConfig};
    use testcontainers::{ContainerAsync, ImageExt, runners::AsyncRunner};
    use testcontainers_modules::nats::{Nats, NatsServerCmd};
    use tokio::net::TcpStream;
    use tokio::time::sleep;

    pub struct TestNats {
        container: ContainerAsync<Nats>,
        dsn_url: String,
    }

    /// 端口映射就绪后，NATS 进程可能尚未监听；并发跑测时易出现 `Connection refused`。
    async fn wait_nats_tcp_ready(addr: &str) {
        for attempt in 0u32..60 {
            match TcpStream::connect(addr).await {
                Ok(_) => return,
                Err(_) => {
                    if attempt + 1 == 60 {
                        panic!("NATS testcontainer did not accept TCP connections in time: {addr}");
                    }
                    sleep(Duration::from_millis(100)).await;
                }
            }
        }
    }

    async fn build_nats_container() -> TestNats {
        let cmd = NatsServerCmd::default().with_jetstream();
        let container = Nats::default()
            .with_tag("2-alpine")
            .with_cmd(&cmd)
            .start()
            .await
            .expect("start nats test container");
        let (host, port) =
            tokio::try_join!(container.get_host(), container.get_host_port_ipv4(4222))
                .expect("resolve nats container host and port");
        let tcp_addr = format!("{host}:{port}");
        wait_nats_tcp_ready(&tcp_addr).await;
        let dsn_url = format!("nats://{tcp_addr}");
        TestNats { container, dsn_url }
    }

    pub async fn build_nats_js() -> (JetStream, ContainerAsync<Nats>) {
        let test_nats = build_nats_container().await;
        let js = nats_client::connect(NatsConfig {
            url: test_nats.dsn_url,
            username: None,
            password: None,
            // 与 `bin/server/cli.rs` 默认 `NATS_JETSTREAM_STREAM` 一致，使 `vsa.*` subject 落在同一 stream。
            stream_name: "vsa".to_string(),
            stream_subjects: None,
        })
        .await
        .expect("connect test nats");
        (js, test_nats.container)
    }
}

pub mod app_state {
    use app_state::{AppState, HttpClient, S3, TokenBundle, TokenHelper, TokenRealm};
    use testcontainers::ContainerAsync;
    use testcontainers_modules::{nats::Nats, postgres::Postgres, redis::Redis};

    /// 测试用 `AppState`：持有 PG/Redis/Nats testcontainer，测试结束 drop 时会按 testcontainers 行为清理容器。
    ///
    /// 字段顺序保证先 drop `AppState`（归还连接池），再 drop 容器。
    pub struct Harness {
        _pg: ContainerAsync<Postgres>,
        _redis: ContainerAsync<Redis>,
        _nats: ContainerAsync<Nats>,
        inner: AppState,
    }

    impl std::ops::Deref for Harness {
        type Target = AppState;

        fn deref(&self) -> &Self::Target {
            &self.inner
        }
    }

    pub async fn build() -> Harness {
        dotenvy::dotenv().ok();
        let (pg_pool, pg_container) = super::postgres::build_pg_pool().await;
        let (redis_pool, redis_container) = super::redis::build_redis_pool().await;
        let (js, nats_container) = super::nats::build_nats_js().await;
        let token_bundle = TokenBundle::new(
            TokenHelper::new_for_test_with_realm(TokenRealm::User),
            TokenHelper::new_for_test_with_realm(TokenRealm::Manager),
        );
        let s3 = S3::new_for_test().await.expect("create in-memory test S3");
        Harness {
            _pg: pg_container,
            _redis: redis_container,
            _nats: nats_container,
            inner: AppState {
                pg: pg_pool,
                redis: redis_pool,
                js,
                token_bundle,
                http_client: HttpClient::default(),
                s3,
            },
        }
    }
}
