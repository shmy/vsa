use std::future::Future;

use crate::error::AuthError;

#[derive(Clone, Debug)]
pub struct VerifiedToken {
    pub subject: String,
    pub jti: String,
}

pub trait Verifier: Send + Sync {
    fn verify<'a>(
        &'a self,
        token: &'a str,
    ) -> impl Future<Output = Result<VerifiedToken, AuthError>> + Send + 'a;
}
