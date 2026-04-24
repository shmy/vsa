use app_state::AppState;
use utoipa_axum::{router::OpenApiRouter, routes};

pub(crate) mod healthz;
pub(crate) mod livez;
pub(crate) mod readyz;

pub fn public_routing() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(livez::handler))
        .routes(routes!(readyz::handler))
        .routes(routes!(healthz::handler))
}
