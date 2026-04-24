use std::fmt::Display;

use axum::http::{HeaderMap, Uri, header::AUTHORIZATION};
use serde::Deserialize;

use crate::error::AuthError;

pub fn access_token_from_parts(headers: &HeaderMap, uri: &Uri) -> Result<String, AuthError> {
    get_access_token_from_header(headers)
        .or_else(|| get_access_token_from_query(uri))
        .ok_or(AuthError::AccessTokenMissing)
}

pub fn refresh_key(realm: &str, refresh_token: &str) -> String {
    format!("auth:{realm}:refresh:{refresh_token}")
}

pub fn subject_refresh_key(realm: &str, subject: impl Display) -> String {
    format!("auth:{realm}:subject_refresh:{subject}")
}

pub fn access_jti_key(realm: &str, subject: impl Display) -> String {
    format!("auth:{realm}:access_jti:{subject}")
}

fn get_access_token_from_header(header_map: &HeaderMap) -> Option<String> {
    header_map
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(|s| s.to_string())
}

fn get_access_token_from_query(uri: &Uri) -> Option<String> {
    uri.query()
        .and_then(|query| serde_urlencoded::from_str::<AccessTokenInQuery>(query).ok())
        .and_then(|query| query.access_token.or(query.token))
}

#[derive(Deserialize)]
struct AccessTokenInQuery {
    access_token: Option<String>,
    token: Option<String>,
}
