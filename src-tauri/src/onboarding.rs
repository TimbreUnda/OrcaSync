//! Onboarding wizard state — persisted via `tauri-plugin-store` so a
//! relaunch lands the user back on the screen they were on.

use orcasync_providers::OnboardingDraft;
use tauri::{AppHandle, Runtime};
use tauri_plugin_store::StoreExt;

use crate::error::AppError;

const STORE_FILE: &str = "orcasync.json";
const DRAFT_KEY: &str = "onboarding.draft";
const GITHUB_TOKEN_KEY: &str = "auth.github.token";

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GitHubToken {
    pub access_token: String,
    pub token_type: String,
    pub scope: String,
    pub obtained_at: chrono::DateTime<chrono::Utc>,
}

pub fn save_github_token<R: Runtime>(
    app: &AppHandle<R>,
    token: &GitHubToken,
) -> Result<(), AppError> {
    let store = app
        .store(STORE_FILE)
        .map_err(|e| AppError::Message(e.to_string()))?;
    let value = serde_json::to_value(token).map_err(|e| AppError::Message(e.to_string()))?;
    store.set(GITHUB_TOKEN_KEY, value);
    store.save().map_err(|e| AppError::Message(e.to_string()))?;
    Ok(())
}

pub fn load_github_token<R: Runtime>(app: &AppHandle<R>) -> Result<Option<GitHubToken>, AppError> {
    let store = app
        .store(STORE_FILE)
        .map_err(|e| AppError::Message(e.to_string()))?;
    Ok(store
        .get(GITHUB_TOKEN_KEY)
        .and_then(|v| serde_json::from_value(v).ok()))
}

pub fn load<R: Runtime>(app: &AppHandle<R>) -> Result<OnboardingDraft, AppError> {
    let store = app
        .store(STORE_FILE)
        .map_err(|e| AppError::Message(e.to_string()))?;
    let draft = match store.get(DRAFT_KEY) {
        Some(v) => serde_json::from_value(v).unwrap_or_default(),
        None => OnboardingDraft::default(),
    };
    Ok(draft)
}

pub fn save<R: Runtime>(app: &AppHandle<R>, draft: &OnboardingDraft) -> Result<(), AppError> {
    let store = app
        .store(STORE_FILE)
        .map_err(|e| AppError::Message(e.to_string()))?;
    let value = serde_json::to_value(draft).map_err(|e| AppError::Message(e.to_string()))?;
    store.set(DRAFT_KEY, value);
    store.save().map_err(|e| AppError::Message(e.to_string()))?;
    Ok(())
}

pub fn clear<R: Runtime>(app: &AppHandle<R>) -> Result<(), AppError> {
    let store = app
        .store(STORE_FILE)
        .map_err(|e| AppError::Message(e.to_string()))?;
    store.delete(DRAFT_KEY);
    store.save().map_err(|e| AppError::Message(e.to_string()))?;
    Ok(())
}
