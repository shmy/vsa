use std::time::Duration;

use crate::token_service;
use app_state::{JetStream, RedisPool, TokenBundle, TokenHelper};
use axum::extract::State;
use http::extract::valid_json::ValidJson;
use http::response::json_response::{JsonResponse, JsonResponseType};
use postgresql::PgPool;
use serde::{Deserialize, Serialize};
use shared_kernel::value_object::id::ID;
use tokio_postgres_utils::FromRow;
use user_events::{USER_LOGGED_IN_SUBJECT, UserLoggedInEvent};
use user_kernel::error::UserError;
use user_kernel::value_object::account::Account;
use user_kernel::value_object::hashed_password::HashedPassword;
use user_kernel::value_object::password::Password;
use utoipa::ToSchema;
use validify::Validify;

#[derive(Debug, Deserialize, Validify, ToSchema)]
pub struct LoginRequest {
    #[validify]
    pub account: Account,
    #[validify]
    pub password: Password,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LoginResponse {
    /// 访问令牌
    #[schema(value_type = String, example = "1234567890123456789")]
    access_token: String,
    /// 刷新令牌
    #[schema(value_type = String, example = "1234567890123456789")]
    refresh_token: String,
    /// 令牌类型
    #[schema(value_type = String, example = "Bearer")]
    token_type: String,
    /// 过期时间 单位：秒
    #[schema(value_type = u64, example = 100)]
    expires_in: u64,
}

impl LoginResponse {
    pub fn bearer(access_token: String, refresh_token: String, expires_in: u64) -> Self {
        Self {
            access_token,
            refresh_token,
            token_type: "Bearer".to_string(),
            expires_in,
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/login",
    operation_id = "auth_login",
    tag = "auth",
    request_body = LoginRequest,
    responses((status = 200, body = JsonResponse<LoginResponse>))
)]
#[tracing::instrument]
pub(crate) async fn handler(
    State(pg): State<PgPool>,
    State(redis): State<RedisPool>,
    State(token_bundle): State<TokenBundle>,
    State(js): State<JetStream>,
    ValidJson(request): ValidJson<LoginRequest>,
) -> JsonResponseType<LoginResponse> {
    let response = execute(&pg, &redis, token_bundle.user(), &js, request).await?;
    JsonResponse::ok(response)
}

#[tracing::instrument]
async fn execute(
    pg: &PgPool,
    redis: &RedisPool,
    token_helper: &TokenHelper,
    js: &JetStream,
    request: LoginRequest,
) -> rootcause::Result<LoginResponse> {
    let conn = pg.get().await?;
    let row = conn
        .query_opt(
            r#"SELECT id, password FROM users WHERE account = $1"#,
            &[&*request.account],
        )
        .await?
        .map(|row| LoginRow::from(&row))
        .ok_or(UserError::UserInvalidCredentials)?;

    let hashed = HashedPassword::new_unchecked(row.password);
    if hashed.verify(&request.password).is_err() {
        return Err(UserError::UserInvalidCredentials.into());
    }

    let id = row.id;
    let tokens = token_service::issue_tokens(redis, token_helper, &id).await?;
    js.publish_json_delayed(
        USER_LOGGED_IN_SUBJECT,
        Duration::from_mins(1),
        &UserLoggedInEvent { id },
    )
    .await?;
    Ok(LoginResponse::bearer(
        tokens.access_token,
        tokens.refresh_token,
        tokens.expires_in,
    ))
}

#[derive(FromRow)]
struct LoginRow {
    id: ID,
    password: String,
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::tests;
    use shared_kernel::testing;
    use user_kernel::value_object::{account::Account, password::Password};

    #[tokio::test]
    async fn test_login_wrong_password() {
        let state = testing::app_state::build().await;

        let _ = tests::insert_test_user(&state.pg, "jack").await;
        let err = execute(
            &state.pg,
            &state.redis,
            state.token_bundle.user(),
            &state.js,
            LoginRequest {
                account: Account::try_new("jack").unwrap(),
                password: Password::new_unchecked("wrong-password-here".to_string()),
            },
        )
        .await
        .unwrap_err();
        assert!(err.to_string().contains("user_invalid_credentials"));
    }

    #[tokio::test]
    async fn test_login_unknown_account() {
        let state = testing::app_state::build().await;

        let err = execute(
            &state.pg,
            &state.redis,
            state.token_bundle.user(),
            &state.js,
            LoginRequest {
                account: Account::try_new("no_such_user").unwrap(),
                password: Password::new_unchecked("anything".to_string()),
            },
        )
        .await
        .unwrap_err();
        assert!(err.to_string().contains("user_invalid_credentials"));
    }

    #[tokio::test]
    async fn test_login_success() {
        let state = testing::app_state::build().await;
        let _ = tests::insert_test_user(&state.pg, "bob1").await;
        let response = execute(
            &state.pg,
            &state.redis,
            state.token_bundle.user(),
            &state.js,
            LoginRequest {
                account: Account::try_new("bob1").unwrap(),
                password: Password::new_unchecked("test1234".to_string()),
            },
        )
        .await
        .unwrap();
        let v = serde_json::to_value(&response).unwrap();
        assert!(v["access_token"].as_str().unwrap().len() > 20);
        assert!(v["refresh_token"].as_str().unwrap().len() > 10);
        assert_eq!(v["token_type"], "Bearer");
        assert!(v["expires_in"].as_u64().unwrap() > 0);
    }

    #[tokio::test]
    async fn test_login_second_time_invalidates_previous_refresh_token() {
        let state = testing::app_state::build().await;
        let _ = tests::insert_test_user(&state.pg, "eve1").await;
        let r1 = execute(
            &state.pg,
            &state.redis,
            state.token_bundle.user(),
            &state.js,
            LoginRequest {
                account: Account::try_new("eve1").unwrap(),
                password: Password::new_unchecked("test1234".to_string()),
            },
        )
        .await
        .unwrap();
        let v1 = serde_json::to_value(&r1).unwrap();
        let rt1 = v1["refresh_token"].as_str().unwrap().to_string();

        let r2 = execute(
            &state.pg,
            &state.redis,
            state.token_bundle.user(),
            &state.js,
            LoginRequest {
                account: Account::try_new("eve1").unwrap(),
                password: Password::new_unchecked("test1234".to_string()),
            },
        )
        .await
        .unwrap();
        let v2 = serde_json::to_value(&r2).unwrap();
        let rt2 = v2["refresh_token"].as_str().unwrap();
        assert_ne!(rt1.as_str(), rt2);

        let err =
            token_service::consume_refresh_token(&state.redis, state.token_bundle.user(), &rt1)
                .await
                .unwrap_err();
        assert!(err.to_string().contains("refresh_token_invalid"));
    }
}
