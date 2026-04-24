#[derive(Debug, thiserror::Error)]
pub enum UserError {
    #[error("l10n:user_not_found")]
    UserNotFound,
    #[error("l10n:user_duplicated")]
    UserDuplicated,
    #[error("l10n:user_password_encode_failed")]
    UserPasswordEncodeFailed,
    #[error("l10n:user_password_decode_failed")]
    UserPasswordDecodeFailed,
    #[error("l10n:user_password_incorrect")]
    UserPasswordIncorrect,
    #[error("l10n:user_invalid_credentials")]
    UserInvalidCredentials,
    #[error("l10n:refresh_token_invalid")]
    RefreshTokenInvalid,
}
