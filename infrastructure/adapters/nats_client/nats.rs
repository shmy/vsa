use std::fmt::{self, Debug, Formatter};
use std::future::Future;
use std::time::Duration;

pub use async_nats::Client;
use async_nats::HeaderMap;
pub use async_nats::jetstream::Context as JsContext;
use async_nats::jetstream::consumer::pull;
use async_nats::jetstream::stream::{self, RetentionPolicy, StorageType};
use bytes::Bytes;
use chrono::{DateTime, Utc};
use futures_util::StreamExt;
use rootcause::{Result, report};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::sync::watch::Receiver;

#[derive(Clone)]
pub struct JetStream {
    inner: JsContext,
    stream_name: String,
}

impl Debug for JetStream {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("JetStream")
    }
}

impl JetStream {
    pub(crate) fn new(inner: JsContext, stream_name: String) -> Self {
        Self { inner, stream_name }
    }

    /// 与 `connect` 里 `get_or_create_stream` 使用的名称一致，供 `create_consumer_on_stream` 等 API 使用。
    pub fn stream_name(&self) -> &str {
        &self.stream_name
    }

    /// 克隆底层 JetStream [`Context`]，用于创建 consumer、pull 等（与 `publish_*` 共用同一连接）。
    pub fn context(&self) -> JsContext {
        self.inner.clone()
    }

    /// 将 `event` 序列化为 JSON 后发布，并等待 JetStream publish ack。
    pub async fn publish_json<S: Serialize + ?Sized>(
        &self,
        target_subject: impl AsRef<str>,
        event: &S,
    ) -> Result<()> {
        let bytes = serde_json::to_vec(event)?;
        self.publish_raw(target_subject.as_ref(), Bytes::from(bytes))
            .await
    }

    /// 发布原始二进制（已有编码或非 JSON 协议时使用）。
    #[tracing::instrument(skip_all)]
    pub async fn publish_raw(&self, target_subject: impl AsRef<str>, event: Bytes) -> Result<()> {
        let subject = target_subject.as_ref().to_string();
        tracing::info!(subject, "JetStream publish_raw");
        let ack = self.inner.publish(subject, event).await?;
        ack.await?;
        Ok(())
    }

    /// 单次延迟投递：发布到 **schedule 专用 subject**，并用 `Nats-Schedule-Target` 指向业务 subject。
    /// 见 [ADR-51](https://github.com/nats-io/nats-architecture-and-design/blob/main/adr/ADR-51.md)（`@at` + Target）。
    pub async fn publish_json_delayed<S: Serialize + ?Sized>(
        &self,
        target_subject: impl AsRef<str>,
        duration: Duration,
        event: &S,
    ) -> Result<()> {
        let now = Utc::now();
        let schedule_time = now + duration;
        let bytes = serde_json::to_vec(event)?;
        self.publish_raw_scheduled(target_subject.as_ref(), Bytes::from(bytes), schedule_time)
            .await
    }

    #[tracing::instrument(skip_all)]
    pub async fn publish_raw_scheduled(
        &self,
        target_subject: impl AsRef<str>,
        event: Bytes,
        schedule_time: DateTime<Utc>,
    ) -> Result<()> {
        let target_subject = target_subject.as_ref().to_string();
        let schedule_subject = format!("{}.schedules.{}", target_subject, uuid::Uuid::now_v7());
        let mut headers = HeaderMap::new();
        headers.append(
            "Nats-Schedule",
            format!("@at {}", schedule_time.to_rfc3339()),
        );
        headers.append("Nats-Schedule-Target", target_subject);
        tracing::info!(schedule_subject, "JetStream publish_json_raw_scheduled");
        let ack = self
            .inner
            .publish_with_headers(schedule_subject, headers, event)
            .await?;
        ack.await?;
        Ok(())
    }

    /// 与底层 NATS 连接通信（例如进程退出时 **`drain()`**）。
    pub fn client(&self) -> Client {
        self.inner.client()
    }
}

pub struct NatsConfig {
    pub url: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub stream_name: String,
    pub stream_subjects: Option<String>,
}

