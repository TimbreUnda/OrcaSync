use orcasync_providers::ProviderError;
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Message(String),
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl From<ProviderError> for AppError {
    fn from(e: ProviderError) -> Self {
        AppError::Message(e.to_string())
    }
}

impl From<orcasync_fs::FsError> for AppError {
    fn from(e: orcasync_fs::FsError) -> Self {
        AppError::Message(e.to_string())
    }
}
