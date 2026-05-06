use crate::error::AppError;

#[tauri::command]
pub fn greet(name: &str) -> String {
    format!("Hello, {name}! Welcome to OrcaSync.")
}

#[tauri::command]
pub fn default_profile_dir() -> Result<String, AppError> {
    let p = orcasync_fs::default_orca_user_dir()
        .map_err(|e| AppError::Message(e.to_string()))?;
    Ok(p.to_string_lossy().into_owned())
}
