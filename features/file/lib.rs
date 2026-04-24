use app_state::AppState;
use axum::extract::DefaultBodyLimit;
use utoipa_axum::{
    router::{OpenApiRouter, UtoipaMethodRouterExt},
    routes,
};

pub(crate) mod upload_image;

/// 单文件最大 2MiB，整体 body 略放大以容纳 boundary 等开销。
const FILE_UPLOAD_BODY_LIMIT: usize = 3 * 1024 * 1024;

pub fn routing() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(upload_image::handler).layer(DefaultBodyLimit::max(FILE_UPLOAD_BODY_LIMIT)))
}
