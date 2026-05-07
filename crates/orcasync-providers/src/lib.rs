//! `SyncProvider` abstraction. Each backend (GitHub, Google Drive, local/SMB,
//! ...) implements this trait in its own crate.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use orcasync_core::{Manifest, ProfileSet};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Maximum number of history entries kept on the remote. Older entries are
/// pruned by providers when writing, so the file stays small.
pub const HISTORY_LIMIT: usize = 200;

/// Maximum number of history entries that retain a restorable snapshot.
/// Older entries stay in the log but their `anchor` is dropped (or, for
/// folder-based providers, the snapshot dir is pruned). Keeps disk usage
/// bounded for providers that copy bytes per snapshot.
pub const HISTORY_SNAPSHOT_LIMIT: usize = 20;

/// Path to the history file inside the configured remote root. Providers
/// store a JSON array of `HistoryEvent` here.
pub const HISTORY_PATH: &str = ".orcasync/history.json";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum HistoryDirection {
    Upload,
    Init,
    /// Local-side restore from a past snapshot — recorded for auditability.
    /// The remote is unchanged by a rollback; only the history file gains
    /// this entry.
    Rollback,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEvent {
    pub id: Uuid,
    pub dir: HistoryDirection,
    pub at: DateTime<Utc>,
    pub host: String,
    pub files: usize,
    pub provider: ProviderKind,
    pub success: bool,
    #[serde(default)]
    pub message: Option<String>,
    /// Per-provider pointer to a restorable past state. `None` for events
    /// written before rollback was added, for the very first commit on a
    /// git remote (no parent to roll back to), and for failed uploads.
    #[serde(default)]
    pub anchor: Option<HistoryAnchor>,
}

/// Per-provider pointer to a past remote state that can be restored.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum HistoryAnchor {
    /// Git commit SHA — works for both GitHub and the future Git provider.
    Git { sha: String },
    /// Path (relative to the provider root) of a snapshot directory that
    /// mirrors the remote tree at the time the event was created.
    Folder { path: String },
}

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
pub enum ProviderKind {
    #[serde(rename = "github")]
    GitHub,
    #[serde(rename = "git")]
    Git,
    #[serde(rename = "gdrive")]
    GoogleDrive,
    #[serde(rename = "localfs")]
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
#[serde(tag = "kind")]
pub enum ProviderConfig {
    /// Hosted GitHub repo, identified by `owner/name`.
    #[serde(rename = "github")]
    GitHub {
        repo: String,
        branch: String,
        auth_ref: String,
    },
    /// Any other git remote — GitLab, Gitea, self-hosted, raw HTTPS/SSH URL.
    #[serde(rename = "git")]
    Git {
        remote_url: String,
        branch: String,
        auth_ref: String,
    },
    #[serde(rename = "gdrive")]
    GoogleDrive { folder_id: String, auth_ref: String },
    #[serde(rename = "localfs")]
    LocalFs { root: String },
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
    /// `Some(true|false)` once the Confirm screen records the user's choice
    /// between background auto-sync and manual push/pull.
    #[serde(default)]
    pub auto_sync: Option<bool>,
    /// Set by `complete_onboarding` once the wizard reaches the end. The app
    /// shell uses this to skip onboarding on subsequent launches.
    #[serde(default)]
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncReport {
    /// Number of profiles transferred in the direction of the call.
    pub count: usize,
}

/// Snapshot of one side of the sync (local or remote) — what `SyncView` needs
/// to recommend an action. `manifest` is `None` when the side has no data
/// yet (e.g. first-time sync against an empty remote, or a profile dir that
/// doesn't exist locally).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SideStatus {
    pub last_modified: Option<DateTime<Utc>>,
    pub manifest: Option<Manifest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncStatus {
    pub local: SideStatus,
    pub remote: SideStatus,
}

/// Streamed progress signal for the running upload/download. Variants line
/// up with the five steps the Progress screen renders.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "step", rename_all = "kebab-case")]
pub enum ProgressEvent {
    Auth,
    Pack {
        total: u32,
    },
    Transfer {
        done: u32,
        total: u32,
        file: String,
    },
    Verify,
    Done,
    Failed {
        message: String,
    },
}

/// Per-call cancel flag + progress sink. Providers emit through `emit` and
/// poll `is_cancelled` between long steps; the Tauri shell flips the flag
/// when the UI cancels.
#[derive(Clone)]
pub struct SyncCtx {
    on_progress: Arc<dyn Fn(ProgressEvent) + Send + Sync>,
    cancel: Arc<AtomicBool>,
}

impl SyncCtx {
    pub fn new<F>(on_progress: F, cancel: Arc<AtomicBool>) -> Self
    where
        F: Fn(ProgressEvent) + Send + Sync + 'static,
    {
        Self {
            on_progress: Arc::new(on_progress),
            cancel,
        }
    }

