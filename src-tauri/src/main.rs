#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod ai_models;
mod ai_credentials;
mod sync_host;
use your_brain_core::{domain, editor_service, layout_service, repository, workspace_service};
mod workspace_settings;
mod checklist;
mod export_commands;
mod export_service;
mod preferences;
mod relationship_service;
mod tauri_commands;
#[cfg(test)]
mod tests;
mod thought_service;

fn main() {
    use tauri::Manager;
    use tauri_plugin_window_state::StateFlags;
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                if window.is_minimized().unwrap_or_default() {
                    let _ = window.unminimize();
                }
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .setup(preferences::setup)
        .manage(ai::Rewrites::default())
        .manage(export_commands::Exports::default())
        .manage(tauri_commands::Database::default())
        .manage(sync_host::Worker::default())
        .invoke_handler(tauri::generate_handler![
            ai::ai_settings,
            ai::list_ai_models,
            ai::save_ai_settings,
            ai::prepare_ai_rewrite,
            ai::generate_ai_rewrite,
            ai::release_ai_rewrite,
            sync_host::cloud,
            #[cfg(windows)]
            sync_host::network_proxy,
            preferences::read_preferences,
            preferences::edit_preference,
            preferences::hotkey_available,
            tauri_commands::load_workspace,
            tauri_commands::create_workspace,
            tauri_commands::switch_workspace,
            tauri_commands::create_thought,
            tauri_commands::prepare_conversion,
            tauri_commands::convert_thought_document,
            tauri_commands::open_thought,
            tauri_commands::leave_thought,
            tauri_commands::list_thoughts,
            tauri_commands::update_thought,
            tauri_commands::set_thought_status,
            tauri_commands::delete_thought,
            tauri_commands::load_relationships,
            tauri_commands::change_relationship,
            tauri_commands::save_document,
            tauri_commands::list_documents,
            tauri_commands::change_panel,
            tauri_commands::save_splits,
            workspace_settings::workspace_limit,
            checklist::daily_checklist,
            export_commands::export_document,
            export_commands::prepare_export,
            export_commands::choose_export_folder,
            export_commands::export_thought,
            export_commands::show_export,
            export_commands::release_export,
        ])
        .run(tauri::generate_context!())
        .expect("could not start Your Brain");
}
