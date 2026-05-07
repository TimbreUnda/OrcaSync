//! App-level settings (separate from onboarding draft) — currently just
//! the user's optional override for the OrcaSlicer profile directory.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Runtime};
use tauri_plugin_store::StoreExt;

use crate::error::AppError;

const STORE_FILE: &str = "orcasync.json";
const SETTINGS_KEY: &str = "app.settings";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub profile_dir_override: Option<PathBuf>,
}

pub fn load<R: Runtime>(app: &AppHandle<R>) -> Result<AppSettings, AppError> {
    let store = app
        .store(STORE_FILE)
        .map_err(|e| AppError::Message(e.to_string()))?;
    let settings = match store.get(SETTINGS_KEY) {
        Some(v) => serde_json::from_value(v).unwrap_or_default(),
        None => AppSettings::default(),
    };
    Ok(settings)
}

pub fn save<R: Runtime>(app: &AppHandle<R>, settings: &AppSettings) -> Result<(), AppError> {
    let store = app
        .store(STORE_FILE)
        .map_err(|e| AppError::Message(e.to_string()))?;
    let value = serde_json::to_value(settings).map_err(|e| AppError::Message(e.to_string()))?;
    store.set(SETTINGS_KEY, value);
    store.save().map_err(|e| AppError::Message(e.to_string()))?;
    Ok(())
}

/// Returns the override if set and the directory exists, else falls back
/// to the auto-detected OrcaSlicer user dir.
pub fn effective_profile_dir<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, AppError> {
    let s = load(app)?;
    if let Some(p) = s.profile_dir_override {
        if p.is_dir() {
            return Ok(p);
        }
    }
    orcasync_fs::default_orca_user_dir().map_err(|e| AppError::Message(e.to_string()))
}
