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
use orcasync_providers::{
    merge_history, HistoryEvent, ProgressEvent, ProviderError, SideStatus, SyncCtx, SyncProvider,
    SyncReport, SyncStatus, HISTORY_PATH,
};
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

    /// Read every profile under the root, ignoring missing kind dirs.
    async fn read_all(&self) -> Result<ProfileSet, ProviderError> {
        let mut set = ProfileSet::default();
        for k in ProfileKind::ALL {
            set.profiles.extend(self.read_kind(k).await?);
        }
        Ok(set)
    }

    /// Header-only manifest of the remote root. Used by `validate_root`,
    /// `status`, and the `local_sync_diff` IPC command.
    pub async fn read_remote_manifest(&self) -> Result<Manifest, ProviderError> {
        Ok(self.read_all().await?.manifest())
    }

    fn history_path(&self) -> PathBuf {
        self.root.join(HISTORY_PATH)
    }

    async fn read_history_file(&self) -> Result<Vec<HistoryEvent>, ProviderError> {
        let path = self.history_path();
        match fs::read(&path).await {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| {
                ProviderError::Other(anyhow::anyhow!("parse {}: {e}", path.display()))
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(io_err(e, &path)),
        }
    }

    async fn write_history_file(&self, events: &[HistoryEvent]) -> Result<(), ProviderError> {
        let path = self.history_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .await
                .map_err(|e| io_err(e, parent))?;
        }
        let bytes =
            serde_json::to_vec_pretty(events).map_err(|e| ProviderError::Other(e.into()))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, &bytes).await.map_err(|e| io_err(e, &tmp))?;
        fs::rename(&tmp, &path).await.map_err(|e| io_err(e, &path))?;
        Ok(())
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
    let existing_manifest = match provider.read_remote_manifest().await {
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

    async fn status(&self) -> Result<SyncStatus, ProviderError> {
        // Local side: the OrcaSlicer user dir on this machine.
        let local_root = orcasync_fs::default_orca_user_dir()
            .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?;
        let local_root_for_scan = local_root.clone();
        let local_set = tokio::task::spawn_blocking(move || {
            orcasync_fs::scan_profiles(&local_root_for_scan)
        })
        .await
        .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?
        .map_err(|e| ProviderError::Other(anyhow::anyhow!(e)))?;
        let local_manifest = local_set.manifest();
        let local_manifest_opt =
            (!local_manifest.entries.is_empty()).then_some(local_manifest);
        let local_root_for_mtime = local_root.clone();
        let local_mtime =
            tokio::task::spawn_blocking(move || orcasync_fs::dir_last_modified(&local_root_for_mtime))
                .await
                .ok()
                .flatten();

        // Remote side: the configured root.
        let remote_manifest = self.read_remote_manifest().await?;
        let remote_manifest_opt =
            (!remote_manifest.entries.is_empty()).then_some(remote_manifest);
        let root = self.root.clone();
        let remote_mtime =
            tokio::task::spawn_blocking(move || orcasync_fs::dir_last_modified(&root))
                .await
                .ok()
                .flatten();

        Ok(SyncStatus {
            local: SideStatus {
                last_modified: local_mtime,
                manifest: local_manifest_opt,
            },
            remote: SideStatus {
                last_modified: remote_mtime,
                manifest: remote_manifest_opt,
            },
        })
    }

    async fn upload(
        &self,
        profiles: &ProfileSet,
        history_append: &[HistoryEvent],
        ctx: &SyncCtx,
    ) -> Result<SyncReport, ProviderError> {
        ctx.emit(ProgressEvent::Auth);
        let total = profiles.profiles.len() as u32;
        ctx.emit(ProgressEvent::Pack { total });

        self.ensure_dirs()
            .await
            .map_err(|e| io_err(e, &self.root))?;

        let mut count = 0usize;
        for (i, p) in profiles.profiles.iter().enumerate() {
            if ctx.is_cancelled() {
                return Err(ProviderError::Other(anyhow::anyhow!("cancelled")));
            }
            self.write_profile(p).await?;
            count += 1;
            ctx.emit(ProgressEvent::Transfer {
                done: (i + 1) as u32,
                total,
                file: p.relative_path(),
            });
        }

        if !history_append.is_empty() {
            let existing = self.read_history_file().await.unwrap_or_default();
            let merged = merge_history(existing, history_append);
            self.write_history_file(&merged).await?;
        }

        ctx.emit(ProgressEvent::Verify);
        ctx.emit(ProgressEvent::Done);
        Ok(SyncReport { count })
    }

    async fn read_history(&self) -> Result<Vec<HistoryEvent>, ProviderError> {
        self.read_history_file().await
    }

    async fn read_remote_set(&self) -> Result<Option<ProfileSet>, ProviderError> {
        let set = self.read_all().await?;
        Ok((!set.profiles.is_empty()).then_some(set))
    }

    async fn download(&self, ctx: &SyncCtx) -> Result<ProfileSet, ProviderError> {
        ctx.emit(ProgressEvent::Auth);
        let set = self.read_all().await?;
        let total = set.profiles.len() as u32;
        ctx.emit(ProgressEvent::Pack { total });
        for (i, p) in set.profiles.iter().enumerate() {
            if ctx.is_cancelled() {
                return Err(ProviderError::Other(anyhow::anyhow!("cancelled")));
            }
            ctx.emit(ProgressEvent::Transfer {
                done: (i + 1) as u32,
                total,
                file: p.relative_path(),
            });
        }
        ctx.emit(ProgressEvent::Verify);
        ctx.emit(ProgressEvent::Done);
        Ok(set)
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
    async fn roundtrip_upload_then_download() {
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
        let ctx = SyncCtx::noop();
        provider.upload(&set, &[], &ctx).await.unwrap();

        let pulled = provider.download(&ctx).await.unwrap();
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
        let ctx = SyncCtx::noop();
        provider.upload(&set, &[], &ctx).await.unwrap();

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
