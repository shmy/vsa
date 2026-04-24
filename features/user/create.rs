use app_state::JetStream;
use axum::extract::State;
use http::extract::valid_json::ValidJson;
use http::response::json_response::{JsonResponse, JsonResponseType};
use postgresql::PgPool;
use rootcause::Report;
use serde::{Deserialize, Serialize};
use shared_kernel::value_object::id::ID;
use tokio_postgres::error::SqlState;
use user_events::{USER_CREATED_SUBJECT, UserCreatedEvent};
use user_kernel::error::UserError;
use user_kernel::value_object::account::Account;
use user_kernel::value_object::hashed_password::HashedPassword;
use user_kernel::value_object::password::Password;
use utoipa::ToSchema;
use validify::Validify;

#[derive(Debug, Deserialize, Validify, ToSchema)]
pub(crate) struct CreateUserRequest {
    /// 账号
    #[validify]
    pub account: Account,
    /// 密码
    #[validify]
    pub password: Password,
}

#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct CreateUserResponse {
    pub id: ID,
}

#[utoipa::path(
    post,
    path = "/api/v1/users",
    operation_id = "user_create",
    tag = "user",
    request_body = CreateUserRequest,
    responses((status = 200, body = JsonResponse<CreateUserResponse>)),
    security(("bearerAuth" = []))
)]
#[tracing::instrument]
pub(crate) async fn handler(
    State(pg): State<PgPool>,
    State(js): State<JetStream>,
    ValidJson(request): ValidJson<CreateUserRequest>,
) -> JsonResponseType<CreateUserResponse> {
    let response = execute(&pg, &js, request).await?;
    JsonResponse::ok(response)
}

#[tracing::instrument]
pub(crate) async fn execute(
    pg: &PgPool,
    js: &JetStream,
    request: CreateUserRequest,
) -> rootcause::Result<CreateUserResponse> {
    let conn = pg.get().await?;
    let id = ID::try_new()?;
    let account = Account::try_new(&request.account)?;
    let password = HashedPassword::try_new(&request.password)?;
    conn.execute(
        r#"
        INSERT INTO users (id, account, password)
        VALUES ($1, $2, $3)
        "#,
        &[&*id, &*account, &*password],
    )
    .await
    .map_err(|e| -> Report {
        if e.code() == Some(&SqlState::UNIQUE_VIOLATION) {
            UserError::UserDuplicated.into()
        } else {
            e.into()
        }
    })?;
    js.publish_json(USER_CREATED_SUBJECT, &UserCreatedEvent { id })
        .await?;
    Ok(CreateUserResponse { id })
}

#[cfg(test)]
mod tests {

    use user_kernel::value_object::password::Password;

    use super::*;

    use shared_kernel::testing;

    #[tokio::test]
    async fn test_create_success() {
        let state = testing::app_state::build().await;
        let request = CreateUserRequest {
            account: Account::try_new("jack").unwrap(),
            password: Password::new_unchecked("password1234".to_string()),
        };
        let response = execute(&state.pg, &state.js, request).await.unwrap();
        assert!(i64::from(response.id) > 0);
    }

    #[tokio::test]
    async fn test_create_duplicate_account() {
        let state = testing::app_state::build().await;
        let req1 = CreateUserRequest {
            account: Account::try_new("jack").unwrap(),
            password: Password::new_unchecked("password1234".to_string()),
        };
        execute(&state.pg, &state.js, req1).await.unwrap();

        let req2 = CreateUserRequest {
            account: Account::try_new("jack").unwrap(),
            password: Password::new_unchecked("password5678".to_string()),
        };
        let err = execute(&state.pg, &state.js, req2).await.unwrap_err();
        assert!(err.to_string().contains("user_duplicated"));
    }

    #[test]
    fn test_create_invalid_account() {
        let err = Account::try_new("").unwrap_err();
        assert!(err.to_string().contains("user_account_too_short"));
    }
}
