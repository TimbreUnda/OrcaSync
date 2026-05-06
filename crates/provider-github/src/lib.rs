//! GitHub provider — uses git over HTTPS/SSH to commit profile changes.

use async_trait::async_trait;
use orcasync_core::{Manifest, ProfileSet};
use orcasync_providers::{ProviderError, SyncProvider, SyncReport};

pub struct GitHubProvider {
    pub repo_url: String,
    pub branch: String,
}

impl GitHubProvider {
    pub fn new(repo_url: impl Into<String>, branch: impl Into<String>) -> Self {
        Self { repo_url: repo_url.into(), branch: branch.into() }
    }
}

#[async_trait]
impl SyncProvider for GitHubProvider {
    fn id(&self) -> &str { "github" }

    async fn list(&self) -> Result<Manifest, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!("github.list: not yet implemented")))
    }

    async fn pull(&self) -> Result<ProfileSet, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!("github.pull: not yet implemented")))
    }

    async fn push(&self, _profiles: &ProfileSet) -> Result<SyncReport, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!("github.push: not yet implemented")))
    }
}
