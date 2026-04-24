use crate::token_service;
use app_state::{RedisPool, TokenBundle, TokenHelper};
use axum::extract::State;
use http::response::json_response::{JsonResponse, JsonResponseType};
use http_auth::extract::authed_user::AuthedUser;
use rootcause::Result;
use serde::Serialize;
use shared_kernel::value_object::id::ID;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct LogoutResponse {
    /// 是否成功
    #[schema(value_type = bool, example = true)]
    pub logged_out: bool,
}

#[utoipa::path(
    post,
    path = "/api/v1/profile/logout",
    operation_id = "auth_logout",
    tag = "profile",
    responses((status = 200, body = JsonResponse<LogoutResponse>)),
    security(("bearerAuth" = []))
)]
#[tracing::instrument]
pub(crate) async fn handler(
    AuthedUser(user_id): AuthedUser,
    State(redis): State<RedisPool>,
    State(token_bundle): State<TokenBundle>,
) -> JsonResponseType<LogoutResponse> {
    let response = execute(&redis, token_bundle.user(), user_id).await?;
    JsonResponse::ok(response)
}

#[tracing::instrument]
async fn execute(
    redis: &RedisPool,
    token_helper: &TokenHelper,
    user_id: ID,
) -> Result<LogoutResponse> {
    token_service::revoke_tokens(redis, token_helper, user_id).await?;
    Ok(LogoutResponse { logged_out: true })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests;
    use auth_kit::{access_jti_key, refresh_key, subject_refresh_key};
    use bb8_redis::redis;
    use shared_kernel::testing;

    const REALM: &str = "user";

    #[tokio::test]
    async fn test_logout_clears_redis_keys() {
        let state = testing::app_state::build().await;
        let id = tests::insert_test_user(&state.pg, "dave").await;
        let tokens = token_service::issue_tokens(&state.redis, state.token_bundle.user(), &id)
            .await
            .unwrap();

        let response = execute(&state.redis, state.token_bundle.user(), id)
            .await
            .unwrap();
        assert!(response.logged_out);

        let mut conn = state.redis.get().await.unwrap();
        let refresh_still: Option<String> = redis::cmd("GET")
            .arg(refresh_key(REALM, &tokens.refresh_token))
            .query_async(&mut *conn)
            .await
            .unwrap();
        assert!(refresh_still.is_none());

        let user_rev: Option<String> = redis::cmd("GET")
            .arg(subject_refresh_key(REALM, &id))
            .query_async(&mut *conn)
            .await
            .unwrap();
        assert!(user_rev.is_none());

        let jti: Option<String> = redis::cmd("GET")
            .arg(access_jti_key(REALM, &id))
            .query_async(&mut *conn)
            .await
            .unwrap();
        assert!(jti.is_none());
    }
}