fn parse_subjects_csv(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// 供 CLI 使用：将逗号分隔的 subject 列表解析为 `Vec`（空则回退 `vsa.>`）。
fn stream_subjects_from_csv(raw: Option<String>) -> Vec<String> {
    let Some(raw) = raw else {
        return vec![];
    };
    let v = parse_subjects_csv(&raw);
    if v.is_empty() {
        vec!["vsa.>".to_string()]
    } else {
        v
    }
}

/// 建立 NATS 连接、校验 JetStream、并 `get_or_create` 指定 Stream；**不对外返回**裸 `Client`。
pub async fn connect(config: NatsConfig) -> Result<JetStream> {
    let NatsConfig {
        url,
        username,
        password,
        stream_name,
        stream_subjects,
    } = config;

    let mut options = async_nats::ConnectOptions::new();
    if let (Some(user), Some(pass)) = (username, password) {
        options = options.user_and_password(user, pass);
    }

    let client = options.connect(url.as_str()).await?;

    let info = client.server_info();
    tracing::info!(
        server_id = %info.server_id,
        version = %info.version,
        "NATS connected"
    );

    if !info.jetstream {
        return Err(report!(
            "NATS server reports JetStream disabled; start with e.g. nats-server -js",
        ));
    }

    let js = async_nats::jetstream::new(client);
    let stream_subjects = stream_subjects_from_csv(stream_subjects);
    let subjects = if stream_subjects.is_empty() {
        vec![format!("{}.>", stream_name)]
    } else {
        stream_subjects
    };

    js.get_or_create_stream(stream::Config {
        name: stream_name.clone(),
        subjects: subjects.clone(),
        storage: StorageType::File,
        retention: RetentionPolicy::Limits,
        max_bytes: 10 * 1024 * 1024 * 1024, // 10GB
        allow_message_schedules: true,
        allow_message_ttl: true,
        ..Default::default()
    })
    .await?;
    tracing::info!(stream = %stream_name, "JetStream stream ready");
    Ok(JetStream::new(js, stream_name))
}

/// 多 bounded context 的 JetStream **pull** 消费共用：同名 durable 多实例负载分摊，见各域 `*_consumer` crate。
///
/// `durable` + `filter_subject` 在 JetStream 上唯一标识进度；`context` 需 [`Clone`]（如 `Arc` 或 `PgPool`）。
pub async fn run_pull_consumer<C, F, Fut, T>(
    js: JetStream,
    context: C,
    mut shutdown: Receiver<bool>,
    durable: &'static str,
    filter_subject: &'static str,
    mut on_event: F,
) -> Result<()>
where
    C: Clone + Send,
    F: FnMut(C, T) -> Fut + Send,
    T: DeserializeOwned + Send,
    Fut: Future<Output = Result<()>> + Send,
{
    let ctx = js.context();
    let stream = js.stream_name().to_string();

    let consumer = ctx
        .create_consumer_on_stream(
            pull::Config {
                durable_name: Some(durable.to_string()),
                filter_subject: filter_subject.to_string(),
                ..Default::default()
            },
            stream.as_str(),
        )
        .await?;

    let mut messages = consumer.messages().await?;

    if *shutdown.borrow() {
        return Ok(());
    }

    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    tracing::info!(durable, "JetStream pull consumer shutdown");
                    break;
                }
            }
            next = messages.next() => {
                match next {
                    None => break,
                    Some(Ok(msg)) => {
                        let Ok(event) = serde_json::from_slice(&msg.payload) else {
                            tracing::warn!(durable, "JetStream pull consumer invalid payload");
                            continue;
                        };

                        if let Err(e) = on_event(context.clone(), event).await {
                            tracing::warn!(durable, error = %e, "JetStream pull consumer handler error");
                        }
                        if let Err(e) = msg.ack().await {
                            tracing::warn!(durable, error = %e, "JetStream pull consumer ack failed");
                        }
                    }
                    Some(Err(e)) => {
                        tracing::error!(durable, error = %e, "JetStream pull consumer stream error");
                    }
                }
            }
        }
    }

    Ok(())
}
