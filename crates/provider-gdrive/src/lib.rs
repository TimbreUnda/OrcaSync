//! Google Drive provider — OAuth + Drive REST API.

use async_trait::async_trait;
use orcasync_core::{Manifest, ProfileSet};
use orcasync_providers::{ProviderError, SyncProvider, SyncReport};

pub struct GoogleDriveProvider {
    pub folder_id: String,
}

impl GoogleDriveProvider {
    pub fn new(folder_id: impl Into<String>) -> Self {
        Self { folder_id: folder_id.into() }
    }
}

#[async_trait]
impl SyncProvider for GoogleDriveProvider {
    fn id(&self) -> &str { "gdrive" }

    async fn list(&self) -> Result<Manifest, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!("gdrive.list: not yet implemented")))
    }

    async fn pull(&self) -> Result<ProfileSet, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!("gdrive.pull: not yet implemented")))
    }

    async fn push(&self, _profiles: &ProfileSet) -> Result<SyncReport, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!("gdrive.push: not yet implemented")))
    }
}
