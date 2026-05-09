use std::path::{Path, PathBuf};

use orcasync_core::{Manifest, ManifestDiff, ProfileKind, ProfileSet};
use orcasync_providers::{
    HistoryAnchor, HistoryEvent, OnboardingDraft, ProviderConfig, ProviderKind, SyncStatus,
};
use provider_localfs::LocalFsProvider;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime, State};

use crate::error::AppError;
use crate::history;
use crate::onboarding;
use crate::settings::{self, AppSettings};
use crate::sync::Sync;

#[tauri::command]
pub fn greet(name: &str) -> String {
    format!("Hello, {name}! Welcome to OrcaSync.")
}

#[tauri::command]
pub fn default_profile_dir<R: Runtime>(app: AppHandle<R>) -> Result<String, AppError> {
    let p = settings::effective_profile_dir(&app)?;
    Ok(p.to_string_lossy().into_owned())
}

/// Scan the local OrcaSlicer user dir and return its manifest (no bodies).
#[tauri::command]
pub fn scan_local_manifest<R: Runtime>(app: AppHandle<R>) -> Result<Manifest, AppError> {
    let root = settings::effective_profile_dir(&app)?;
    let set = orcasync_fs::scan_profiles(&root).map_err(map_err)?;
    Ok(set.manifest())
}

