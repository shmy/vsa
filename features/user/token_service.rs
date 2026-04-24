use app_state::{RedisPool, TokenHelper};
use auth_kit::{access_jti_key, refresh_key, subject_refresh_key};
use bb8_redis::redis;
use rootcause::Result;
use shared_kernel::value_object::id::ID;
use tempoid::TempoId;
use user_kernel::error::UserError;

const ISSUE_TOKENS_LUA: &str = r#"
local user_refresh_key = KEYS[1]
local new_refresh_key  = KEYS[2]
local access_jti_key   = KEYS[3]
local user_id          = ARGV[1]
local jti              = ARGV[2]
local refresh_ttl      = tonumber(ARGV[3])
local access_ttl       = tonumber(ARGV[4])

local old_refresh_key = redis.call('GET', user_refresh_key)
if old_refresh_key then
    redis.call('DEL', old_refresh_key)
end

redis.call('SET', new_refresh_key,  user_id,      'EX', refresh_ttl)
redis.call('SET', user_refresh_key, new_refresh_key, 'EX', refresh_ttl)
redis.call('SET', access_jti_key,   jti,           'EX', access_ttl)
"#;

const CONSUME_REFRESH_LUA: &str = r#"
local user_id = redis.call('GET', KEYS[1])
if not user_id then
    return nil
end
redis.call('DEL', KEYS[1])
return user_id
"#;

const REVOKE_TOKENS_LUA: &str = r#"
local user_refresh_key = KEYS[1]
local access_jti_key   = KEYS[2]

local refresh_key = redis.call('GET', user_refresh_key)
if refresh_key then
    redis.call('DEL', refresh_key)
end

redis.call('DEL', user_refresh_key)
redis.call('DEL', access_jti_key)
return 1
"#;

pub(crate) struct TokenPair {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
}

#[tracing::instrument(skip(redis, token_helper))]
pub(crate) async fn issue_tokens(
    redis: &RedisPool,
    token_helper: &TokenHelper,
    user_id: &ID,
) -> Result<TokenPair> {
    let jti = TempoId::generate().to_string();
    let refresh_token = TempoId::generate().to_string();
    let (access_token, expires_in) = token_helper.encode_access_token(user_id, &jti)?;

    let mut conn = redis.get().await?;
    let realm = token_helper.realm();
    redis::cmd("EVAL")
        .arg(ISSUE_TOKENS_LUA)
        .arg(3)
        .arg(subject_refresh_key(realm, user_id))
        .arg(refresh_key(realm, &refresh_token))
        .arg(access_jti_key(realm, user_id))
        .arg(user_id.to_string())
        .arg(&jti)
        .arg(token_helper.refresh_ttl_secs())
        .arg(token_helper.access_ttl_secs())
        .query_async::<()>(&mut *conn)
        .await?;

    Ok(TokenPair {
        access_token,
        refresh_token,
        expires_in,
    })
}

/// Atomically verify and delete a refresh token; returns the associated user_id.
#[tracing::instrument(skip(redis, refresh_token))]
pub(crate) async fn consume_refresh_token(
    redis: &RedisPool,
    token_helper: &TokenHelper,
    refresh_token: &str,
) -> Result<ID> {
    let mut conn = redis.get().await?;
    let realm = token_helper.realm();
    let user_id: Option<i64> = redis::cmd("EVAL")
        .arg(CONSUME_REFRESH_LUA)
        .arg(1)
        .arg(refresh_key(realm, refresh_token))
        .query_async(&mut *conn)
        .await?;
    let user_id = user_id.ok_or(UserError::RefreshTokenInvalid)?;
    let user_id = ID::new_unchecked(user_id);
    Ok(user_id)
}

/// Atomically verify a refresh token and revoke all tokens for the user.
#[tracing::instrument(skip(redis))]
pub(crate) async fn revoke_tokens(
    redis: &RedisPool,
    token_helper: &TokenHelper,
    user_id: ID,
) -> Result<()> {
    let mut conn = redis.get().await?;
    let realm = token_helper.realm();
    let _: i64 = redis::cmd("EVAL")
        .arg(REVOKE_TOKENS_LUA)
        .arg(2)
        .arg(subject_refresh_key(realm, user_id))
        .arg(access_jti_key(realm, user_id))
        .query_async(&mut *conn)
        .await?;

    Ok(())
}
