//! `SyncProvider` abstraction. Each backend (GitHub, Google Drive, local/SMB,
//! ...) implements this trait in its own crate.

use async_trait::async_trait;
use orcasync_core::{Manifest, ProfileSet};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("auth: {0}")]
    Auth(String),
    #[error("network: {0}")]
    Network(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ProviderConfig {
    GitHub { repo_url: String, branch: String, auth_ref: String },
    GoogleDrive { folder_id: String, auth_ref: String },
    LocalFs { root: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncReport {
    pub pulled: usize,
    pub pushed: usize,
    pub conflicts: Vec<String>,
}

#[async_trait]
pub trait SyncProvider: Send + Sync {
    fn id(&self) -> &str;

    async fn list(&self) -> Result<Manifest, ProviderError>;

    async fn pull(&self) -> Result<ProfileSet, ProviderError>;

    async fn push(&self, profiles: &ProfileSet) -> Result<SyncReport, ProviderError>;
}
