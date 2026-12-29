pub mod linux;
pub mod macos;
pub mod windows;

use crate::models::{
    AppConfig, CleanCategory, GitStatus, Platform, PlatformRuleInfo, RiskTier, ScanItem,
};
use crate::safety::{
    is_cloud_synced_path, is_protected_path, is_symlink_or_junction, measure_path,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub const ELECTRON_CACHE_SUBDIRS: &[&str] =
    &["Cache", "Code Cache", "GPUCache", "DawnCache", "CachedData"];

#[derive(Debug, Clone)]
pub struct PlatformRoots {
    pub platform: Platform,
    pub home_dir: PathBuf,
    pub temp_dirs: Vec<PathBuf>,
    pub local_app_data: Option<PathBuf>,
    pub roaming_app_data: Option<PathBuf>,
    pub program_data: Option<PathBuf>,
    pub windows_dir: Option<PathBuf>,
    pub program_files_x86: Option<PathBuf>,
    pub library_dir: Option<PathBuf>,
    pub xdg_cache_home: Option<PathBuf>,
    pub xdg_config_home: Option<PathBuf>,
    pub flatpak_app_dir: Option<PathBuf>,
    pub local_share_dir: Option<PathBuf>,
    pub installed_apps_hints: Vec<String>,
}

impl PlatformRoots {
    pub fn from_host() -> Self {
        let platform = Platform::current();
        let home_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let mut temp_dirs = Vec::new();
        let env_temp = std::env::temp_dir();
        temp_dirs.push(env_temp.clone());

        match platform {
            Platform::Windows => {
                let local_app_data = dirs::data_local_dir()
                    .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from));
                let roaming_app_data =
                    dirs::data_dir().or_else(|| std::env::var_os("APPDATA").map(PathBuf::from));
                if let Some(ref local) = local_app_data {
                    let lt = local.join("Temp");
                    if !temp_dirs.contains(&lt) {
                        temp_dirs.push(lt);
                    }
                }
                let program_data = std::env::var_os("ProgramData")
                    .map(PathBuf::from)
                    .or_else(|| Some(PathBuf::from(r"C:\ProgramData")));
                let windows_dir = std::env::var_os("SystemRoot")
                    .or_else(|| std::env::var_os("WINDIR"))
                    .map(PathBuf::from)
                    .or_else(|| Some(PathBuf::from(r"C:\Windows")));
                let program_files_x86 = std::env::var_os("ProgramFiles(x86)")
                    .map(PathBuf::from)
                    .or_else(|| Some(PathBuf::from(r"C:\Program Files (x86)")));
                let installed_apps_hints = collect_windows_installed_hints(
                    local_app_data.as_deref(),
                    roaming_app_data.as_deref(),
                );
                Self {
                    platform,
                    home_dir,
                    temp_dirs,
                    local_app_data,
                    roaming_app_data,
                    program_data,
                    windows_dir,
                    program_files_x86,
                    library_dir: None,
                    xdg_cache_home: None,
                    xdg_config_home: None,
                    flatpak_app_dir: None,
                    local_share_dir: None,
                    installed_apps_hints,
                }
            }
            Platform::Macos => {
                let library_dir = Some(home_dir.join("Library"));
                let installed_apps_hints = collect_macos_installed_hints(&home_dir);
                Self {
                    platform,
                    home_dir,
                    temp_dirs,
                    local_app_data: None,
                    roaming_app_data: None,
                    program_data: None,
                    windows_dir: None,
                    program_files_x86: None,
                    library_dir,
                    xdg_cache_home: None,
                    xdg_config_home: None,
                    flatpak_app_dir: None,
                    local_share_dir: None,
                    installed_apps_hints,
                }
            }
            Platform::Linux => {
                let xdg_cache_home = std::env::var_os("XDG_CACHE_HOME")
                    .map(PathBuf::from)
                    .or_else(|| Some(home_dir.join(".cache")));
                let xdg_config_home = std::env::var_os("XDG_CONFIG_HOME")
                    .map(PathBuf::from)
                    .or_else(|| Some(home_dir.join(".config")));
                let flatpak_app_dir = Some(home_dir.join(".var").join("app"));
                let local_share_dir = Some(home_dir.join(".local").join("share"));
                let installed_apps_hints = collect_linux_installed_hints(&home_dir);
                Self {
                    platform,
                    home_dir,
                    temp_dirs,
                    local_app_data: None,
                    roaming_app_data: None,
                    program_data: None,
                    windows_dir: None,
                    program_files_x86: None,
                    library_dir: None,
                    xdg_cache_home,
                    xdg_config_home,
                    flatpak_app_dir,
                    local_share_dir,
                    installed_apps_hints,
                }
            }
        }
    }

    /// Deterministic sandbox root layout for cross-platform tests on any host OS.
    pub fn for_sandbox(platform: Platform, root: &Path) -> Self {
        match platform {
            Platform::Windows => {
                let temp = root.join("AppData").join("Local").join("Temp");
                let local = root.join("AppData").join("Local");
                let roaming = root.join("AppData").join("Roaming");
                Self {
                    platform,
                    home_dir: root.to_path_buf(),
                    temp_dirs: vec![temp],
                    local_app_data: Some(local),
                    roaming_app_data: Some(roaming),
                    program_data: Some(root.join("ProgramData")),
                    windows_dir: Some(root.join("Windows")),
                    program_files_x86: Some(root.join("Program Files (x86)")),
                    library_dir: None,
                    xdg_cache_home: None,
                    xdg_config_home: None,
                    flatpak_app_dir: None,
                    local_share_dir: None,
                    installed_apps_hints: Vec::new(),
                }
            }
            Platform::Macos => Self {
                platform,
                home_dir: root.to_path_buf(),
                temp_dirs: vec![root.join("tmp")],
                local_app_data: None,
                roaming_app_data: None,
                program_data: None,
                windows_dir: None,
                program_files_x86: None,
                library_dir: Some(root.join("Library")),
                xdg_cache_home: None,
                xdg_config_home: None,
                flatpak_app_dir: None,
                local_share_dir: None,
                installed_apps_hints: Vec::new(),
            },
            Platform::Linux => Self {
                platform,
                home_dir: root.to_path_buf(),
                temp_dirs: vec![root.join("tmp")],
                local_app_data: None,
                roaming_app_data: None,
                program_data: None,
                windows_dir: None,
                program_files_x86: None,
                library_dir: None,
                xdg_cache_home: Some(root.join(".cache")),
                xdg_config_home: Some(root.join(".config")),
                flatpak_app_dir: Some(root.join(".var").join("app")),
                local_share_dir: Some(root.join(".local").join("share")),
                installed_apps_hints: Vec::new(),
            },
        }
    }
}

