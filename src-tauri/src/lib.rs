pub mod commands;
pub mod updater;

use commands::{
    cancel_scan, check_for_updates, execute_clean_batch, get_history, get_settings,
    get_system_overview, open_release_url, preview_dry_run, reveal_in_file_manager,
    search_item_on_web, start_scan, update_settings, SweepAppState,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri::Manager;
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_icon(tauri::include_image!("icons/128x128.png"));
            }
            Ok(())
        })
        .manage(SweepAppState::default())
        .invoke_handler(tauri::generate_handler![
            get_system_overview,
            start_scan,
            cancel_scan,
            preview_dry_run,
            execute_clean_batch,
            get_history,
            get_settings,
            update_settings,
            reveal_in_file_manager,
            search_item_on_web,
            check_for_updates,
            open_release_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sweep application");
}
