//! Live-sync state: builds the active `SyncProvider` from the persisted
//! onboarding draft, runs upload/download tasks one at a time, and streams
//! progress events to the frontend.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use orcasync_core::{ProfileKind, ProfileSet};
use orcasync_providers::{
    HistoryDirection, HistoryEvent, ProgressEvent, ProviderConfig, ProviderKind, SyncCtx,
    SyncProvider, SyncStatus,
};
use provider_github::GitHubProvider;
use provider_localfs::LocalFsProvider;
use tauri::{AppHandle, Emitter, Runtime};
use tokio::sync::Mutex;

use crate::error::AppError;
use crate::history;
use crate::onboarding;
use crate::settings;
use chrono::Utc;
use uuid::Uuid;

pub const PROGRESS_EVENT: &str = "sync:progress";

#[derive(Default)]
pub struct Sync {
    /// Cancel flag of the currently-running operation, or `None` if idle.
    running: Mutex<Option<Arc<AtomicBool>>>,
}

impl Sync {
    pub async fn cancel(&self) {
        let guard = self.running.lock().await;
        if let Some(flag) = guard.as_ref() {
            flag.store(true, Ordering::Relaxed);
        }
    }

    /// Reserve the running slot. Returns the cancel flag the caller hands
    /// to `SyncCtx`. Errors if a sync is already in flight.
    async fn begin(&self) -> Result<Arc<AtomicBool>, AppError> {
        let mut guard = self.running.lock().await;
        if guard.is_some() {
            return Err(AppError::Message("sync already in progress".into()));
        }
        let flag = Arc::new(AtomicBool::new(false));
        *guard = Some(flag.clone());
        Ok(flag)
    }

    async fn end(&self) {
        let mut guard = self.running.lock().await;
        *guard = None;
    }
}

/// Build the active provider from the persisted onboarding config + GitHub
/// token. Called fresh per IPC so config changes are picked up without a
/// restart.
pub fn build_provider<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<Box<dyn SyncProvider>, AppError> {
    let draft = onboarding::load(app)?;
    let config = draft
        .config
        .ok_or_else(|| AppError::Message("onboarding not complete".into()))?;
    match config {
        ProviderConfig::GitHub { repo, branch, .. } => {
            let token = onboarding::load_github_token(app)?
                .ok_or_else(|| AppError::Message("not signed in to github".into()))?
                .access_token;
            let (owner, name) = repo
                .split_once('/')
                .ok_or_else(|| AppError::Message(format!("malformed repo `{repo}`")))?;
            let repo_dir =
                GitHubProvider::default_repo_dir(owner, name).map_err(AppError::from)?;
            Ok(Box::new(GitHubProvider::new(
                owner, name, branch, token, repo_dir,
            )))
        }
        ProviderConfig::LocalFs { root } => {
            Ok(Box::new(LocalFsProvider::new(PathBuf::from(root))))
        }
        ProviderConfig::Git { .. } | ProviderConfig::GoogleDrive { .. } => Err(
            AppError::Message("provider not supported in this build yet".into()),
        ),
    }
}

fn make_ctx<R: Runtime>(app: AppHandle<R>, cancel: Arc<AtomicBool>) -> SyncCtx {
    let app_for_emit = app.clone();
    SyncCtx::new(
        move |ev| {
            let _ = app_for_emit.emit(PROGRESS_EVENT, ev);
        },
        cancel,
    )
}

pub async fn get_status<R: Runtime>(app: &AppHandle<R>) -> Result<SyncStatus, AppError> {
    let provider = build_provider(app)?;
    Ok(provider.status().await.map_err(AppError::from)?)
}

pub async fn get_profile_diff<R: Runtime>(
    app: &AppHandle<R>,
    kind: ProfileKind,
    id: String,
) -> Result<crate::commands::ProfileDiff, AppError> {
    let provider = build_provider(app)?;

    let local_root = settings::effective_profile_dir(app)?;
    let local_id = id.clone();
    let local_kind = kind;
    let local_set = tokio::task::spawn_blocking(move || orcasync_fs::scan_profiles(&local_root))
        .await
        .map_err(|e| AppError::Message(e.to_string()))?
        .map_err(|e| AppError::Message(e.to_string()))?;
    let local = local_set
        .profiles
        .into_iter()
        .find(|p| p.kind == local_kind && p.id == local_id)
        .map(|p| p.body);

    let remote_set = provider.read_remote_set().await.map_err(AppError::from)?;
    let remote = remote_set.and_then(|set| {
        set.profiles
            .into_iter()
            .find(|p| p.kind == kind && p.id == id)
            .map(|p| p.body)
    });

    Ok(crate::commands::ProfileDiff {
        kind,
        id,
        local,
        remote,
    })
}

fn provider_kind<R: Runtime>(app: &AppHandle<R>) -> Result<ProviderKind, AppError> {
    let draft = onboarding::load(app)?;
    draft
        .config
        .map(|c| c.kind())
        .ok_or_else(|| AppError::Message("onboarding not complete".into()))
}

