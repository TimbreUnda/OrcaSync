//! OrcaSlicer profile filesystem helpers: locate the per-OS user profile
//! directory, scan profiles into a [`ProfileSet`], and (later) watch for
//! changes.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use orcasync_core::{Profile, ProfileKind, ProfileSet};

pub mod process;

#[derive(Debug, thiserror::Error)]
pub enum FsError {
    #[error("could not resolve user config directory")]
    NoConfigDir,
    #[error("io {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("parse {path}: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error(transparent)]
    Core(#[from] orcasync_core::CoreError),
    #[error(
        "OrcaSlicer is running. Close it before continuing — it caches profiles in memory and \
         may hold files open on Windows, so changes won't be applied cleanly until you restart it."
    )]
    OrcaRunning,
}

/// Active OrcaSlicer profile directory for the current OS.
///
/// OrcaSlicer stores user profiles under `<OrcaSlicer>/user/<profile>/...`,
/// where `<profile>` defaults to `default` but can be renamed. We pick:
///
/// 1. `user/default` if it exists,
/// 2. otherwise the first child of `user/` that contains a `machine/`,
///    `filament/`, or `process/` subdir,
/// 3. otherwise `user/default` as a fallback (will be created on first write).
///
/// Base paths:
/// - Windows: `%APPDATA%\OrcaSlicer\user\<profile>`
/// - macOS:   `~/Library/Application Support/OrcaSlicer/user/<profile>`
/// - Linux:   `~/.config/OrcaSlicer/user/<profile>`
pub fn default_orca_user_dir() -> Result<PathBuf, FsError> {
    use orcasync_core::ProfileKind;
    let dirs = directories::BaseDirs::new().ok_or(FsError::NoConfigDir)?;
    let user_root = dirs.config_dir().join("OrcaSlicer").join("user");

    let default = user_root.join("default");
    if default.is_dir() {
        return Ok(default);
    }

    if let Ok(rd) = std::fs::read_dir(&user_root) {
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            if ProfileKind::ALL.iter().any(|k| p.join(k.orca_dir()).is_dir()) {
                return Ok(p);
            }
        }
    }

    Ok(default)
}

/// Walk the given OrcaSlicer-style profile root and load every profile JSON
/// found under `printer/`, `filament/`, `process/` (recursive).
pub fn scan_profiles(root: &Path) -> Result<ProfileSet, FsError> {
    let mut set = ProfileSet::default();
    if !root.exists() {
        return Ok(set);
    }
    for kind in ProfileKind::ALL {
        let dir = root.join(kind.orca_dir());
        if !dir.exists() {
            continue;
        }
        for entry in walkdir::WalkDir::new(&dir)
            .into_iter()
            .filter_map(Result::ok)
        {
            let path = entry.path();
            if !entry.file_type().is_file() {
                continue;
            }
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let id = match path.file_stem().and_then(|s| s.to_str()) {
                Some(s) => s.to_owned(),
                None => continue,
            };
            let bytes = std::fs::read(path).map_err(|e| FsError::Io {
                path: path.into(),
                source: e,
            })?;
            let body: serde_json::Value =
                serde_json::from_slice(&bytes).map_err(|e| FsError::Parse {
                    path: path.into(),
                    source: e,
                })?;
            let profile = Profile::from_body(id, kind, body)?;
            set.profiles.push(profile);
        }
    }
    Ok(set)
}

/// Latest mtime of any file under `root` (recursively). Returns `None` if
/// the directory is empty or doesn't exist. Used by providers to populate
/// `SideStatus.last_modified` for the local side of a sync.
pub fn dir_last_modified(root: &Path) -> Option<chrono::DateTime<chrono::Utc>> {
    if !root.exists() {
        return None;
    }
    let mut latest: Option<std::time::SystemTime> = None;
    for entry in walkdir::WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if let Ok(modified) = meta.modified() {
                latest = Some(latest.map_or(modified, |l| l.max(modified)));
            }
        }
    }
    latest.map(chrono::DateTime::<chrono::Utc>::from)
}

