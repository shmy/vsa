use axum::extract::State;
use http::extract::valid_json::ValidJson;
use http::response::json_response::{JsonResponse, JsonResponseType};
use order_kernel::error::OrderError;
use postgresql::PgPool;
use serde::{Deserialize, Serialize};
use shared_kernel::value_object::amount::Amount;
use shared_kernel::value_object::id::ID;
use utoipa::ToSchema;
use validify::Validify;

#[derive(Debug, Deserialize, Validify, ToSchema)]
pub(crate) struct CreateOrderRequest {
    pub amount: Amount,
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CreateOrderResponse {
    pub id: ID,
}

#[utoipa::path(
    post,
    path = "/api/v1/orders",
    operation_id = "order_create",
    tag = "order",
    request_body = CreateOrderRequest,
    responses((status = 200, body = JsonResponse<CreateOrderResponse>)),
    security(("bearerAuth" = []))
)]
#[tracing::instrument]
pub(crate) async fn handler(
    State(pg): State<PgPool>,
    ValidJson(request): ValidJson<CreateOrderRequest>,
) -> JsonResponseType<CreateOrderResponse> {
    let response = execute(&pg, request).await?;
    JsonResponse::ok(response)
}

#[tracing::instrument]
async fn execute(
    pg: &PgPool,
    request: CreateOrderRequest,
) -> rootcause::Result<CreateOrderResponse> {
    if request.amount.as_i64() < 0 {
        return Err(OrderError::AmountCannotBeNegative.into());
    }
    let id = ID::try_new()?;
    let conn = pg.get().await?;
    conn.execute(
        r#"
        INSERT INTO orders (id, amount_cents)
        VALUES ($1, $2)
        "#,
        &[&*id, &request.amount.as_i64()],
    )
    .await?;

    Ok(CreateOrderResponse { id })
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared_kernel::testing;
    use shared_kernel::value_object::amount::Amount;

    #[tokio::test]
    async fn test_create_negative_amount() {
        let state = testing::app_state::build().await;
        let request = CreateOrderRequest {
            amount: Amount::new(-100),
        };
        let err = execute(&state.pg, request).await.unwrap_err();
        assert!(err.to_string().contains("amount_cannot_be_negative"));
    }
}
