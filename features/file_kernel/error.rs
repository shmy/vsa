#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("l10n:file_not_image")]
    NotImage,
    #[error("l10n:file_name_missing")]
    FileNameMissing,
}
