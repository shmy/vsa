use std::future::Future;

use app_state::AppState;
use rootcause::Result;
use tokio_cron_scheduler::{Job, JobScheduler};

pub async fn start(
    server_master: bool,
    state: AppState,
    future: impl Future<Output = ()>,
) -> Result<()> {
    if !server_master {
        tracing::info!("Server is not master, skipping scheduler...");
        future.await;
        return Ok(());
    }
    let mut sched = JobScheduler::new().await?;
    let cloned_state = state.clone();
    sched
        .add(Job::new_async("every 10 seconds", move |_uuid, mut _l| {
            let cloned_state = cloned_state.clone();
            Box::pin(async move {
                tracing::info!("I run async every 10 seconds, {:?}", cloned_state);
            })
        })?)
        .await?;
    sched.start().await?;
    future.await;
    tracing::info!("Shutting down scheduler...");
    sched.shutdown().await?;
    Ok(())
}
