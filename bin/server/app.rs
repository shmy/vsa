use std::time::Duration;

use app_state::AppState;
use axum::{Router, http::StatusCode, middleware};
use axum_governor::GovernorLayer;
use axum_tracing_opentelemetry::middleware::{OtelAxumLayer, OtelInResponseLayer};
use http_auth::middleware::user_auth_middleware;
use l10n::middleware::l10n_middleware;
use real::RealIpLayer;
use tower::ServiceBuilder;
use tower_http::timeout::TimeoutLayer;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_scalar::Servable as _;

/// 根 OpenAPI：全局 `info`、安全方案；具体 path 由各域 `OpenApiRouter::routes(utoipa_axum::routes!(...))` 从带 `#[utoipa::path]` 的 handler 收集。
#[derive(utoipa::OpenApi)]
#[openapi(
    modifiers(&SecurityAddon),
    info(title = "VSA API", description = r#"
Hint: Please replace paging with page and page_size in search* apis. issue: https://github.com/juhaku/utoipa/issues/841  
# 统一返回格式 

成功或业务错误时，响应体均为 JSON 信封 `JsonResponse<T>`（见各接口 schema），例如：

```json
{
    "status": 0,
    "data": null,
    "msg": "ok"
}
```

- `status`：`0` 表示成功；非零为业务错误码
- `data`：成功时为具体载荷；错误时通常省略或为 `null`
- `msg`：说明文案；域错误会经 l10n 中间件翻译

认证失败时 HTTP 状态码为 **401**；其余可预期业务错误多为 **200** + 非零 `status`（与 `WebError` / l10n 约定一致）。

# status 错误码（摘录）

| 代码 | 说明 |
|------|------|
| 0 | 无错误 |
| 1 | 其他未定义的错误 |
"#
    ),
)]
struct ApiDoc;

const CUSTOM_HTML: &str = include_str!("scalar.html");

struct SecurityAddon;

impl utoipa::Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "bearerAuth",
                utoipa::openapi::security::SecurityScheme::Http(
                    utoipa::openapi::security::Http::new(
                        utoipa::openapi::security::HttpAuthScheme::Bearer,
                    ),
                ),
            );
        }
    }
}

pub fn build(state: AppState, request_timeout: Duration, scalar_ui_enabled: bool) -> Router {
    // 业务路由：l10n、按真实 IP 的限流；探针不走这一套以免高频 429 与多余开销。
    let state_health = state.clone();
    let (api_router, mut open_api) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        .merge(user::routing())
        .merge(order::routing())
        .merge(file::routing())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            user_auth_middleware,
        ))
        .merge(user::public_routing())
        .layer(middleware::from_fn(l10n_middleware))
        .layer(
            ServiceBuilder::new()
                .layer(RealIpLayer::default())
                .layer(GovernorLayer::default()),
        )
        .layer(OtelInResponseLayer)
        .layer(OtelAxumLayer::default())
        .with_state(state)
        .split_for_parts();

    let (health_router, health_open_api) = OpenApiRouter::default()
        .merge(health::public_routing())
        .with_state(state_health)
        .split_for_parts();

    open_api.merge(health_open_api);

    let mut router = Router::new().merge(api_router).merge(health_router);

    if scalar_ui_enabled {
        router = router
            .merge(utoipa_scalar::Scalar::with_url("/scalar", open_api).custom_html(CUSTOM_HTML));
    }

    // 最外层：整请求从进入到响应 future 完成的上限（含 Scalar、/healthz、/livez、/readyz 等全部挂载点）。
    router.layer(TimeoutLayer::with_status_code(
        StatusCode::REQUEST_TIMEOUT,
        request_timeout,
    ))
}
