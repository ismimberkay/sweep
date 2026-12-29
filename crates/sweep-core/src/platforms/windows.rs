use crate::models::{AppConfig, CleanCategory, Platform, PlatformRuleInfo, RiskTier, ScanItem};
use crate::platforms::{evaluate_candidate, PlatformRoots, ELECTRON_CACHE_SUBDIRS};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const WINDOWS_SYSTEM_ALLOWLIST: &[&str] = &[
    "microsoft",
    "windows",
    "packages",
    "package cache",
    "temp",
    "crashdumps",
    "d3dscache",
    "nvidia",
    "nvidia corporation",
    "amd",
    "intel",
    "google",
    "mozilla",
    "bravesoftware",
    "vivaldi",
    "opera software",
    "zen",
    "floorp",
    "librewolf",
    "arc",
    "code",
    "cursor",
    "windsurf",
    "discord",
    "discordptb",
    "discordcanary",
    "slack",
    "notion",
    "obsidian",
    "steam",
    "programs",
    "elevateddiagnostics",
    "connecteddevicesplatform",
    "peerdistrep",
    "squirreltemp",
    "sweep",
    "reclaim",
];

const CHROMIUM_CACHE_SUBDIRS: &[&str] = &[
    "Cache",
    "Code Cache",
    "GPUCache",
    "DawnCache",
    "ShaderCache",
];

pub fn rule_info() -> PlatformRuleInfo {
    PlatformRuleInfo {
        platform: Platform::Windows,
        rule_count: 14,
        highlights: vec![
            "%TEMP%, Windows\\Temp & INetCache".to_string(),
            "DirectX / NVIDIA (DX, GL, NV_Cache) / AMD / Intel Shaders".to_string(),
            "WER & CrashDumps".to_string(),
            "Chrome, Edge, Brave, Firefox/Zen/Floorp/LibreWolf, Opera, Vivaldi & Arc Caches"
                .to_string(),
            "VS Code, Cursor, Windsurf, Discord, Slack, Teams, Notion, Obsidian & Steam Caches"
                .to_string(),
        ],
    }
}

