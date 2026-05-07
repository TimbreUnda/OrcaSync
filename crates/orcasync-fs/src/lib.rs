//! OrcaSlicer profile filesystem helpers: locate the per-OS user profile
//! directory, scan profiles into a [`ProfileSet`], and (later) watch for
//! changes.

use std::path::{Path, PathBuf};

use orcasync_core::{Profile, ProfileKind, ProfileSet};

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
