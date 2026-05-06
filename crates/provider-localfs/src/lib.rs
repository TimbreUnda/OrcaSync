//! Local / SMB share provider. Treats the remote as a directory; on Windows
//! that includes UNC paths (`\\server\share\...`). On macOS/Linux the share is
//! expected to be pre-mounted by the OS.
//!
//! # On-disk layout
//!
//! ```text
//! <root>/
//!   printer/<id>.json
//!   filament/<id>.json
//!   process/<id>.json
//! ```

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use orcasync_core::{Manifest, Profile, ProfileKind, ProfileSet};
use orcasync_providers::{ProviderError, SyncProvider, SyncReport};
use serde::{Deserialize, Serialize};
use tokio::fs;

pub struct LocalFsProvider {
    pub root: PathBuf,
}

impl LocalFsProvider {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn kind_dir(&self, kind: ProfileKind) -> PathBuf {
        self.root.join(kind.dir())
    }

    async fn ensure_dirs(&self) -> std::io::Result<()> {
        for k in ProfileKind::ALL {
            fs::create_dir_all(self.kind_dir(k)).await?;
        }
        Ok(())
    }

    async fn read_kind(&self, kind: ProfileKind) -> Result<Vec<Profile>, ProviderError> {
        let dir = self.kind_dir(kind);
        let mut out = Vec::new();
        let mut rd = match fs::read_dir(&dir).await {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
            Err(e) => return Err(io_err(e, &dir)),
        };
        while let Some(entry) = rd.next_entry().await.map_err(|e| io_err(e, &dir))? {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let id = match path.file_stem().and_then(|s| s.to_str()) {
                Some(s) => s.to_owned(),
                None => continue,
            };
            let bytes = fs::read(&path).await.map_err(|e| io_err(e, &path))?;
            let body: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| {
                ProviderError::Other(anyhow::anyhow!("parse {}: {e}", path.display()))
            })?;
            let p =
                Profile::from_body(id, kind, body).map_err(|e| ProviderError::Other(e.into()))?;
            out.push(p);
        }
        Ok(out)
    }

    async fn write_profile(&self, p: &Profile) -> Result<(), ProviderError> {
        let dir = self.kind_dir(p.kind);
        fs::create_dir_all(&dir)
            .await
            .map_err(|e| io_err(e, &dir))?;
        let final_path = dir.join(format!("{}.json", p.id));
        let tmp_path = dir.join(format!(".{}.json.tmp", p.id));
        let bytes =
            serde_json::to_vec_pretty(&p.body).map_err(|e| ProviderError::Other(e.into()))?;
        fs::write(&tmp_path, &bytes)
            .await
            .map_err(|e| io_err(e, &tmp_path))?;
        fs::rename(&tmp_path, &final_path)
            .await
            .map_err(|e| io_err(e, &final_path))?;
        Ok(())
    }
}

fn io_err(e: std::io::Error, path: &Path) -> ProviderError {
    ProviderError::Other(anyhow::anyhow!("io {}: {e}", path.display()))
}

/// Result of poking at a candidate localfs/SMB root before the user commits
/// to it. The wizard's "Choose folder" screen uses this to show a green
/// checkmark + a peek at any existing manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RootInfo {
    pub root: String,
    pub exists: bool,
    pub writable: bool,
    pub existing_manifest: Option<Manifest>,
}

/// Probe a candidate root: check it exists, try a tmp-file write to check
/// writability, and if a profile layout is already there, return its
/// manifest so the UI can preview what would be merged.
pub async fn validate_root(path: &Path) -> Result<RootInfo, ProviderError> {
    let exists = fs::metadata(path).await.is_ok();
    if !exists {
        return Ok(RootInfo {
            root: path.display().to_string(),
            exists: false,
            writable: false,
            existing_manifest: None,
        });
    }

    let probe = path.join(".orcasync-write-probe");
    let writable = match fs::write(&probe, b"").await {
        Ok(()) => {
            let _ = fs::remove_file(&probe).await;
            true
        }
        Err(_) => false,
    };

    let provider = LocalFsProvider::new(path.to_path_buf());
    let existing_manifest = match provider.list().await {
        Ok(m) if !m.entries.is_empty() => Some(m),
        _ => None,
    };

    Ok(RootInfo {
        root: path.display().to_string(),
        exists: true,
        writable,
        existing_manifest,
    })
}

#[async_trait]
impl SyncProvider for LocalFsProvider {
    fn id(&self) -> &str {
        "localfs"
    }

    async fn list(&self) -> Result<Manifest, ProviderError> {
        Ok(self.pull().await?.manifest())
    }

    async fn pull(&self) -> Result<ProfileSet, ProviderError> {
        let mut set = ProfileSet::default();
        for k in ProfileKind::ALL {
            set.profiles.extend(self.read_kind(k).await?);
        }
        Ok(set)
    }

    async fn push(&self, profiles: &ProfileSet) -> Result<SyncReport, ProviderError> {
        self.ensure_dirs()
            .await
            .map_err(|e| io_err(e, &self.root))?;
        let mut pushed = 0usize;
        for p in &profiles.profiles {
            self.write_profile(p).await?;
            pushed += 1;
        }
        Ok(SyncReport {
            pulled: 0,
            pushed,
            conflicts: vec![],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orcasync_core::ProfileKind;
    use serde_json::json;

    fn tmp_dir() -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("orcasync-test-{}", uuid_like()));
        p
    }

    fn uuid_like() -> String {
        use std::time::{SystemTime, UNIX_EPOCH};
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        format!("{n:x}")
    }

    #[tokio::test]
    async fn roundtrip_push_then_pull() {
        let root = tmp_dir();
        let provider = LocalFsProvider::new(&root);
        let mut set = ProfileSet::default();
        set.profiles.push(
            Profile::from_body(
                "test-printer".into(),
                ProfileKind::Printer,
                json!({"name": "Test", "nozzle": 0.4}),
            )
            .unwrap(),
        );
        provider.push(&set).await.unwrap();

        let pulled = provider.pull().await.unwrap();
        assert_eq!(pulled.profiles.len(), 1);
        assert_eq!(pulled.profiles[0].id, "test-printer");
        assert_eq!(
            pulled.profiles[0].content_hash,
            set.profiles[0].content_hash
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn validate_root_reports_writable_and_picks_up_manifest() {
        let root = tmp_dir();
        std::fs::create_dir_all(&root).unwrap();

        let info = validate_root(&root).await.unwrap();
        assert!(info.exists);
        assert!(info.writable);
        assert!(info.existing_manifest.is_none());

        let provider = LocalFsProvider::new(&root);
        let mut set = ProfileSet::default();
        set.profiles.push(
            Profile::from_body("p1".into(), ProfileKind::Printer, json!({"name": "P1"})).unwrap(),
        );
        provider.push(&set).await.unwrap();

        let info = validate_root(&root).await.unwrap();
        assert_eq!(info.existing_manifest.map(|m| m.entries.len()), Some(1));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn validate_root_handles_missing_path() {
        let mut p = std::env::temp_dir();
        p.push(format!("orcasync-missing-{}", uuid_like()));
        let info = validate_root(&p).await.unwrap();
        assert!(!info.exists);
        assert!(!info.writable);
    }
}