fn scan_browser_caches(
    local_app_data: &Path,
    config: &AppConfig,
    cancel: &AtomicBool,
    out: &mut Vec<ScanItem>,
) {
    let mut browser_roots: Vec<(&str, PathBuf)> = vec![
        (
            "Google Chrome",
            local_app_data
                .join("Google")
                .join("Chrome")
                .join("User Data"),
        ),
        (
            "Microsoft Edge",
            local_app_data
                .join("Microsoft")
                .join("Edge")
                .join("User Data"),
        ),
        (
            "Brave Browser",
            local_app_data
                .join("BraveSoftware")
                .join("Brave-Browser")
                .join("User Data"),
        ),
        (
            "Edge WebView2",
            local_app_data
                .join("Microsoft")
                .join("EdgeWebView")
                .join("User Data"),
        ),
        ("Vivaldi", local_app_data.join("Vivaldi").join("User Data")),
        ("Arc Browser", local_app_data.join("Arc").join("User Data")),
    ];

    // Arc Windows MSIX package path: LocalAppData\Packages\TheBrowserCompany.Arc_*\LocalCache\Local\Arc\User Data
    let packages_dir = local_app_data.join("Packages");
    if let Ok(pkgs) = fs::read_dir(&packages_dir) {
        for pkg in pkgs.flatten() {
            let name = pkg.file_name().to_string_lossy().to_string();
            if name.starts_with("TheBrowserCompany.Arc_") {
                browser_roots.push((
                    "Arc Browser",
                    pkg.path()
                        .join("LocalCache")
                        .join("Local")
                        .join("Arc")
                        .join("User Data"),
                ));
            }
        }
    }

    for (browser_name, user_data) in browser_roots {
        if cancel.load(Ordering::Relaxed) || !user_data.is_dir() {
            continue;
        }
        let Ok(profiles) = fs::read_dir(&user_data) else {
            continue;
        };
        for profile in profiles.flatten() {
            let profile_path = profile.path();
            if !profile_path.is_dir() {
                continue;
            }
            let profile_name = profile.file_name().to_string_lossy().to_string();
            for subdir in CHROMIUM_CACHE_SUBDIRS {
                let candidate = profile_path.join(subdir);
                if let Some(item) = evaluate_candidate(
                    &candidate,
                    format!("{browser_name} ({profile_name}) · {subdir}"),
                    CleanCategory::BrowserCache,
                    RiskTier::Safe,
                    Platform::Windows,
                    "win.browser.cache",
                    "Browser cache subdir only (cookies, logins, bookmarks, and storage are strictly protected)",
                    true,
                    config,
                    cancel,
                ) {
                    out.push(item);
                }
            }
        }
    }

    // Opera & Opera GX (cache subdirs live directly under Opera Stable / Opera GX Stable)
    for (opera_name, opera_dir) in [
        (
            "Opera",
            local_app_data.join("Opera Software").join("Opera Stable"),
        ),
        (
            "Opera GX",
            local_app_data
                .join("Opera Software")
                .join("Opera GX Stable"),
        ),
    ] {
        if cancel.load(Ordering::Relaxed) || !opera_dir.is_dir() {
            continue;
        }
        for subdir in ["Cache", "Code Cache", "GPUCache", "DawnCache"] {
            let candidate = opera_dir.join(subdir);
            if let Some(item) = evaluate_candidate(
                &candidate,
                format!("{opera_name} · {subdir}"),
                CleanCategory::BrowserCache,
                RiskTier::Safe,
                Platform::Windows,
                "win.browser.cache",
                "Browser cache subdir only (cookies, logins, bookmarks, and storage are strictly protected)",
                true,
                config,
                cancel,
            ) {
                out.push(item);
            }
        }
    }

    // Gecko-based browsers (Firefox, Zen, Floorp, LibreWolf) — Profiles\*\cache2 only
    for (browser_name, profiles_root) in [
        (
            "Mozilla Firefox",
            local_app_data
                .join("Mozilla")
                .join("Firefox")
                .join("Profiles"),
        ),
        ("Zen Browser", local_app_data.join("Zen").join("Profiles")),
        ("Floorp", local_app_data.join("Floorp").join("Profiles")),
        (
            "LibreWolf",
            local_app_data.join("LibreWolf").join("Profiles"),
        ),
    ] {
        if cancel.load(Ordering::Relaxed) || !profiles_root.is_dir() {
            continue;
        }
        let Ok(profiles) = fs::read_dir(&profiles_root) else {
            continue;
        };
        for profile in profiles.flatten() {
            let profile_path = profile.path();
            if !profile_path.is_dir() {
                continue;
            }
            let profile_name = profile.file_name().to_string_lossy().to_string();
            let cache2 = profile_path.join("cache2");
            if let Some(item) = evaluate_candidate(
                &cache2,
                format!("{browser_name} ({profile_name}) · cache2"),
                CleanCategory::BrowserCache,
                RiskTier::Safe,
                Platform::Windows,
                "win.browser.gecko_cache",
                "Gecko browser HTTP cache2 only (cookies, logins, bookmarks, and profiles are protected)",
                true,
                config,
                cancel,
            ) {
                out.push(item);
            }
        }
    }
}

