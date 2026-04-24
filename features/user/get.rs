use axum::extract::State;
use http::extract::valid_path::ValidPath;
use http::response::json_response::{JsonResponse, JsonResponseType};
use postgresql::PgPool;
use rootcause::Report;
use serde::{Deserialize, Serialize};
use shared_kernel::value_object::id::ID;
use tokio_postgres_utils::FromRow;
use user_kernel::error::UserError;
use user_kernel::value_object::account::Account;
use utoipa::{IntoParams, ToSchema};
use validify::Validify;

#[derive(Debug, Deserialize, Validify, IntoParams)]
#[into_params(parameter_in = Path)]
pub(crate) struct GetUserPath {
    pub id: ID,
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct GetUserResponse {
    pub id: ID,
    pub account: Account,
}

#[utoipa::path(
    get,
    path = "/api/v1/users/{id}",
    operation_id = "user_get",
    tag = "user",
    params(GetUserPath),
    responses((status = 200, body = JsonResponse<GetUserResponse>)),
    security(("bearerAuth" = []))
)]
#[tracing::instrument]
pub(crate) async fn handler(
    State(pg): State<PgPool>,
    ValidPath(path): ValidPath<GetUserPath>,
) -> JsonResponseType<GetUserResponse> {
    let response = execute(&pg, path).await?;
    JsonResponse::ok(response)
}

#[tracing::instrument]
async fn execute(pg: &PgPool, path: GetUserPath) -> rootcause::Result<GetUserResponse> {
    let conn = pg.get().await?;
    let row = conn
        .query_opt(
            r#"
            SELECT id, account
            FROM users
            WHERE id = $1
            "#,
            &[&*path.id],
        )
        .await?
        .ok_or_else::<Report, _>(|| UserError::UserNotFound.into())?;
    let row = UserGetRow::from(&row);

    Ok(GetUserResponse {
        id: ID::from(row.id),
        account: Account::try_new(&row.account)?,
    })
}

#[derive(FromRow)]
struct UserGetRow {
    id: i64,
    account: String,
}

#[cfg(test)]
mod tests {
    use std::ops::Deref as _;

    use super::*;
    use crate::tests;
    use shared_kernel::{testing, value_object::id::ID};

    #[tokio::test]
    async fn test_get_existing_user() {
        let state = testing::app_state::build().await;
        let id = tests::insert_test_user(&state.pg, "jack").await;
        let path = GetUserPath { id };
        let response = execute(&state.pg, path).await.unwrap();
        assert_eq!(i64::from(response.id), i64::from(id));
        assert_eq!(response.account.deref(), "jack");
    }

    #[tokio::test]
    async fn test_get_not_found() {
        let state = testing::app_state::build().await;
        let path = GetUserPath {
            id: ID::from(999i64),
        };
        let err = execute(&state.pg, path).await.unwrap_err();
        assert!(err.to_string().contains("user_not_found"));
    }
}
