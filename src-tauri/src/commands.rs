use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use sweep_core::cleaner::{build_dry_run, execute_clean, load_history};
use sweep_core::models::{
    AppConfig, CleanMode, CleanReceipt, DryRunReport, ScanItem, ScanProfile, ScanSummary,
    SystemOverview,
};
use sweep_core::{
    collect_system_overview, default_journal_path, default_settings_path, load_settings,
    run_scan_for_drives, save_settings,
};
use tauri::{AppHandle, Emitter, State};

pub struct SweepAppState {
    pub cancel_scan: Arc<AtomicBool>,
}

impl Default for SweepAppState {
    fn default() -> Self {
        Self {
            cancel_scan: Arc::new(AtomicBool::new(false)),
        }
    }
}

#[tauri::command]
pub fn get_system_overview() -> Result<SystemOverview, String> {
    Ok(collect_system_overview(&default_journal_path()))
}

#[tauri::command]
pub async fn start_scan(
    app: AppHandle,
    state: State<'_, SweepAppState>,
    profile: ScanProfile,
    config: Option<AppConfig>,
    target_drives: Option<Vec<String>>,
) -> Result<ScanSummary, String> {
    state.cancel_scan.store(false, Ordering::SeqCst);
    let cancel = Arc::clone(&state.cancel_scan);
    let effective_config = config.unwrap_or_else(|| load_settings(&default_settings_path()));
    let drives = target_drives.unwrap_or_default();

    tauri::async_runtime::spawn_blocking(move || {
        run_scan_for_drives(profile, &effective_config, &drives, &cancel, |evt| {
            let _ = app.emit("sweep://scan-progress", &evt);
        })
    })
    .await
    .map_err(|e| format!("Scan task panicked: {e}"))
}

#[tauri::command]
pub fn cancel_scan(state: State<'_, SweepAppState>) -> Result<(), String> {
    state.cancel_scan.store(true, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
pub fn preview_dry_run(
    items: Vec<ScanItem>,
    selected_ids: Vec<String>,
    mode: CleanMode,
    config: Option<AppConfig>,
) -> Result<DryRunReport, String> {
    let effective_config = config.unwrap_or_else(|| load_settings(&default_settings_path()));
    Ok(build_dry_run(
        &items,
        &selected_ids,
        mode,
        &effective_config,
    ))
}

#[tauri::command]
pub async fn execute_clean_batch(
    items: Vec<ScanItem>,
    selected_ids: Vec<String>,
    mode: CleanMode,
    confirm_token: Option<String>,
    config: Option<AppConfig>,
) -> Result<CleanReceipt, String> {
    let effective_config = config.unwrap_or_else(|| load_settings(&default_settings_path()));
    tauri::async_runtime::spawn_blocking(move || {
        execute_clean(
            &items,
            &selected_ids,
            mode,
            confirm_token.as_deref(),
            &effective_config,
            &default_journal_path(),
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Cleanup task panicked: {e}"))?
}

#[tauri::command]
pub fn get_history() -> Result<Vec<CleanReceipt>, String> {
    Ok(load_history(&default_journal_path()))
}

#[tauri::command]
pub fn get_settings() -> Result<AppConfig, String> {
    Ok(load_settings(&default_settings_path()))
}

#[tauri::command]
pub fn update_settings(config: AppConfig) -> Result<AppConfig, String> {
    save_settings(&default_settings_path(), &config).map_err(|e| e.to_string())?;
    Ok(config)
}

#[tauri::command]
pub fn reveal_in_file_manager(path: String) -> Result<(), String> {
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Err("Target path no longer exists".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let arg = format!("/select,{}", target.display());
        Command::new("explorer")
            .arg(arg)
            .creation_flags(0x08000000)
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("-R")
            .arg(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let open_target = if target.is_file() {
            target.parent().unwrap_or(&target).to_path_buf()
        } else {
            target
        };
        Command::new("xdg-open")
            .arg(open_target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

fn percent_encode_query(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                encoded.push(*b as char);
            }
            b' ' => encoded.push('+'),
            other => encoded.push_str(&format!("%{:02X}", other)),
        }
    }
    encoded
}

use crate::updater::{
    check_for_updates as run_update_check, sanitize_release_url_for_repo, UpdateCheckResult,
    DEFAULT_GITHUB_REPO,
};

fn open_url_in_browser(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .creation_flags(0x08000000)
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[tauri::command]
pub fn search_item_on_web(item_name: String, locale: String) -> Result<String, String> {
    let cleaned: String = item_name
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect::<String>()
        .trim()
        .to_string();
    if cleaned.is_empty() {
        return Err("Search term cannot be empty".to_string());
    }

    let query = if locale.trim().to_ascii_lowercase().starts_with("tr") {
        format!("{} nedir?", cleaned)
    } else {
        format!("What is {}?", cleaned)
    };

    let url = format!(
        "https://www.google.com/search?q={}",
        percent_encode_query(&query)
    );

    open_url_in_browser(&url)?;

    Ok(url)
}

#[tauri::command]
pub async fn check_for_updates() -> Result<UpdateCheckResult, String> {
    Ok(run_update_check(env!("CARGO_PKG_VERSION"), None).await)
}

#[tauri::command]
pub fn open_release_url(url: String) -> Result<(), String> {
    let safe_url = sanitize_release_url_for_repo(Some(url), DEFAULT_GITHUB_REPO)
        .ok_or_else(|| "Invalid or untrusted GitHub release URL".to_string())?;
    open_url_in_browser(&safe_url)
}