fn scan_electron_and_app_caches(
    roots: &PlatformRoots,
    config: &AppConfig,
    cancel: &AtomicBool,
    out: &mut Vec<ScanItem>,
) {
    let mut app_dirs: Vec<(&str, PathBuf)> = Vec::new();
    if let Some(ref roaming) = roots.roaming_app_data {
        app_dirs.extend([
            ("VS Code", roaming.join("Code")),
            ("Cursor", roaming.join("Cursor")),
            ("Windsurf", roaming.join("Windsurf")),
            ("Discord", roaming.join("discord")),
            ("Discord PTB", roaming.join("discordptb")),
            ("Discord Canary", roaming.join("discordcanary")),
            ("Slack", roaming.join("Slack")),
            ("Microsoft Teams", roaming.join("Microsoft").join("Teams")),
            ("Notion", roaming.join("Notion")),
            ("Obsidian", roaming.join("obsidian")),
        ]);
    }
    if let Some(ref local) = roots.local_app_data {
        let packages_dir = local.join("Packages");
        if let Ok(pkgs) = fs::read_dir(&packages_dir) {
            for pkg in pkgs.flatten() {
                let name = pkg.file_name().to_string_lossy().to_string();
                if name.starts_with("MSTeams_") {
                    app_dirs.push((
                        "Microsoft Teams",
                        pkg.path()
                            .join("LocalCache")
                            .join("Microsoft")
                            .join("MSTeams")
                            .join("EBWebView")
                            .join("Default"),
                    ));
                }
            }
        }
    }

    for (app_name, app_root) in app_dirs {
        if cancel.load(Ordering::Relaxed) || !app_root.is_dir() {
            continue;
        }
        for subdir in ELECTRON_CACHE_SUBDIRS {
            let candidate = app_root.join(subdir);
            if let Some(item) = evaluate_candidate(
                &candidate,
                format!("{app_name} · {subdir}"),
                CleanCategory::SystemTemp,
                RiskTier::Safe,
                Platform::Windows,
                "win.app.electron_cache",
                "Desktop/IDE app cache subdir only (sessions, logins, settings, and extensions are protected)",
                true,
                config,
                cancel,
            ) {
                out.push(item);
            }
        }
    }

    // Steam embedded web browser htmlcache only (never touches game shader caches)
    let mut steam_html_candidates = Vec::new();
    if let Some(ref local) = roots.local_app_data {
        steam_html_candidates.push(local.join("Steam").join("htmlcache"));
    }
    if let Some(ref pf86) = roots.program_files_x86 {
        steam_html_candidates.push(pf86.join("Steam").join("config").join("htmlcache"));
    }
    for candidate in steam_html_candidates {
        if let Some(item) = evaluate_candidate(
            &candidate,
            "Steam · htmlcache",
            CleanCategory::SystemTemp,
            RiskTier::Safe,
            Platform::Windows,
            "win.app.steam_htmlcache",
            "Steam client web view cache only (games, saves, logins, and game shader caches are untouched)",
            true,
            config,
            cancel,
        ) {
            out.push(item);
        }
    }
}

fn scan_orphaned_appdata(
    roots: &PlatformRoots,
    config: &AppConfig,
    cancel: &AtomicBool,
    out: &mut Vec<ScanItem>,
) {
    if !config.include_orphaned_apps || roots.installed_apps_hints.is_empty() {
        return;
    }

    let mut dirs_to_check = Vec::new();
    if let Some(ref local) = roots.local_app_data {
        dirs_to_check.push(("LocalAppData", local.as_path()));
    }
    if let Some(ref roaming) = roots.roaming_app_data {
        dirs_to_check.push(("RoamingAppData", roaming.as_path()));
    }

    for (scope, base) in dirs_to_check {
        let Ok(entries) = fs::read_dir(base) else {
            continue;
        };
        for entry in entries.flatten() {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let folder_name = entry.file_name().to_string_lossy().to_string();
            let lower = folder_name.to_lowercase();

            if WINDOWS_SYSTEM_ALLOWLIST.iter().any(|k| lower == *k) {
                continue;
            }
            if roots
                .installed_apps_hints
                .iter()
                .any(|hint| hint.contains(&lower) || lower.contains(hint))
            {
                continue;
            }

            if let Some(item) = evaluate_candidate(
                &path,
                format!("Orphaned {scope}: {folder_name}"),
                CleanCategory::OrphanedApp,
                RiskTier::ReviewRecommended,
                Platform::Windows,
                "win.orphaned.appdata",
                "Unmatched AppData folder candidate — review before removing",
                false,
                config,
                cancel,
            ) {
                if item.modified_days_ago >= 30 {
                    out.push(item);
                }
            }
        }
    }
}