pub async fn run_upload<R: Runtime>(
    app: AppHandle<R>,
    sync: &Sync,
) -> Result<(), AppError> {
    let cancel = sync.begin().await?;
    let result = run_upload_inner(app.clone(), cancel.clone()).await;
    sync.end().await;
    if let Err(e) = &result {
        let _ = app.emit(
            PROGRESS_EVENT,
            ProgressEvent::Failed {
                message: e.to_string(),
            },
        );
    }
    result
}

async fn run_upload_inner<R: Runtime>(
    app: AppHandle<R>,
    cancel: Arc<AtomicBool>,
) -> Result<(), AppError> {
    let provider = build_provider(&app)?;
    let kind = provider_kind(&app)?;
    // Snapshot whether the remote is currently empty so we can label the
    // first successful upload as "Backup created".
    let pre_status = provider.status().await.map_err(AppError::from)?;
    let was_empty = pre_status
        .remote
        .manifest
        .as_ref()
        .map(|m| m.entries.is_empty())
        .unwrap_or(true);

    let local_root = settings::effective_profile_dir(&app)?;
    let set = tokio::task::spawn_blocking(move || orcasync_fs::scan_profiles(&local_root))
        .await
        .map_err(|e| AppError::Message(e.to_string()))?
        .map_err(|e| AppError::Message(e.to_string()))?;
    let files = set.profiles.len();

    let event = HistoryEvent {
        id: Uuid::new_v4(),
        dir: if was_empty {
            HistoryDirection::Init
        } else {
            HistoryDirection::Upload
        },
        at: Utc::now(),
        host: history::current_host(),
        files,
        provider: kind,
        success: true,
        message: None,
    };

    let ctx = make_ctx(app, cancel);
    provider
        .upload(&set, std::slice::from_ref(&event), &ctx)
        .await
        .map_err(AppError::from)?;
    Ok(())
}

pub async fn run_download<R: Runtime>(
    app: AppHandle<R>,
    sync: &Sync,
) -> Result<(), AppError> {
    let cancel = sync.begin().await?;
    let result = run_download_inner(app.clone(), cancel.clone()).await;
    sync.end().await;
    if let Err(e) = &result {
        let _ = app.emit(
            PROGRESS_EVENT,
            ProgressEvent::Failed {
                message: e.to_string(),
            },
        );
    }
    result
}

async fn run_download_inner<R: Runtime>(
    app: AppHandle<R>,
    cancel: Arc<AtomicBool>,
) -> Result<(), AppError> {
    let provider = build_provider(&app)?;
    let ctx = make_ctx(app.clone(), cancel);
    let set = provider.download(&ctx).await.map_err(AppError::from)?;
    write_local_profile_set(&app, &set).await?;
    Ok(())
}

pub async fn list_history<R: Runtime>(app: &AppHandle<R>) -> Result<Vec<HistoryEvent>, AppError> {
    let provider = build_provider(app)?;
    let mut events = provider.read_history().await.map_err(AppError::from)?;
    events.sort_by(|a, b| b.at.cmp(&a.at));
    Ok(events)
}

/// Replace the OrcaSlicer profile dir contents with `set`. Files in the
/// kind directories that aren't in the incoming set are removed; incoming
/// files are written via tmp+rename.
async fn write_local_profile_set<R: Runtime>(
    app: &AppHandle<R>,
    set: &ProfileSet,
) -> Result<(), AppError> {
    let root = settings::effective_profile_dir(app)?;

    // Group incoming by kind so we know which existing files to keep.
    let mut wanted: std::collections::HashMap<ProfileKind, HashSet<String>> =
        std::collections::HashMap::new();
    for p in &set.profiles {
        wanted
            .entry(p.kind)
            .or_default()
            .insert(format!("{}.json", p.id));
    }

    for kind in ProfileKind::ALL {
        let dir = root.join(kind.orca_dir());
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| AppError::Message(format!("create_dir_all {}: {e}", dir.display())))?;
        // Delete files no longer in the set.
        let empty = HashSet::new();
        let want = wanted.get(&kind).unwrap_or(&empty);
        let mut rd = tokio::fs::read_dir(&dir)
            .await
            .map_err(|e| AppError::Message(format!("read_dir {}: {e}", dir.display())))?;
        while let Some(entry) = rd
            .next_entry()
            .await
            .map_err(|e| AppError::Message(e.to_string()))?
        {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if !name_str.ends_with(".json") {
                continue;
            }
            if !want.contains(name_str.as_ref()) {
                let _ = tokio::fs::remove_file(entry.path()).await;
            }
        }
    }

    // Write incoming via tmp+rename.
    for p in &set.profiles {
        let dir = root.join(p.kind.orca_dir());
        let final_path = dir.join(format!("{}.json", p.id));
        let tmp_path = dir.join(format!(".{}.json.tmp", p.id));
        let bytes = serde_json::to_vec_pretty(&p.body).map_err(|e| AppError::Message(e.to_string()))?;
        tokio::fs::write(&tmp_path, &bytes)
            .await
            .map_err(|e| AppError::Message(format!("write {}: {e}", tmp_path.display())))?;
        tokio::fs::rename(&tmp_path, &final_path)
            .await
            .map_err(|e| AppError::Message(format!("rename {}: {e}", final_path.display())))?;
    }
    Ok(())
}