/// Replace the contents of an OrcaSlicer profile root with `set`, atomically
/// per file: stage every incoming profile as `<id>.json.new`, rename into
/// place once all stages succeed, then sweep `.json` files that aren't part
/// of the new set. Refuses to run while OrcaSlicer is open — Orca caches
/// profiles in memory and on Windows holds them open, so a write while it's
/// running risks conflicts and won't be visible until restart.
pub async fn write_profile_set(root: &Path, set: &ProfileSet) -> Result<(), FsError> {
    if process::is_orca_running() {
        return Err(FsError::OrcaRunning);
    }

    let mut wanted: HashMap<ProfileKind, HashSet<String>> = HashMap::new();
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
            .map_err(|e| FsError::Io {
                path: dir,
                source: e,
            })?;
    }

    // Sweep stale `.new` files from a previous interrupted run before we
    // start staging — otherwise we could rename someone else's leftover and
    // corrupt unrelated profiles.
    for kind in ProfileKind::ALL {
        let dir = root.join(kind.orca_dir());
        let mut rd = match tokio::fs::read_dir(&dir).await {
            Ok(rd) => rd,
            Err(_) => continue,
        };
        while let Some(entry) = rd.next_entry().await.map_err(|e| FsError::Io {
            path: dir.clone(),
            source: e,
        })? {
            let name = entry.file_name();
            if name.to_string_lossy().ends_with(".json.new") {
                let _ = tokio::fs::remove_file(entry.path()).await;
            }
        }
    }

    // Phase 1: stage every incoming file as `<id>.json.new`.
    let mut staged: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(set.profiles.len());
    let mut stage_err: Option<FsError> = None;
    for p in &set.profiles {
        let dir = root.join(p.kind.orca_dir());
        let final_path = dir.join(format!("{}.json", p.id));
        let stage_path = dir.join(format!("{}.json.new", p.id));
        let bytes = match serde_json::to_vec_pretty(&p.body) {
            Ok(b) => b,
            Err(e) => {
                stage_err = Some(FsError::Parse {
                    path: stage_path.clone(),
                    source: e,
                });
                break;
            }
        };
        if let Err(e) = tokio::fs::write(&stage_path, &bytes).await {
            stage_err = Some(FsError::Io {
                path: stage_path,
                source: e,
            });
            break;
        }
        staged.push((stage_path, final_path));
    }
    if let Some(e) = stage_err {
        for (stage_path, _) in &staged {
            let _ = tokio::fs::remove_file(stage_path).await;
        }
        return Err(e);
    }

    // Phase 2: commit. Per-file rename is atomic on POSIX and on Windows.
    for (stage_path, final_path) in &staged {
        tokio::fs::rename(stage_path, final_path)
            .await
            .map_err(|e| FsError::Io {
                path: final_path.clone(),
                source: e,
            })?;
    }

    // Phase 3: prune files that aren't in the new set.
    for kind in ProfileKind::ALL {
        let dir = root.join(kind.orca_dir());
        let empty = HashSet::new();
        let want = wanted.get(&kind).unwrap_or(&empty);
        let mut rd = tokio::fs::read_dir(&dir).await.map_err(|e| FsError::Io {
            path: dir.clone(),
            source: e,
        })?;
        while let Some(entry) = rd.next_entry().await.map_err(|e| FsError::Io {
            path: dir.clone(),
            source: e,
        })? {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if !name_str.ends_with(".json") || name_str.ends_with(".json.new") {
                continue;
            }
            if !want.contains(name_str.as_ref()) {
                let _ = tokio::fs::remove_file(entry.path()).await;
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn scan_finds_profiles() {
        let tmp = std::env::temp_dir().join(format!(
            "orcasync-fs-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(tmp.join("machine")).unwrap();
        fs::write(tmp.join("machine/p1.json"), r#"{"name":"P1"}"#).unwrap();
        fs::write(tmp.join("machine/p2.json"), r#"{"name":"P2"}"#).unwrap();

        let set = scan_profiles(&tmp).unwrap();
        assert_eq!(set.profiles.len(), 2);
        let _ = fs::remove_dir_all(&tmp);
    }
}
