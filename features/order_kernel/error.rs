#[derive(Debug, thiserror::Error)]
pub enum OrderError {
    #[error("l10n:order_not_found")]
    OrderNotFound,
    #[error("l10n:amount_cannot_be_negative")]
    AmountCannotBeNegative,
}
