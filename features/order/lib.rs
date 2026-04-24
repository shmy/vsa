use app_state::AppState;
use utoipa_axum::{router::OpenApiRouter, routes};

pub(crate) mod create;
pub(crate) mod delete;
pub(crate) mod get;
pub(crate) mod search;
pub(crate) mod update;

pub fn routing() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(search::handler, create::handler))
        .routes(routes!(get::handler, delete::handler, update::handler))
}
