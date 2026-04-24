use axum::extract::State;
use chrono::{DateTime, Utc};
use http::extract::valid_json::ValidJson;
use http::extract::valid_path::ValidPath;
use http::response::json_response::{JsonResponse, JsonResponseType};
use order_kernel::error::OrderError;
use postgresql::PgPool;
use rootcause::Report;
use serde::{Deserialize, Serialize};
use shared_kernel::value_object::amount::Amount;
use shared_kernel::value_object::id::ID;
use tokio_postgres_utils::FromRow;
use utoipa::{IntoParams, ToSchema};
use validify::Validify;

#[derive(Debug, Deserialize, Validify, IntoParams)]
#[into_params(parameter_in = Path)]
pub(crate) struct UpdateOrderPath {
    pub id: ID,
}

#[derive(Debug, Deserialize, Validify, ToSchema)]
pub(crate) struct UpdateOrderRequest {
    pub amount: Amount,
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct UpdateOrderResponse {
    pub id: ID,
    pub amount: Amount,
    /// 创建时间
    #[schema(value_type = String, example = "2026-03-27T12:00:00Z")]
    pub created_at: DateTime<Utc>,
    /// 更新时间
    #[schema(value_type = String, example = "2026-03-27T12:00:00Z")]
    pub updated_at: DateTime<Utc>,
}

#[utoipa::path(
    put,
    path = "/api/v1/orders/{id}",
    operation_id = "order_update",
    tag = "order",
    params(UpdateOrderPath),
    request_body = UpdateOrderRequest,
    responses((status = 200, body = JsonResponse<UpdateOrderResponse>)),
    security(("bearerAuth" = []))
)]
#[tracing::instrument]
pub(crate) async fn handler(
    State(pg): State<PgPool>,
    ValidPath(path): ValidPath<UpdateOrderPath>,
    ValidJson(request): ValidJson<UpdateOrderRequest>,
) -> JsonResponseType<UpdateOrderResponse> {
    let response = execute(&pg, path, request).await?;
    JsonResponse::ok(response)
}

#[tracing::instrument]
async fn execute(
    pg: &PgPool,
    path: UpdateOrderPath,
    request: UpdateOrderRequest,
) -> rootcause::Result<UpdateOrderResponse> {
    if request.amount.as_i64() < 0 {
        return Err(OrderError::AmountCannotBeNegative.into());
    }
    let conn = pg.get().await?;
    let row = conn
        .query_opt(
            r#"
            UPDATE orders
            SET amount_cents = $2
            WHERE id = $1
            RETURNING id, amount_cents, created_at, updated_at
            "#,
            &[&*path.id, &*request.amount],
        )
        .await?
        .ok_or_else::<Report, _>(|| OrderError::OrderNotFound.into())?;
    let row = UpdateOrderRow::from(&row);

    Ok(UpdateOrderResponse {
        id: row.id.into(),
        amount: Amount::new(row.amount_cents),
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

#[derive(FromRow)]
struct UpdateOrderRow {
    id: i64,
    amount_cents: i64,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}
