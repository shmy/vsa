use nats_client::{JetStream, run_pull_consumer};
use postgresql::PgPool;
use rootcause::Result;
use tokio::sync::watch::Receiver;
use user_events::{USER_LOGGED_IN_SUBJECT, UserLoggedInEvent};

const DURABLE: &str = "order_on_user_logged_in";

#[derive(Clone)]
pub struct UserLoggedInContext {
    pub pg: PgPool,
}

pub async fn run(
    js: JetStream,
    context: UserLoggedInContext,
    shutdown: Receiver<bool>,
) -> Result<()> {
    run_pull_consumer(
        js,
        context,
        shutdown,
        DURABLE,
        USER_LOGGED_IN_SUBJECT,
        |ctx, event: UserLoggedInEvent| async move {
            tracing::info!(%event.id, "order: received user.logged_in");
            let _ = ctx.pg;
            Ok(())
        },
    )
    .await
}
