use axum::extract::State;
use http::extract::valid_path::ValidPath;
use http::response::json_response::{JsonResponse, JsonResponseEmpty, JsonResponseType};
use postgresql::PgPool;

use serde::Deserialize;
use shared_kernel::value_object::id::ID;
use utoipa::IntoParams;
use validify::Validify;

#[derive(Debug, Deserialize, Validify, IntoParams)]
#[into_params(parameter_in = Path)]
pub(crate) struct DeleteUserPath {
    pub id: ID,
}

#[utoipa::path(
    delete,
    path = "/api/v1/users/{id}",
    operation_id = "user_delete",
    tag = "user",
    params(DeleteUserPath),
    responses((status = 200, body = JsonResponseEmpty)),
    security(("bearerAuth" = []))
)]
#[tracing::instrument]
pub(crate) async fn handler(
    State(pg): State<PgPool>,
    ValidPath(path): ValidPath<DeleteUserPath>,
) -> JsonResponseType<()> {
    execute(&pg, path).await?;
    JsonResponse::ok(())
}

#[tracing::instrument]
async fn execute(pg: &PgPool, path: DeleteUserPath) -> rootcause::Result<()> {
    let conn = pg.get().await?;
    let _ = conn
        .execute(
            r#"
            DELETE FROM users
            WHERE id = $1
            "#,
            &[&*path.id],
        )
        .await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests;
    use shared_kernel::{testing, value_object::id::ID};

    #[tokio::test]
    async fn test_delete_existing() {
        let state = testing::app_state::build().await;
        let id = tests::insert_test_user(&state.pg, "jack").await;
        let path = DeleteUserPath { id };
        assert!(execute(&state.pg, path).await.is_ok());
    }

    #[tokio::test]
    async fn test_delete_not_found() {
        let state = testing::app_state::build().await;
        let path = DeleteUserPath {
            id: ID::from(999i64),
        };
        assert!(execute(&state.pg, path).await.is_ok());
    }
}