pub fn discover(roots: &PlatformRoots, config: &AppConfig, cancel: &AtomicBool) -> Vec<ScanItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::<PathBuf>::new();

    for temp_dir in &roots.temp_dirs {
        if seen.insert(temp_dir.clone()) {
            if let Some(item) = evaluate_candidate(
                temp_dir,
                format!(
                    "Windows Temp ({})",
                    temp_dir
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "Temp".to_string())
                ),
                CleanCategory::SystemTemp,
                RiskTier::Safe,
                Platform::Windows,
                "win.temp",
                "OS temporary working directory",
                true,
                config,
                cancel,
            ) {
                out.push(item);
            }
        }
    }

    if let Some(ref local) = roots.local_app_data {
        let wer_archive = local
            .join("Microsoft")
            .join("Windows")
            .join("WER")
            .join("ReportArchive");
        let wer_queue = local
            .join("Microsoft")
            .join("Windows")
            .join("WER")
            .join("ReportQueue");
        let crash_dumps = local.join("CrashDumps");

        for (label, path, rule_id) in [
            (
                "Windows Error Reporting Archive",
                wer_archive,
                "win.wer.archive",
            ),
            ("Windows Error Reporting Queue", wer_queue, "win.wer.queue"),
            ("User Crash Dumps", crash_dumps, "win.crashdumps"),
        ] {
            if let Some(item) = evaluate_candidate(
                &path,
                label,
                CleanCategory::CrashLogs,
                RiskTier::Safe,
                Platform::Windows,
                rule_id,
                "Windows crash reports & diagnostic dumps",
                true,
                config,
                cancel,
            ) {
                out.push(item);
            }
        }

        let shader_targets = [
            (
                "Direct3D Shader Cache",
                local.join("D3DSCache"),
                "win.shader.d3d",
            ),
            (
                "NVIDIA DirectX Cache",
                local.join("NVIDIA").join("DXCache"),
                "win.shader.nvdx",
            ),
            (
                "NVIDIA OpenGL Cache",
                local.join("NVIDIA").join("GLCache"),
                "win.shader.nvgl",
            ),
            (
                "AMD DirectX Shader Cache",
                local.join("AMD").join("DxCache"),
                "win.shader.amd",
            ),
            (
                "Intel Shader Cache",
                local.join("Intel").join("ShaderCache"),
                "win.shader.intel",
            ),
            (
                "NVIDIA NV_Cache (LocalAppData)",
                local.join("NVIDIA Corporation").join("NV_Cache"),
                "win.shader.nv_cache_local",
            ),
        ];

        for (label, path, rule_id) in shader_targets {
            if let Some(item) = evaluate_candidate(
                &path,
                label,
                CleanCategory::ShaderCache,
                RiskTier::Safe,
                Platform::Windows,
                rule_id,
                "Compiled GPU shader cache (safely regenerated by graphics drivers)",
                true,
                config,
                cancel,
            ) {
                out.push(item);
            }
        }

        let inet_cache = local.join("Microsoft").join("Windows").join("INetCache");
        if let Some(item) = evaluate_candidate(
            &inet_cache,
            "Windows INetCache",
            CleanCategory::SystemTemp,
            RiskTier::Safe,
            Platform::Windows,
            "win.inetcache",
            "Windows temporary Internet & WebView cache (unlocked children cleaned safely)",
            true,
            config,
            cancel,
        ) {
            out.push(item);
        }

        scan_browser_caches(local, config, cancel, &mut out);
    }

    if let Some(ref prog_data) = roots.program_data {
        let nv_cache_pd = prog_data.join("NVIDIA Corporation").join("NV_Cache");
        if let Some(item) = evaluate_candidate(
            &nv_cache_pd,
            "NVIDIA NV_Cache (ProgramData)",
            CleanCategory::ShaderCache,
            RiskTier::Safe,
            Platform::Windows,
            "win.shader.nv_cache_programdata",
            "System-wide NVIDIA shader cache (accessible unlocked files cleaned safely)",
            true,
            config,
            cancel,
        ) {
            out.push(item);
        }
    }

    if let Some(ref win_dir) = roots.windows_dir {
        let win_temp = win_dir.join("Temp");
        if seen.insert(win_temp.clone()) {
            if let Some(item) = evaluate_candidate(
                &win_temp,
                "Windows System Temp (C:\\Windows\\Temp)",
                CleanCategory::SystemTemp,
                RiskTier::Safe,
                Platform::Windows,
                "win.windows_temp",
                "Windows system temp directory (accessible unlocked child files cleaned safely)",
                true,
                config,
                cancel,
            ) {
                out.push(item);
            }
        }
    }

    scan_electron_and_app_caches(roots, config, cancel, &mut out);
    scan_orphaned_appdata(roots, config, cancel, &mut out);
    out
}
