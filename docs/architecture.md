# OrcaSync Architecture (early draft)

## Goals

- Sync OrcaSlicer printer / filament / process profiles between a local user dir and one or more remote backends.
- Cross-platform desktop app (Windows, macOS, Linux).
- Backend-agnostic: GitHub, Google Drive, local/SMB initially; WebDAV/S3 later.
- Conflict-aware: never silently overwrite local edits.

## Layers

```
+---------------------------------------------------+
|  Vue 3 UI (frontend/)                              |
|    invoke()  --->  tauri::command (src-tauri/)     |
+---------------------------------------------------+
|  Tauri shell (src-tauri/)                          |
|    - holds AppState (provider registry, config)    |
|    - exposes commands to the UI                    |
+---------------------------------------------------+
|  orcasync-core    pure types + hashing             |
|  orcasync-fs      OrcaSlicer dir discovery + watch |
|  orcasync-providers  SyncProvider trait + config   |
|  provider-github / provider-gdrive / provider-localfs
+---------------------------------------------------+
```

## SyncProvider

```rust
trait SyncProvider {
    async fn list(&self)  -> Result<Manifest, ProviderError>;
    async fn pull(&self)  -> Result<ProfileSet, ProviderError>;
    async fn push(&self, profiles: &ProfileSet) -> Result<SyncReport, ProviderError>;
}
```

A `Manifest` is the cheap listing (id + content_hash); `ProfileSet` is the full payload. Diff is performed by comparing local manifest with remote manifest before transferring bodies.

## Conflict model (planned)

- Each profile has a stable `id` and a `content_hash` (SHA-256 of canonicalized JSON body).
- A sync round computes three sets: local-only, remote-only, both-changed.
- Both-changed -> conflict, surfaced to UI for manual resolution. No auto-merge in v1.

## Profile location

Resolved by `orcasync_fs::default_orca_user_dir()` using the `directories` crate.
