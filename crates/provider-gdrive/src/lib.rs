//! Google Drive provider — OAuth + Drive REST API.

use async_trait::async_trait;
use orcasync_core::ProfileSet;
use orcasync_providers::{
    HistoryEvent, ProviderError, SyncCtx, SyncProvider, SyncReport, SyncStatus,
};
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

    async fn status(&self) -> Result<SyncStatus, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!(
            "gdrive.status: not yet implemented"
        )))
    }

    async fn upload(
        &self,
        _profiles: &ProfileSet,
        _history_append: &[HistoryEvent],
        _ctx: &SyncCtx,
    ) -> Result<SyncReport, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!(
            "gdrive.upload: not yet implemented"
        )))
    }

    async fn download(&self, _ctx: &SyncCtx) -> Result<ProfileSet, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!(
            "gdrive.download: not yet implemented"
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
