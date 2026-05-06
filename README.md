# OrcaSync

Cross-platform desktop tool for syncing OrcaSlicer printer, filament, and process profiles between a local machine and one or more cloud or network backends — GitHub, Google Drive, and local/SMB shares — with more to come.

Built with **Rust** + **Tauri 2** + **Vue 3 / TypeScript**. Targets Windows, macOS, and Linux.

## Status

Early scaffold. Provider crates are stubs.

## Prerequisites

- Rust stable (via `rustup`)
- Node.js LTS (>= 20)
- Platform-specific Tauri prerequisites: <https://tauri.app/start/prerequisites/>
  - Windows: MSVC Build Tools + WebView2 Runtime
  - macOS: Xcode Command Line Tools
  - Linux: `webkit2gtk-4.1`, `libayatana-appindicator3-dev`, `librsvg2-dev`

Install the Tauri CLI:

```sh
cargo install tauri-cli --version "^2.0"
```

## Development

```sh
# install frontend deps once
npm --prefix frontend install

# run the app (Vite + Tauri together)
cargo tauri dev
```

## Build

```sh
cargo tauri build
```

## Layout

```
crates/
  orcasync-core/        # domain types & sync logic (no I/O)
  orcasync-providers/   # SyncProvider trait + registry
  orcasync-fs/          # OrcaSlicer profile dir discovery & watching
  provider-github/      # git-based remote
  provider-gdrive/      # Google Drive remote
  provider-localfs/     # local / SMB remote
src-tauri/              # Tauri 2 application shell
frontend/               # Vue 3 + Vite + TS UI
```

## License

Dual-licensed under MIT or Apache-2.0 at your option.