pub fn collect_windows_installed_hints_from_dirs(
    program_dirs: &[PathBuf],
    start_menu_dirs: &[PathBuf],
) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut hints = Vec::new();
    let mut push_hint = |raw: String| {
        let trimmed = raw.trim().to_lowercase();
        if trimmed.len() >= 2 && seen.insert(trimmed.clone()) {
            hints.push(trimmed);
        }
    };

    for dir in program_dirs {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                push_hint(entry.file_name().to_string_lossy().to_string());
            }
        }
    }

    for dir in start_menu_dirs {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                let clean = name
                    .strip_suffix(".lnk")
                    .or_else(|| name.strip_suffix(".LNK"))
                    .unwrap_or(&name)
                    .to_string();
                push_hint(clean);
                if path.is_dir() {
                    if let Ok(sub_entries) = std::fs::read_dir(&path) {
                        for sub in sub_entries.flatten() {
                            let sub_name = sub.file_name().to_string_lossy().to_string();
                            let sub_clean = sub_name
                                .strip_suffix(".lnk")
                                .or_else(|| sub_name.strip_suffix(".LNK"))
                                .unwrap_or(&sub_name)
                                .to_string();
                            push_hint(sub_clean);
                        }
                    }
                }
            }
        }
    }

    hints
}

