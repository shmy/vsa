use axum::extract::State;
use http::extract::valid_path::ValidPath;
use http::response::json_response::{JsonResponse, JsonResponseType};
use postgresql::PgPool;
use serde::{Deserialize, Serialize};
use shared_kernel::value_object::id::ID;
use utoipa::{IntoParams, ToSchema};
use validify::Validify;

#[derive(Debug, Deserialize, Validify, IntoParams)]
#[into_params(parameter_in = Path)]
pub(crate) struct DeleteOrderPath {
    pub id: ID,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct DeleteOrderResponse {
    pub id: ID,
    /// 是否成功
    #[schema(value_type = bool, example = true)]
    pub deleted: bool,
}

#[utoipa::path(
    delete,
    path = "/api/v1/orders/{id}",
    operation_id = "order_delete",
    tag = "order",
    params(DeleteOrderPath),
    responses((status = 200, body = JsonResponse<DeleteOrderResponse>)),
    security(("bearerAuth" = []))
)]
#[tracing::instrument]
pub(crate) async fn handler(
    State(pg): State<PgPool>,
    ValidPath(path): ValidPath<DeleteOrderPath>,
) -> JsonResponseType<DeleteOrderResponse> {
    let response = execute(&pg, path).await?;
    JsonResponse::ok(response)
}

#[tracing::instrument]
async fn execute(pg: &PgPool, path: DeleteOrderPath) -> rootcause::Result<DeleteOrderResponse> {
    let conn = pg.get().await?;
    let result = conn
        .execute(
            r#"
            DELETE FROM orders
            WHERE id = $1
            "#,
            &[&*path.id],
        )
        .await?;

    Ok(DeleteOrderResponse {
        id: path.id,
        deleted: result > 0,
    })
}
