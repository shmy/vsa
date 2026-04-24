use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("l10n:access_token_missing")]
    AccessTokenMissing,
    #[error("l10n:access_token_invalid")]
    AccessTokenInvalid,
    #[error("l10n:access_token_revoked")]
    AccessTokenRevoked,
    #[error("l10n:authed_user_not_found")]
    AuthedUserNotFound,
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        (StatusCode::UNAUTHORIZED, self.to_string()).into_response()
    }
}
