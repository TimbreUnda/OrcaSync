mod commands;
mod error;
mod history;
mod onboarding;
mod settings;
mod sync;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_opener::init())
        .manage(sync::Sync::default())
        .invoke_handler(tauri::generate_handler![
            commands::greet,
            commands::default_profile_dir,
            commands::scan_local_manifest,
            commands::local_sync_diff,
            commands::list_provider_kinds,
            commands::get_onboarding_draft,
            commands::set_onboarding_kind,
            commands::set_onboarding_config,
            commands::set_onboarding_auto_sync,
            commands::complete_onboarding,
            commands::set_onboarding_encrypt,
            commands::clear_onboarding_draft,
            commands::validate_provider_config,
            commands::github_begin_device_flow,
            commands::github_poll_device_flow,
            commands::github_token_present,
            commands::github_fetch_user,
            commands::github_list_repos,
            commands::get_sync_status,
            commands::get_profile_diff,
            commands::start_upload,
            commands::start_download,
            commands::is_orca_running,
            commands::cancel_sync,
            commands::rollback_to_history,
            commands::host_label,
            commands::list_history,
            commands::get_app_settings,
            commands::set_profile_dir,
        ])
        .run(tauri::generate_context!())
        .expect("error while running OrcaSync");
}
