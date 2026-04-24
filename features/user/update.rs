use axum::extract::State;
use http::extract::valid_json::ValidJson;
use http::extract::valid_path::ValidPath;
use http::response::json_response::{JsonResponse, JsonResponseType};
use postgresql::PgPool;
use rootcause::Report;
use serde::{Deserialize, Serialize};
use shared_kernel::value_object::id::ID;
use tokio_postgres::error::SqlState;
use tokio_postgres_utils::FromRow;
use user_kernel::error::UserError;
use user_kernel::value_object::account::Account;
use utoipa::{IntoParams, ToSchema};
use validify::Validify;

#[derive(Debug, Deserialize, Validify, IntoParams)]
#[into_params(parameter_in = Path)]
pub(crate) struct UpdateUserPath {
    pub id: ID,
}

#[derive(Debug, Deserialize, Validify, ToSchema)]
pub(crate) struct UpdateUserRequest {
    #[validify]
    pub account: Account,
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct UpdateUserResponse {
    pub id: ID,
    pub account: Account,
}

#[utoipa::path(
    put,
    path = "/api/v1/users/{id}",
    operation_id = "user_update",
    tag = "user",
    params(UpdateUserPath),
    request_body = UpdateUserRequest,
    responses((status = 200, body = JsonResponse<UpdateUserResponse>)),
    security(("bearerAuth" = []))
)]
#[tracing::instrument]
pub(crate) async fn handler(
    State(pg): State<PgPool>,
    ValidPath(path): ValidPath<UpdateUserPath>,
    ValidJson(request): ValidJson<UpdateUserRequest>,
) -> JsonResponseType<UpdateUserResponse> {
    let response = execute(&pg, path, request).await?;
    JsonResponse::ok(response)
}

#[tracing::instrument]
async fn execute(
    pg: &PgPool,
    path: UpdateUserPath,
    request: UpdateUserRequest,
) -> rootcause::Result<UpdateUserResponse> {
    let conn = pg.get().await?;
    let row = conn
        .query_opt(
            r#"
            UPDATE users
            SET account = $2
            WHERE id = $1
            RETURNING id, account
            "#,
            &[&*path.id, &*request.account],
        )
        .await
        .map_err(|e| -> Report {
            if e.code() == Some(&SqlState::UNIQUE_VIOLATION) {
                UserError::UserDuplicated.into()
            } else {
                e.into()
            }
        })?
        .ok_or_else::<Report, _>(|| UserError::UserNotFound.into())?;
    let row = UserUpdateRow::from(&row);

    Ok(UpdateUserResponse {
        id: row.id.into(),
        account: Account::try_new(&row.account)?,
    })
}

#[derive(FromRow)]
struct UserUpdateRow {
    id: i64,
    account: String,
}
