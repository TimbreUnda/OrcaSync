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

/// Default OrcaSlicer "user" profile directory for the current OS.
///
/// - Windows: `%APPDATA%\OrcaSlicer\user`
/// - macOS:   `~/Library/Application Support/OrcaSlicer/user`
/// - Linux:   `~/.config/OrcaSlicer/user`
pub fn default_orca_user_dir() -> Result<PathBuf, FsError> {
    let dirs = directories::BaseDirs::new().ok_or(FsError::NoConfigDir)?;
    Ok(dirs.config_dir().join("OrcaSlicer").join("user"))
}

/// Walk the given OrcaSlicer-style profile root and load every profile JSON
/// found under `printer/`, `filament/`, `process/` (recursive).
pub fn scan_profiles(root: &Path) -> Result<ProfileSet, FsError> {
    let mut set = ProfileSet::default();
    if !root.exists() {
        return Ok(set);
    }
    for kind in ProfileKind::ALL {
        let dir = root.join(kind.dir());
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
        fs::create_dir_all(tmp.join("printer")).unwrap();
        fs::write(tmp.join("printer/p1.json"), r#"{"name":"P1"}"#).unwrap();
        fs::write(tmp.join("printer/p2.json"), r#"{"name":"P2"}"#).unwrap();

        let set = scan_profiles(&tmp).unwrap();
        assert_eq!(set.profiles.len(), 2);
        let _ = fs::remove_dir_all(&tmp);
    }
}
