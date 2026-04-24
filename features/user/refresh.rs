use crate::login::LoginResponse;
use crate::token_service;
use app_state::{RedisPool, TokenBundle, TokenHelper};
use axum::extract::State;
use http::extract::valid_json::ValidJson;
use http::response::json_response::{JsonResponse, JsonResponseType};
use serde::Deserialize;
use user_kernel::value_object::refresh_token::RefreshToken;
use utoipa::ToSchema;
use validify::Validify;

#[derive(Debug, Deserialize, Validify, ToSchema)]
pub struct RefreshRequest {
    pub refresh_token: RefreshToken,
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/refresh",
    operation_id = "auth_refresh",
    tag = "auth",
    request_body = RefreshRequest,
    responses((status = 200, body = JsonResponse<LoginResponse>))
)]
#[tracing::instrument]
pub(crate) async fn handler(
    State(redis): State<RedisPool>,
    State(token_bundle): State<TokenBundle>,
    ValidJson(request): ValidJson<RefreshRequest>,
) -> JsonResponseType<LoginResponse> {
    let response = execute(&redis, token_bundle.user(), request).await?;
    JsonResponse::ok(response)
}

#[tracing::instrument]
async fn execute(
    redis: &RedisPool,
    token_helper: &TokenHelper,
    request: RefreshRequest,
) -> rootcause::Result<LoginResponse> {
    let user_id =
        token_service::consume_refresh_token(redis, token_helper, &request.refresh_token).await?;
    let tokens = token_service::issue_tokens(redis, token_helper, &user_id).await?;

    Ok(LoginResponse::bearer(
        tokens.access_token,
        tokens.refresh_token,
        tokens.expires_in,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests;
    use shared_kernel::{testing, value_object::id::ID};

    use crate::token_service as auth;
    use user_kernel::value_object::refresh_token::RefreshToken;

    #[tokio::test]
    async fn test_refresh_invalid_token() {
        let state = testing::app_state::build().await;
        let err = execute(
            &state.redis,
            state.token_bundle.user(),
            RefreshRequest {
                refresh_token: RefreshToken::new("definitely-not-a-stored-token".to_string()),
            },
        )
        .await
        .unwrap_err();
        assert!(err.to_string().contains("refresh_token_invalid"));
    }

    #[tokio::test]
    async fn test_refresh_rotates_and_old_refresh_rejected() {
        let state = testing::app_state::build().await;
        let uid = i64::from(tests::insert_test_user(&state.pg, "carl").await);
        let first = auth::issue_tokens(
            &state.redis,
            state.token_bundle.user(),
            &ID::new_unchecked(uid),
        )
        .await
        .unwrap();
        let rt1 = first.refresh_token.clone();

        let second = execute(
            &state.redis,
            state.token_bundle.user(),
            RefreshRequest {
                refresh_token: RefreshToken::new(rt1.to_string()),
            },
        )
        .await
        .unwrap();
        let v = serde_json::to_value(&second).unwrap();
        let rt2 = v["refresh_token"].as_str().unwrap();
        assert_ne!(rt1.as_str(), rt2);

        let err = execute(
            &state.redis,
            state.token_bundle.user(),
            RefreshRequest {
                refresh_token: RefreshToken::new(rt1),
            },
        )
        .await
        .unwrap_err();
        assert!(err.to_string().contains("refresh_token_invalid"));
    }
}
