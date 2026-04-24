use axum::{extract::FromRequestParts, http::request::Parts};

use crate::error::WebError;

use shared_kernel::value_object::id::ID;

#[derive(Clone, Debug)]
pub struct AuthedUser(pub ID);

impl<S> FromRequestParts<S> for AuthedUser
where
    S: Send + Sync + 'static,
{
    type Rejection = WebError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let Some(valid_user) = parts.extensions.get::<Self>() else {
            return Err(WebError::L10n("authed_user_not_found".to_string()));
        };
        Ok(valid_user.clone())
    }
}
