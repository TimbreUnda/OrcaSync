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
    merge_history, HistoryAnchor, HistoryEvent, ProgressEvent, ProviderError, SideStatus, SyncCtx,
    SyncProvider, SyncReport, SyncStatus, HISTORY_PATH, HISTORY_SNAPSHOT_LIMIT,
};
use serde::{Deserialize, Serialize};
use tokio::fs;
use uuid::Uuid;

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

    async fn read_kind_under(
        &self,
        base: &Path,
        kind: ProfileKind,
    ) -> Result<Vec<Profile>, ProviderError> {
        let dir = base.join(kind.dir());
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
        self.read_all_under(&self.root).await
    }

    async fn read_all_under(&self, base: &Path) -> Result<ProfileSet, ProviderError> {
        let mut set = ProfileSet::default();
        for k in ProfileKind::ALL {
            set.profiles.extend(self.read_kind_under(base, k).await?);
        }
        Ok(set)
    }

    fn snapshot_root(&self) -> PathBuf {
        self.root.join(".orcasync").join("history")
    }

    fn snapshot_relpath(event_id: Uuid) -> String {
        format!(".orcasync/history/{event_id}")
    }

    /// Copy current kind dirs into `.orcasync/history/<event_id>/`. Skips
    /// missing kind dirs cleanly. Returns the relative path string for the
    /// HistoryAnchor.
    async fn snapshot_current_remote(
        &self,
        event_id: Uuid,
    ) -> Result<Option<String>, ProviderError> {
        let mut copied_any = false;
        let dest_root = self.snapshot_root().join(event_id.to_string());
        for k in ProfileKind::ALL {
            let src = self.kind_dir(k);
            if !fs::metadata(&src).await.is_ok() {
                continue;
            }
            let dest = dest_root.join(k.dir());
            fs::create_dir_all(&dest)
                .await
                .map_err(|e| io_err(e, &dest))?;
            let mut rd = fs::read_dir(&src).await.map_err(|e| io_err(e, &src))?;
            while let Some(entry) = rd.next_entry().await.map_err(|e| io_err(e, &src))? {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let name = match path.file_name() {
                    Some(n) => n.to_owned(),
                    None => continue,
                };
                let dest_file = dest.join(&name);
                fs::copy(&path, &dest_file)
                    .await
                    .map_err(|e| io_err(e, &dest_file))?;
                copied_any = true;
            }
        }
        if copied_any {
            Ok(Some(Self::snapshot_relpath(event_id)))
        } else {
            // Nothing on the remote yet — clean up the empty dest tree.
            let _ = fs::remove_dir_all(&dest_root).await;
            Ok(None)
        }
    }

    /// Delete snapshot directories whose UUID isn't in `keep`, except those
    /// modified within the last 24h. The grace window protects orphan
    /// snapshots from a previous *failed* upload — those have no history
    /// entry referencing them, so without the grace they'd be nuked by the
    /// very next successful upload, destroying the only clean copy of the
    /// pre-failure state.
    async fn prune_snapshots(&self, keep: &[Uuid]) -> Result<(), ProviderError> {
        const GRACE_SECS: u64 = 24 * 60 * 60;
        let root = self.snapshot_root();
        let mut rd = match fs::read_dir(&root).await {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(io_err(e, &root)),
        };
        let keep_strings: Vec<String> = keep.iter().map(|u| u.to_string()).collect();
        while let Some(entry) = rd.next_entry().await.map_err(|e| io_err(e, &root))? {
            let name = entry.file_name();
            let name_str = name.to_string_lossy().to_string();
            // Don't accidentally nuke unknown files (e.g. history.json sits
            // one level up, but be defensive).
            if Uuid::parse_str(&name_str).is_err() {
                continue;
            }
            if keep_strings.iter().any(|k| k == &name_str) {
                continue;
            }
            // Grace window: skip dirs touched recently. Treats orphans
            // gently so a crash-mid-upload doesn't lose the snapshot before
            // the user has a chance to recover from it.
            if let Ok(meta) = entry.metadata().await {
                if let Ok(modified) = meta.modified() {
                    if let Ok(elapsed) = modified.elapsed() {
                        if elapsed.as_secs() < GRACE_SECS {
                            continue;
                        }
                    }
                }
            }
            let _ = fs::remove_dir_all(entry.path()).await;
        }
        Ok(())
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

        // Snapshot current remote state into .orcasync/history/<event_id>/
        // before we overwrite. Stamp the resulting path back onto the
        // history events so they can be rolled back to later. Only succeeded
        // events with at least one profile actually get a snapshot.
        let mut annotated: Vec<HistoryEvent> = Vec::with_capacity(history_append.len());
        let mut snapshot_taken = false;
        for ev in history_append {
            let mut ev = ev.clone();
            if ev.success && !snapshot_taken {
                if let Ok(Some(rel)) = self.snapshot_current_remote(ev.id).await {
                    ev.anchor = Some(HistoryAnchor::Folder { path: rel });
                    snapshot_taken = true;
                }
            }
            annotated.push(ev);
        }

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

        if !annotated.is_empty() {
            let existing = self.read_history_file().await.unwrap_or_default();
            let merged = merge_history(existing, &annotated);
            self.write_history_file(&merged).await?;

            // Keep snapshots only for the most recent HISTORY_SNAPSHOT_LIMIT
            // events that have a Folder anchor. Older entries stay in the
            // log as read-only history.
            let keep: Vec<Uuid> = merged
                .iter()
                .filter(|e| matches!(e.anchor, Some(HistoryAnchor::Folder { .. })))
                .take(HISTORY_SNAPSHOT_LIMIT)
                .map(|e| e.id)
                .collect();
            let _ = self.prune_snapshots(&keep).await;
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

    async fn append_history(&self, events: &[HistoryEvent]) -> Result<(), ProviderError> {
        if events.is_empty() {
            return Ok(());
        }
        let existing = self.read_history_file().await.unwrap_or_default();
        let merged = merge_history(existing, events);
        self.write_history_file(&merged).await
    }

    async fn read_remote_set_at(
        &self,
        anchor: &HistoryAnchor,
        ctx: &SyncCtx,
    ) -> Result<ProfileSet, ProviderError> {
        let path = match anchor {
            HistoryAnchor::Folder { path } => path,
            HistoryAnchor::Git { .. } => {
                return Err(ProviderError::InvalidConfig(
                    "this history entry has a git anchor; localfs cannot restore it".into(),
                ));
            }
        };
        ctx.emit(ProgressEvent::Auth);
        let base = self.root.join(path);
        if !fs::metadata(&base).await.is_ok() {
            return Err(ProviderError::Other(anyhow::anyhow!(
                "snapshot no longer exists: {}",
                base.display()
            )));
        }
        let set = self.read_all_under(&base).await?;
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
    async fn rollback_restores_previous_remote_state() {
        use orcasync_providers::{HistoryAnchor, HistoryDirection, HistoryEvent, ProviderKind};

        let root = tmp_dir();
        let provider = LocalFsProvider::new(&root);
        let ctx = SyncCtx::noop();

        // First upload — empty remote, no snapshot expected.
        let mut set_v1 = ProfileSet::default();
        set_v1.profiles.push(
            Profile::from_body("p1".into(), ProfileKind::Printer, json!({"name": "v1"}))
                .unwrap(),
        );
        let event_v1 = HistoryEvent {
            id: Uuid::new_v4(),
            dir: HistoryDirection::Init,
            at: chrono::Utc::now(),
            host: "h".into(),
            files: 1,
            provider: ProviderKind::LocalFs,
            success: true,
            message: None,
            anchor: None,
        };
        provider.upload(&set_v1, &[event_v1], &ctx).await.unwrap();

        // Second upload — overwrites remote with v2. The history event for
        // this upload should now carry a Folder anchor pointing to v1's
        // snapshot.
        let mut set_v2 = ProfileSet::default();
        set_v2.profiles.push(
            Profile::from_body("p1".into(), ProfileKind::Printer, json!({"name": "v2"}))
                .unwrap(),
        );
        let event_v2 = HistoryEvent {
            id: Uuid::new_v4(),
            dir: HistoryDirection::Upload,
            at: chrono::Utc::now(),
            host: "h".into(),
            files: 1,
            provider: ProviderKind::LocalFs,
            success: true,
            message: None,
            anchor: None,
        };
        provider.upload(&set_v2, &[event_v2], &ctx).await.unwrap();

        // Read history back; the v2 event should have a Folder anchor.
        let hist = provider.read_history().await.unwrap();
        let v2_in_hist = hist.iter().find(|e| e.dir == HistoryDirection::Upload).unwrap();
        let anchor = v2_in_hist.anchor.clone().expect("v2 should have anchor");
        match &anchor {
            HistoryAnchor::Folder { path } => assert!(path.starts_with(".orcasync/history/")),
            _ => panic!("expected folder anchor"),
        }

        // Roll back to v1 via the anchor.
        let restored = provider.read_remote_set_at(&anchor, &ctx).await.unwrap();
        assert_eq!(restored.profiles.len(), 1);
        assert_eq!(restored.profiles[0].body["name"], "v1");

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
