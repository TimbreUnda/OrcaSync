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
    #[error("invalid config: {0}")]
    InvalidConfig(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// Coarse identifier for a provider variant. Mirrors the four tiles the
/// onboarding screen offers; used both as the discriminator on
/// `ProviderConfig` and as a standalone "user picked X but hasn't filled in
/// the details yet" marker on `OnboardingDraft`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKind {
    GitHub,
    Git,
    GoogleDrive,
    LocalFs,
}

impl ProviderKind {
    pub const ALL: [ProviderKind; 4] = [
        ProviderKind::GitHub,
        ProviderKind::Git,
        ProviderKind::GoogleDrive,
        ProviderKind::LocalFs,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ProviderKind::GitHub => "github",
            ProviderKind::Git => "git",
            ProviderKind::GoogleDrive => "gdrive",
            ProviderKind::LocalFs => "localfs",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ProviderConfig {
    /// Hosted GitHub repo, identified by `owner/name`.
    GitHub {
        repo: String,
        branch: String,
        auth_ref: String,
    },
    /// Any other git remote — GitLab, Gitea, self-hosted, raw HTTPS/SSH URL.
    Git {
        remote_url: String,
        branch: String,
        auth_ref: String,
    },
    GoogleDrive {
        folder_id: String,
        auth_ref: String,
    },
    LocalFs {
        root: String,
    },
}

impl ProviderConfig {
    pub fn kind(&self) -> ProviderKind {
        match self {
            ProviderConfig::GitHub { .. } => ProviderKind::GitHub,
            ProviderConfig::Git { .. } => ProviderKind::Git,
            ProviderConfig::GoogleDrive { .. } => ProviderKind::GoogleDrive,
            ProviderConfig::LocalFs { .. } => ProviderKind::LocalFs,
        }
    }
}

/// State accumulated by the onboarding wizard between screens. Persisted in
/// `tauri-plugin-store` so a relaunch lands the user back on the step they
/// were on.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OnboardingDraft {
    pub kind: Option<ProviderKind>,
    /// Filled in by later wizard screens (sign-in, repo/folder pick, ...).
    pub config: Option<ProviderConfig>,
    pub encrypt: bool,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_config_kind_matches_variant() {
        let g = ProviderConfig::GitHub {
            repo: "o/r".into(),
            branch: "main".into(),
            auth_ref: "x".into(),
        };
        assert_eq!(g.kind(), ProviderKind::GitHub);
        let l = ProviderConfig::LocalFs {
            root: "/tmp".into(),
        };
        assert_eq!(l.kind(), ProviderKind::LocalFs);
    }

    #[test]
    fn git_variant_roundtrips() {
        let cfg = ProviderConfig::Git {
            remote_url: "git@gitlab.com:o/r.git".into(),
            branch: "main".into(),
            auth_ref: "ssh-key".into(),
        };
        let s = serde_json::to_string(&cfg).unwrap();
        assert!(s.contains("\"kind\":\"git\""));
        let back: ProviderConfig = serde_json::from_str(&s).unwrap();
        assert_eq!(back.kind(), ProviderKind::Git);
    }

    #[test]
    fn onboarding_draft_default_serde() {
        let d = OnboardingDraft::default();
        let s = serde_json::to_string(&d).unwrap();
        let back: OnboardingDraft = serde_json::from_str(&s).unwrap();
        assert!(back.kind.is_none());
        assert!(back.config.is_none());
        assert!(!back.encrypt);
    }
}
