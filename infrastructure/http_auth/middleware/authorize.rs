use crate::extract::authed_user::AuthedUser;
use auth_kit::{AuthError, VerifiedToken, Verifier, access_token_from_parts};
use axum::{
    extract::{Request, State},
    middleware::Next,
    response::{IntoResponse, Response},
};
use bb8_redis::{RedisConnectionManager, bb8::Pool, redis};
use http::error::WebError;
use jwt::{TokenBundle, TokenHelper, TokenRealm};
use shared_kernel::value_object::id::ID;

type RedisPool = Pool<RedisConnectionManager>;

const L10N_PREFIX: &str = "l10n:";

#[derive(Clone)]
struct AuthVerifier<'a> {
    token_helper: &'a TokenHelper,
    redis: &'a RedisPool,
}

impl Verifier for AuthVerifier<'_> {
    async fn verify<'a>(&'a self, token: &'a str) -> Result<VerifiedToken, AuthError> {
        let claims = self
            .token_helper
            .decode_access_token(token)
            .map_err(|_| AuthError::AccessTokenInvalid)?;

        let mut conn = self
            .redis
            .get()
            .await
            .map_err(|_| AuthError::AccessTokenInvalid)?;
        let realm = self.token_helper.realm();
        let stored_jti: Option<String> = redis::cmd("GET")
            .arg(auth_kit::access_jti_key(realm, &claims.sub))
            .query_async(&mut *conn)
            .await
            .map_err(|_| AuthError::AccessTokenInvalid)?;

        match stored_jti {
            Some(ref jti) if jti == &claims.jti => Ok(VerifiedToken {
                subject: claims.sub,
                jti: claims.jti,
            }),
            _ => Err(AuthError::AccessTokenRevoked),
        }
    }
}

async fn run_auth(
    realm: TokenRealm,
    token_bundle: TokenBundle,
    redis: RedisPool,
    request: Request,
    next: Next,
) -> Response {
    let token_helper = match realm {
        TokenRealm::User => token_bundle.user(),
        TokenRealm::Manager => token_bundle.manager(),
    };
    let verifier = AuthVerifier {
        token_helper,
        redis: &redis,
    };
    match authenticate(&verifier, request, next).await {
        Ok(response) => response,
        Err(err) => err.into_response(),
    }
}

pub async fn user_auth_middleware(
    State(token_bundle): State<TokenBundle>,
    State(redis): State<RedisPool>,
    request: Request,
    next: Next,
) -> Response {
    run_auth(TokenRealm::User, token_bundle, redis, request, next).await
}

pub async fn manager_auth_middleware(
    State(token_bundle): State<TokenBundle>,
    State(redis): State<RedisPool>,
    request: Request,
    next: Next,
) -> Response {
    run_auth(TokenRealm::Manager, token_bundle, redis, request, next).await
}

async fn authenticate(
    verifier: &impl Verifier,
    mut request: Request,
    next: Next,
) -> Result<Response, WebError> {
    let token = access_token_from_parts(request.headers(), request.uri())
        .map_err(auth_error_to_web_error)?;
    let verified = verifier
        .verify(&token)
        .await
        .map_err(auth_error_to_web_error)?;
    let user_id: i64 = verified
        .subject
        .parse()
        .map_err(|_| auth_error_to_web_error(AuthError::AccessTokenInvalid))?;
    let user_id = ID::new_unchecked(user_id);

    request.extensions_mut().insert(AuthedUser(user_id));
    Ok(next.run(request).await)
}

fn auth_error_to_web_error(err: AuthError) -> WebError {
    let msg = err.to_string();
    match msg.strip_prefix(L10N_PREFIX) {
        Some(key) => WebError::L10n(key.to_string()),
        None => WebError::L10n("internal_server_error".to_string()),
    }
}
