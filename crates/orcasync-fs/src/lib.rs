//! OrcaSlicer profile filesystem helpers: locate the per-OS user profile
//! directory and (later) watch it for changes.

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum FsError {
    #[error("could not resolve user config directory")]
    NoConfigDir,
}

/// Default OrcaSlicer "user" profile directory for the current OS.
///
/// - Windows: `%APPDATA%\OrcaSlicer\user`
/// - macOS:   `~/Library/Application Support/OrcaSlicer/user`
/// - Linux:   `~/.config/OrcaSlicer/user`
pub fn default_orca_user_dir() -> Result<PathBuf, FsError> {
    let dirs = directories::BaseDirs::new().ok_or(FsError::NoConfigDir)?;
    let base = if cfg!(target_os = "windows") {
        dirs.config_dir().to_path_buf() // %APPDATA%
    } else if cfg!(target_os = "macos") {
        dirs.config_dir().to_path_buf() // ~/Library/Application Support
    } else {
        dirs.config_dir().to_path_buf() // ~/.config
    };
    Ok(base.join("OrcaSlicer").join("user"))
}