/// Diff the local OrcaSlicer profiles against a localfs/SMB share root,
/// without writing anything. Useful for "preview" UI before push/pull.
#[tauri::command]
pub async fn local_sync_diff<R: Runtime>(
    app: AppHandle<R>,
    remote_root: String,
) -> Result<ManifestDiff, AppError> {
    let local_root = settings::effective_profile_dir(&app)?;
    let local_set: ProfileSet =
        tokio::task::spawn_blocking(move || orcasync_fs::scan_profiles(&local_root))
            .await
            .map_err(|e| AppError::Message(e.to_string()))?
            .map_err(map_err)?;

    let remote = LocalFsProvider::new(PathBuf::from(remote_root));
    let remote_manifest = remote.read_remote_manifest().await.map_err(map_err)?;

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
pub fn set_onboarding_config<R: Runtime>(
    app: AppHandle<R>,
    config: ProviderConfig,
) -> Result<OnboardingDraft, AppError> {
    let mut draft = onboarding::load(&app)?;
    draft.kind = Some(config.kind());
    draft.config = Some(config);
    draft.updated_at = Some(chrono::Utc::now());
    onboarding::save(&app, &draft)?;
    Ok(draft)
}

#[tauri::command]
pub fn set_onboarding_auto_sync<R: Runtime>(
    app: AppHandle<R>,
    auto_sync: bool,
) -> Result<OnboardingDraft, AppError> {
    let mut draft = onboarding::load(&app)?;
    draft.auto_sync = Some(auto_sync);
    draft.updated_at = Some(chrono::Utc::now());
    onboarding::save(&app, &draft)?;
    Ok(draft)
}

#[tauri::command]
pub fn complete_onboarding<R: Runtime>(app: AppHandle<R>) -> Result<OnboardingDraft, AppError> {
    let mut draft = onboarding::load(&app)?;
    if draft.config.is_none() {
        return Err(AppError::Message(
            "cannot complete onboarding without a provider config".into(),
        ));
    }
    let now = chrono::Utc::now();
    draft.completed_at = Some(now);
    draft.updated_at = Some(now);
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

// ---------------------------------------------------------------------------
// GitHub OAuth (device flow)
// ---------------------------------------------------------------------------

/// OAuth client id of the public OrcaSync GitHub App. Safe to embed —
/// device-flow security relies on the user-confirmed code, not on the
/// client id being secret. Configured via environment so it can be swapped
/// in dev/staging without recompiling, but we ship a sensible default.
const GITHUB_OAUTH_CLIENT_ID: &str = match option_env!("ORCASYNC_GITHUB_CLIENT_ID") {
    Some(v) => v,
    None => "Ov23liqDQpMANyXY6anu",
};
const GITHUB_OAUTH_SCOPE: &str = "repo read:user";

#[tauri::command]
pub async fn github_begin_device_flow() -> Result<provider_github::DeviceCodeStart, AppError> {
    let start = provider_github::begin_device_flow(GITHUB_OAUTH_CLIENT_ID, GITHUB_OAUTH_SCOPE)
        .await
        .map_err(AppError::from)?;
    Ok(start)
}

#[tauri::command]
pub async fn github_poll_device_flow<R: Runtime>(
    app: AppHandle<R>,
    device_code: String,
) -> Result<provider_github::DeviceCodePoll, AppError> {
    let poll = provider_github::poll_device_flow(GITHUB_OAUTH_CLIENT_ID, &device_code)
        .await
        .map_err(AppError::from)?;
    if let provider_github::DeviceCodePoll::Authorized {
        access_token,
        token_type,
        scope,
    } = &poll
    {
        onboarding::save_github_token(
            &app,
            &onboarding::GitHubToken {
                access_token: access_token.clone(),
                token_type: token_type.clone(),
                scope: scope.clone(),
                obtained_at: chrono::Utc::now(),
            },
        )?;
        let mut draft = onboarding::load(&app)?;
        draft.kind = Some(orcasync_providers::ProviderKind::GitHub);
        draft.updated_at = Some(chrono::Utc::now());
        onboarding::save(&app, &draft)?;
    }
    Ok(poll)
}

#[tauri::command]
pub fn github_token_present<R: Runtime>(app: AppHandle<R>) -> Result<bool, AppError> {
    Ok(onboarding::load_github_token(&app)?.is_some())
}

fn require_github_token<R: Runtime>(app: &AppHandle<R>) -> Result<String, AppError> {
    onboarding::load_github_token(app)?
        .map(|t| t.access_token)
        .ok_or_else(|| AppError::Message("not signed in to github".into()))
}

#[tauri::command]
pub async fn github_fetch_user<R: Runtime>(
    app: AppHandle<R>,
) -> Result<provider_github::GitHubUser, AppError> {
    let token = require_github_token(&app)?;
    Ok(provider_github::fetch_user(&token).await?)
}

#[tauri::command]
pub async fn github_list_repos<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Vec<provider_github::GitHubRepo>, AppError> {
    let token = require_github_token(&app)?;
    Ok(provider_github::list_user_repos(&token).await?)
}

fn map_err<E: std::fmt::Display>(e: E) -> AppError {
    AppError::Message(e.to_string())
}

// ---------------------------------------------------------------------------
// Sync — status + transfer commands. Progress streams via the
// `sync:progress` Tauri event (see `crate::sync`).
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_sync_status<R: Runtime>(app: AppHandle<R>) -> Result<SyncStatus, AppError> {
    crate::sync::get_status(&app).await
}

#[derive(Debug, Serialize)]
pub struct ProfileDiff {
    pub kind: ProfileKind,
    pub id: String,
    pub local: Option<serde_json::Value>,
    pub remote: Option<serde_json::Value>,
}

/// Fetch local + remote bodies for a single preset so the UI can render a
/// per-key diff. Returns `None` on either side when that side is missing.
#[tauri::command]
pub async fn get_profile_diff<R: Runtime>(
    app: AppHandle<R>,
    kind: ProfileKind,
    id: String,
) -> Result<ProfileDiff, AppError> {
    crate::sync::get_profile_diff(&app, kind, id).await
}

#[tauri::command]
pub async fn start_upload<R: Runtime>(
    app: AppHandle<R>,
    sync: State<'_, Sync>,
) -> Result<(), AppError> {
    crate::sync::run_upload(app, sync.inner()).await
}

#[tauri::command]
pub async fn start_download<R: Runtime + 'static>(
    app: AppHandle<R>,
    sync: State<'_, Sync>,
) -> Result<(), AppError> {
    crate::sync::run_download(app, sync.inner()).await
}

#[tauri::command]
pub fn is_orca_running() -> bool {
    orcasync_fs::process::is_orca_running()
}

#[tauri::command]
pub async fn cancel_sync(sync: State<'_, Sync>) -> Result<(), AppError> {
    sync.cancel().await;
    Ok(())
}

#[tauri::command]
pub async fn rollback_to_history<R: Runtime + 'static>(
    app: AppHandle<R>,
    sync: State<'_, Sync>,
    anchor: HistoryAnchor,
) -> Result<(), AppError> {
    crate::sync::run_rollback(app, sync.inner(), anchor).await
}

// ---------------------------------------------------------------------------
// Host label, history, app settings
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn host_label() -> String {
    history::current_host()
}

#[tauri::command]
pub async fn list_history<R: Runtime>(app: AppHandle<R>) -> Result<Vec<HistoryEvent>, AppError> {
    crate::sync::list_history(&app).await
}

#[tauri::command]
pub fn get_app_settings<R: Runtime>(app: AppHandle<R>) -> Result<AppSettings, AppError> {
    settings::load(&app)
}

#[tauri::command]
pub fn set_profile_dir<R: Runtime>(
    app: AppHandle<R>,
    path: String,
) -> Result<AppSettings, AppError> {
    let p = PathBuf::from(&path);
    if !p.is_dir() {
        return Err(AppError::Message(format!("path is not a directory: {path}")));
    }
    let mut s = settings::load(&app)?;
    s.profile_dir_override = Some(p);
    settings::save(&app, &s)?;
    Ok(s)
}
