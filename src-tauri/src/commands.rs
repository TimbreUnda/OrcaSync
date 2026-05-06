use std::path::PathBuf;

use orcasync_core::{Manifest, ManifestDiff, ProfileSet};
use orcasync_providers::SyncProvider;
use provider_localfs::LocalFsProvider;

use crate::error::AppError;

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

fn map_err<E: std::fmt::Display>(e: E) -> AppError {
    AppError::Message(e.to_string())
}
