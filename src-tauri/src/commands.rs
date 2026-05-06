use std::path::{Path, PathBuf};

use orcasync_core::{Manifest, ManifestDiff, ProfileSet};
use orcasync_providers::{OnboardingDraft, ProviderConfig, ProviderKind, SyncProvider};
use provider_localfs::LocalFsProvider;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime};

use crate::error::AppError;
use crate::onboarding;

#[tauri::command]
pub fn greet(name: &str) -> String {
    format!("Hello, {name}! Welcome to OrcaSync.")
}

#[tauri::command]
pub fn default_profile_dir() -> Result<String, AppError> {
    let p = orcasync_fs::default_orca_user_dir().map_err(map_err)?;
    Ok(p.to_string_lossy().into_owned())
}

/// Scan the local OrcaSlicer user dir and return its manifest (no bodies).
#[tauri::command]
pub fn scan_local_manifest() -> Result<Manifest, AppError> {
    let root = orcasync_fs::default_orca_user_dir().map_err(map_err)?;
    let set = orcasync_fs::scan_profiles(&root).map_err(map_err)?;
    Ok(set.manifest())
}

/// Diff the local OrcaSlicer profiles against a localfs/SMB share root,
/// without writing anything. Useful for "preview" UI before push/pull.
#[tauri::command]
pub async fn local_sync_diff(remote_root: String) -> Result<ManifestDiff, AppError> {
    let local_root = orcasync_fs::default_orca_user_dir().map_err(map_err)?;
    let local_set: ProfileSet =
        tokio::task::spawn_blocking(move || orcasync_fs::scan_profiles(&local_root))
            .await
            .map_err(|e| AppError::Message(e.to_string()))?
            .map_err(map_err)?;

    let remote = LocalFsProvider::new(PathBuf::from(remote_root));
    let remote_manifest = remote.list().await.map_err(map_err)?;

    Ok(local_set.manifest().diff(&remote_manifest))
}

// ---------------------------------------------------------------------------
// Onboarding
// ---------------------------------------------------------------------------

/// Catalog entry returned to the onboarding screen — drives the tile grid.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderKindInfo {
    pub id: ProviderKind,
    pub label: String,
    pub group: ProviderKindGroup,
    pub desc: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKindGroup {
    Recommended,
    Cloud,
}

#[tauri::command]
pub fn list_provider_kinds() -> Vec<ProviderKindInfo> {
    vec![
        ProviderKindInfo {
            id: ProviderKind::GitHub,
            label: "GitHub".into(),
            group: ProviderKindGroup::Recommended,
            desc: "Versioned · diffs · branches".into(),
        },
        ProviderKindInfo {
            id: ProviderKind::Git,
            label: "Git (custom remote)".into(),
            group: ProviderKindGroup::Recommended,
            desc: "Self-hosted, GitLab, Gitea…".into(),
        },
        ProviderKindInfo {
            id: ProviderKind::GoogleDrive,
            label: "Google Drive".into(),
            group: ProviderKindGroup::Cloud,
            desc: "Snapshots in a folder you choose".into(),
        },
        ProviderKindInfo {
            id: ProviderKind::LocalFs,
            label: "Local folder / NAS".into(),
            group: ProviderKindGroup::Cloud,
            desc: "Syncthing, Dropbox folder, SMB share".into(),
        },
    ]
}

#[tauri::command]
pub fn get_onboarding_draft<R: Runtime>(app: AppHandle<R>) -> Result<OnboardingDraft, AppError> {
    onboarding::load(&app)
}

#[tauri::command]
pub fn set_onboarding_kind<R: Runtime>(
    app: AppHandle<R>,
    kind: ProviderKind,
) -> Result<OnboardingDraft, AppError> {
    let mut draft = onboarding::load(&app)?;
    if draft.kind != Some(kind) {
        draft.config = None;
    }
    draft.kind = Some(kind);
    draft.updated_at = Some(chrono::Utc::now());
    onboarding::save(&app, &draft)?;
    Ok(draft)
}

#[tauri::command]
pub fn set_onboarding_encrypt<R: Runtime>(
    app: AppHandle<R>,
    encrypt: bool,
) -> Result<OnboardingDraft, AppError> {
    let mut draft = onboarding::load(&app)?;
    draft.encrypt = encrypt;
    draft.updated_at = Some(chrono::Utc::now());
    onboarding::save(&app, &draft)?;
    Ok(draft)
}

#[tauri::command]
pub fn clear_onboarding_draft<R: Runtime>(app: AppHandle<R>) -> Result<(), AppError> {
    onboarding::clear(&app)
}

/// Provider-specific shape check. Used by the wizard's later screens before
/// they advance — defined here so the IPC surface is stable from the start.
#[tauri::command]
pub async fn validate_provider_config(config: ProviderConfig) -> Result<(), AppError> {
    match &config {
        ProviderConfig::GitHub { repo, .. } => {
            provider_github::validate_repo(repo).await?;
        }
        ProviderConfig::Git { remote_url, .. } => {
            provider_github::parse_git_remote(remote_url).await?;
        }
        ProviderConfig::GoogleDrive { .. } => {
            // No shape-only check; real validation happens once OAuth lands.
        }
        ProviderConfig::LocalFs { root } => {
            let info = provider_localfs::validate_root(Path::new(root)).await?;
            if !info.exists {
                return Err(AppError::Message(format!("path does not exist: {root}")));
            }
            if !info.writable {
                return Err(AppError::Message(format!("path is not writable: {root}")));
            }
        }
    }
    Ok(())
}

fn map_err<E: std::fmt::Display>(e: E) -> AppError {
    AppError::Message(e.to_string())
}