fn collect_windows_installed_hints(
    local_app_data: Option<&Path>,
    roaming_app_data: Option<&Path>,
) -> Vec<String> {
    let mut program_dirs = vec![
        PathBuf::from("C:\\Program Files"),
        PathBuf::from("C:\\Program Files (x86)"),
    ];
    if let Some(local) = local_app_data {
        program_dirs.push(local.join("Programs"));
    }

    let mut start_menu_dirs = Vec::new();
    if let Some(roaming) = roaming_app_data {
        start_menu_dirs.push(
            roaming
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }
    if let Some(prog_data) = std::env::var_os("ProgramData") {
        start_menu_dirs.push(
            PathBuf::from(prog_data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs"),
        );
    }

    let mut hints = collect_windows_installed_hints_from_dirs(&program_dirs, &start_menu_dirs);

    #[cfg(target_os = "windows")]
    {
        let mut seen: std::collections::HashSet<String> = hints.iter().cloned().collect();
        for reg_key in [
            r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
            r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ] {
            let mut reg_cmd = std::process::Command::new("reg");
            reg_cmd.args(["query", reg_key, "/s", "/v", "DisplayName"]);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                reg_cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
            }
            if let Ok(output) = reg_cmd.output() {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    for line in stdout.lines() {
                        if let Some((_, val)) = line.split_once("REG_SZ") {
                            let clean = val.trim().to_lowercase();
                            if clean.len() >= 2 && seen.insert(clean.clone()) {
                                hints.push(clean);
                            }
                        }
                    }
                }
            }
        }
    }

    hints
}

fn collect_macos_installed_hints(home: &Path) -> Vec<String> {
    let mut hints = Vec::new();
    for dir in [PathBuf::from("/Applications"), home.join("Applications")] {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry
                    .file_name()
                    .to_string_lossy()
                    .trim_end_matches(".app")
                    .to_lowercase();
                hints.push(name);
            }
        }
    }
    hints
}

fn collect_linux_installed_hints(home: &Path) -> Vec<String> {
    let mut hints = Vec::new();
    for dir in [
        PathBuf::from("/usr/share/applications"),
        home.join(".local/share/applications"),
    ] {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry
                    .file_name()
                    .to_string_lossy()
                    .trim_end_matches(".desktop")
                    .to_lowercase();
                hints.push(name);
            }
        }
    }
    hints
}

#[allow(clippy::too_many_arguments)]
pub fn evaluate_candidate(
    path: &Path,
    name: impl Into<String>,
    category: CleanCategory,
    risk_tier: RiskTier,
    platform: Platform,
    rule_id: &str,
    reason: impl Into<String>,
    default_selected: bool,
    config: &AppConfig,
    cancel: &AtomicBool,
) -> Option<ScanItem> {
    if cancel.load(Ordering::Relaxed) || !path.exists() {
        return None;
    }
    if is_symlink_or_junction(path)
        || is_protected_path(path, &config.protected_whitelist)
        || is_cloud_synced_path(path)
    {
        return None;
    }

    let metrics = measure_path(path, cancel)?;
    if metrics.size_bytes == 0 && metrics.file_count == 0 {
        return None;
    }

    let stable_id = format!(
        "{}-{}",
        rule_id,
        uuid::Uuid::new_v5(
            &uuid::Uuid::NAMESPACE_URL,
            path.to_string_lossy().as_bytes()
        )
    );

    Some(ScanItem {
        id: stable_id,
        name: name.into(),
        path: path.to_path_buf(),
        category,
        risk_tier,
        size_bytes: metrics.size_bytes,
        file_count: metrics.file_count,
        modified_days_ago: metrics.modified_days_ago,
        git_status: GitStatus::NotRepo,
        platform,
        default_selected: default_selected && risk_tier == RiskTier::Safe,
        reason: reason.into(),
        rule_id: rule_id.to_string(),
    })
}

pub fn discover_platform_items(
    roots: &PlatformRoots,
    config: &AppConfig,
    cancel: &AtomicBool,
) -> Vec<ScanItem> {
    match roots.platform {
        Platform::Windows => windows::discover(roots, config, cancel),
        Platform::Macos => macos::discover(roots, config, cancel),
        Platform::Linux => linux::discover(roots, config, cancel),
    }
}

pub fn all_platform_rule_info() -> Vec<PlatformRuleInfo> {
    vec![windows::rule_info(), macos::rule_info(), linux::rule_info()]
}
