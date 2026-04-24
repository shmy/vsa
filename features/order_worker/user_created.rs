use nats_client::{JetStream, run_pull_consumer};
use postgresql::PgPool;
use rootcause::Result;
use tokio::sync::watch::Receiver;
use user_events::{USER_CREATED_SUBJECT, UserCreatedEvent};

const DURABLE: &str = "order_on_user_created";

#[derive(Clone)]
pub struct UserCreatedContext {
    pub pg: PgPool,
}

pub async fn run(
    js: JetStream,
    context: UserCreatedContext,
    shutdown: Receiver<bool>,
) -> Result<()> {
    run_pull_consumer(
        js,
        context,
        shutdown,
        DURABLE,
        USER_CREATED_SUBJECT,
        |ctx, event: UserCreatedEvent| async move {
            tracing::info!(%event.id, "order: received user.created");
            let _ = ctx.pg;
            // TODO: 写读模型 / 发领域命令等
            Ok(())
        },
    )
    .await
}
