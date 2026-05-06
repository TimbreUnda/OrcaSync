//! Local / SMB share provider. Treats the remote as a directory; on Windows
//! that includes UNC paths (`\\server\share\...`). On macOS/Linux the share is
//! expected to be pre-mounted by the OS.

use std::path::PathBuf;

use async_trait::async_trait;
use orcasync_core::{Manifest, ProfileSet};
use orcasync_providers::{ProviderError, SyncProvider, SyncReport};

pub struct LocalFsProvider {
    pub root: PathBuf,
}

impl LocalFsProvider {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
}

#[async_trait]
impl SyncProvider for LocalFsProvider {
    fn id(&self) -> &str { "localfs" }

    async fn list(&self) -> Result<Manifest, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!("localfs.list: not yet implemented")))
    }

    async fn pull(&self) -> Result<ProfileSet, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!("localfs.pull: not yet implemented")))
    }

    async fn push(&self, _profiles: &ProfileSet) -> Result<SyncReport, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!("localfs.push: not yet implemented")))
    }
}