    pub fn noop() -> Self {
        Self {
            on_progress: Arc::new(|_| {}),
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn emit(&self, ev: ProgressEvent) {
        (self.on_progress)(ev);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }
}

#[async_trait]
pub trait SyncProvider: Send + Sync {
    fn id(&self) -> &str;

    /// Snapshot current local + remote state. Cheap-ish — called on every
    /// SyncView mount and "Check now" press.
    async fn status(&self) -> Result<SyncStatus, ProviderError>;

    /// Replace the remote with `profiles`. The provider also folds
    /// `history_append` into the remote history file (keeping at most
    /// `HISTORY_LIMIT` entries) as part of the same write/commit.
    async fn upload(
        &self,
        profiles: &ProfileSet,
        history_append: &[HistoryEvent],
        ctx: &SyncCtx,
    ) -> Result<SyncReport, ProviderError>;

    /// Replace local with the remote. Returns the freshly-fetched profile
    /// set so the caller can also write it to the OrcaSlicer user dir.
    async fn download(&self, ctx: &SyncCtx) -> Result<ProfileSet, ProviderError>;

    /// Read the remote history log. Returns an empty vector when the remote
    /// has no history yet (e.g. fresh repo or pre-history-feature uploads).
    /// Default impl is `Ok(vec![])` for providers that haven't been wired
    /// up yet (e.g. Google Drive stub).
    async fn read_history(&self) -> Result<Vec<HistoryEvent>, ProviderError> {
        Ok(Vec::new())
    }

    /// Snapshot of the remote profile set with full bodies. Used for
    /// per-preset diff views. Returns `None` if the remote is empty / not
    /// initialised. Default impl is `Ok(None)` for providers that haven't
    /// been wired up yet.
    async fn read_remote_set(&self) -> Result<Option<ProfileSet>, ProviderError> {
        Ok(None)
    }

    /// Read the remote profile set as it existed at `anchor`. Used by the
    /// rollback flow — the orchestrator then writes the returned set to the
    /// local OrcaSlicer profile dir, the same way `download` does.
    async fn read_remote_set_at(
        &self,
        _anchor: &HistoryAnchor,
        _ctx: &SyncCtx,
    ) -> Result<ProfileSet, ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!(
            "rollback not supported by this provider"
        )))
    }

    /// Append history events without otherwise touching the remote. Used by
    /// rollback to record "this device restored to <event>" so the timeline
    /// reflects the action. Default impl errors so providers must opt in.
    async fn append_history(&self, _events: &[HistoryEvent]) -> Result<(), ProviderError> {
        Err(ProviderError::Other(anyhow::anyhow!(
            "appending history not supported by this provider"
        )))
    }
}

/// Append `events` to `existing`, sort newest-first, and truncate to
/// `HISTORY_LIMIT`. Shared by every provider's upload path.
pub fn merge_history(
    mut existing: Vec<HistoryEvent>,
    events: &[HistoryEvent],
) -> Vec<HistoryEvent> {
    existing.extend(events.iter().cloned());
    existing.sort_by(|a, b| b.at.cmp(&a.at));
    existing.truncate(HISTORY_LIMIT);
    existing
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
