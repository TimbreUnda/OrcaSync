//! Google Drive provider — OAuth + Drive REST API.

use async_trait::async_trait;
use orcasync_core::{Manifest, ProfileSet};
use orcasync_providers::{ProviderError, SyncProvider, SyncReport};
use serde::{Deserialize, Serialize};

pub struct GoogleDriveProvider {
    pub folder_id: String,
}

impl GoogleDriveProvider {
    pub fn new(folder_id: impl Into<String>) -> Self {
        Self {
            folder_id: folder_id.into(),
        }
    }
}

#[async_trait]
impl SyncProvider for GoogleDriveProvider {
    fn id(&self) -> &str {
        "gdrive"
    }

    async fn list(&self) -> Result<Manifest, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!(
            "gdrive.list: not yet implemented"
        )))
    }

    async fn pull(&self) -> Result<ProfileSet, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!(
            "gdrive.pull: not yet implemented"
        )))
    }

    async fn push(&self, _profiles: &ProfileSet) -> Result<SyncReport, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!(
            "gdrive.push: not yet implemented"
        )))
    }
}

/// Handshake info handed to the wizard's "Sign in to Google" screen. The
/// real OAuth flow is not implemented yet; the type is here so the IPC
/// boundary doesn't move when it is.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthHandshake {
    /// CSRF token to verify on the redirect.
    pub state: String,
    /// URL the wizard opens in the system browser.
    pub auth_url: String,
}

pub async fn begin_oauth() -> Result<OAuthHandshake, ProviderError> {
    Err(ProviderError::Auth(
        "gdrive oauth not yet implemented".into(),
    ))
}
