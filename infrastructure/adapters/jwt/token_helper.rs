use std::fmt::Display;

use jsonwebtoken::{
    Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode, get_current_timestamp,
};
use rootcause::Result;
use serde::{Deserialize, Serialize};

use crate::token_realm::TokenRealm;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: u64,
    pub iat: u64,
    pub jti: String,
}

#[derive(Clone)]
pub struct TokenHelper {
    realm: TokenRealm,
    jwt_secret: String,
    access_ttl_secs: u64,
    refresh_ttl_secs: u64,
}

impl std::fmt::Debug for TokenHelper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenHelper").finish()
    }
}

impl TokenHelper {
    pub fn new(
        realm: TokenRealm,
        jwt_secret: String,
        access_ttl_secs: u64,
        refresh_ttl_secs: u64,
    ) -> Self {
        Self {
            realm,
            jwt_secret,
            access_ttl_secs,
            refresh_ttl_secs,
        }
    }

    #[cfg(feature = "test-utils")]
    pub fn new_for_test_with_realm(realm: TokenRealm) -> Self {
        Self {
            realm,
            jwt_secret: "unit-test-jwt-secret-at-least-32-bytes-long!!".to_string(),
            access_ttl_secs: 3600,
            refresh_ttl_secs: 86_400,
        }
    }

    pub fn encode_access_token<T: Display>(&self, user_id: T, jti: &str) -> Result<(String, u64)> {
        let key = EncodingKey::from_secret(self.jwt_secret.as_bytes());
        let now = get_current_timestamp();
        let claims = Claims {
            sub: user_id.to_string(),
            exp: now + self.access_ttl_secs,
            iat: now,
            jti: jti.to_string(),
        };
        let token = encode(&Header::default(), &claims, &key)?;
        Ok((token, self.access_ttl_secs))
    }

    pub fn decode_access_token(&self, token: &str) -> Result<Claims> {
        let key = DecodingKey::from_secret(self.jwt_secret.as_bytes());
        let validation = Validation::new(Algorithm::HS256);
        let data = decode::<Claims>(token, &key, &validation)?;
        Ok(data.claims)
    }

    pub fn realm(&self) -> &str {
        &self.realm
    }

    pub fn access_ttl_secs(&self) -> u64 {
        self.access_ttl_secs
    }

    pub fn refresh_ttl_secs(&self) -> u64 {
        self.refresh_ttl_secs
    }
}
