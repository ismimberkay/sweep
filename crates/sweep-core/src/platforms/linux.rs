use crate::models::{AppConfig, CleanCategory, Platform, PlatformRuleInfo, RiskTier, ScanItem};
use crate::platforms::{evaluate_candidate, PlatformRoots, ELECTRON_CACHE_SUBDIRS};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};

pub fn rule_info() -> PlatformRuleInfo {
    PlatformRuleInfo {
        platform: Platform::Linux,
        rule_count: 9,
        highlights: vec![
            "$XDG_CACHE_HOME / ~/.cache Thumbnails & General App Caches".to_string(),
            "Mesa, RADV & NVIDIA Shader Caches".to_string(),
            "Chrome, Chromium, Brave, Vivaldi, Edge & Firefox/Zen/Floorp/LibreWolf Caches"
                .to_string(),
            "Electron App ~/.config/*/Cache, Steam htmlcache & Flatpak Caches".to_string(),
            "User Coredumps & pip/yay/paru Package Caches".to_string(),
        ],
    }
}

pub fn discover(roots: &PlatformRoots, config: &AppConfig, cancel: &AtomicBool) -> Vec<ScanItem> {
    let mut out = Vec::new();

    if let Some(ref cache_home) = roots.xdg_cache_home {
        for (label, rel, category, rule_id, reason) in [
            (
                "XDG Thumbnails Cache",
                "thumbnails",
                CleanCategory::SystemTemp,
                "linux.xdg.thumbnails",
                "Desktop file manager thumbnail cache",
            ),
            (
                "Mesa Shader Cache",
                "mesa_shader_cache",
                CleanCategory::ShaderCache,
                "linux.shader.mesa",
                "Mesa OpenGL/Vulkan compiled shader cache",
            ),
            (
                "RADV Builtin Shaders",
                "radv_builtin_shaders",
                CleanCategory::ShaderCache,
                "linux.shader.radv",
                "AMD RADV Vulkan shader cache",
            ),
            (
                "NVIDIA GLCache",
                "nvidia/GLCache",
                CleanCategory::ShaderCache,
                "linux.shader.nvidia",
                "NVIDIA OpenGL/Vulkan shader cache",
            ),
            (
                "pip Download Cache",
                "pip",
                CleanCategory::PackageStore,
                "linux.pkg.pip",
                "Python pip wheel & HTTP cache",
            ),
            (
                "yay AUR Build Cache",
                "yay",
                CleanCategory::PackageStore,
                "linux.pkg.yay",
                "Arch AUR helper (yay) build & package cache",
            ),
            (
                "paru AUR Build Cache",
                "paru",
                CleanCategory::PackageStore,
                "linux.pkg.paru",
                "Arch AUR helper (paru) build & package cache",
            ),
        ] {
            if cancel.load(Ordering::Relaxed) {
                return out;
            }
            let target = cache_home.join(rel);
            if let Some(item) = evaluate_candidate(
                &target,
                label,
                category,
                RiskTier::Safe,
                Platform::Linux,
                rule_id,
                reason,
                true,
                config,
                cancel,
            ) {
                out.push(item);
            }
        }

        // Browser cache subdirectories under ~/.cache
        for (browser_label, rel_dir) in [
            ("Google Chrome Cache", "google-chrome"),
            ("Chromium Cache", "chromium"),
            ("Brave Browser Cache", "BraveSoftware/Brave-Browser"),
            ("Vivaldi Cache", "vivaldi"),
            ("Microsoft Edge Cache", "microsoft-edge"),
            ("Opera Cache", "opera"),
            ("Opera GX Cache", "opera-gx"),
            ("Mozilla Firefox Cache", "mozilla/firefox"),
            ("Zen Browser Cache", "zen"),
            ("Floorp Cache", "floorp"),
            ("LibreWolf Cache", "librewolf"),
        ] {
            let browser_root = cache_home.join(rel_dir);
            if let Ok(entries) = fs::read_dir(&browser_root) {
                for entry in entries.flatten() {
                    if cancel.load(Ordering::Relaxed) {
                        return out;
                    }
                    let profile_path = entry.path();
                    if !profile_path.is_dir() {
                        continue;
                    }
                    let profile = entry.file_name().to_string_lossy().to_string();
                    for sub in ["Cache", "Code Cache", "GPUCache", "DawnCache", "cache2"] {
                        let candidate = profile_path.join(sub);
                        if let Some(item) = evaluate_candidate(
                            &candidate,
                            format!("{browser_label} ({profile}) · {sub}"),
                            CleanCategory::BrowserCache,
                            RiskTier::Safe,
                            Platform::Linux,
                            "linux.browser.cache",
                            "Browser cache directory only (cookies, logins, and history are protected)",
                            true,
                            config,
                            cancel,
                        ) {
                            out.push(item);
                        }
                    }
                }
            }
        }
    }

    // Browser & Electron cache subdirectories under ~/.config (Cache, Code Cache, GPUCache, DawnCache, CachedData only)
    if let Some(ref config_home) = roots.xdg_config_home {
        for (browser_label, rel_dir) in [
            ("Brave Browser", "BraveSoftware/Brave-Browser"),
            ("Vivaldi", "vivaldi"),
            ("Microsoft Edge", "microsoft-edge"),
        ] {
            let browser_root = config_home.join(rel_dir);
            if let Ok(entries) = fs::read_dir(&browser_root) {
                for entry in entries.flatten() {
                    if cancel.load(Ordering::Relaxed) {
                        return out;
                    }
                    let profile_path = entry.path();
                    if !profile_path.is_dir() {
                        continue;
                    }
                    let profile = entry.file_name().to_string_lossy().to_string();
                    for sub in ["Cache", "Code Cache", "GPUCache", "DawnCache"] {
                        let candidate = profile_path.join(sub);
                        if let Some(item) = evaluate_candidate(
                            &candidate,
                            format!("{browser_label} ({profile}) · {sub}"),
                            CleanCategory::BrowserCache,
                            RiskTier::Safe,
                            Platform::Linux,
                            "linux.browser.cache",
                            "Browser cache directory only (cookies, logins, and history are protected)",
                            true,
                            config,
                            cancel,
                        ) {
                            out.push(item);
                        }
                    }
                }
            }
        }

        // Electron / IDE apps under ~/.config/* (Cache, Code Cache, GPUCache, DawnCache, CachedData ONLY)
        if let Ok(app_entries) = fs::read_dir(config_home) {
            for app_entry in app_entries.flatten() {
                if cancel.load(Ordering::Relaxed) {
                    return out;
                }
                let app_path = app_entry.path();
                if !app_path.is_dir() {
                    continue;
                }
                let app_name = app_entry.file_name().to_string_lossy().to_string();
                let lower = app_name.to_lowercase();
                if matches!(
                    lower.as_str(),
                    "bravesoftware" | "vivaldi" | "microsoft-edge" | "google-chrome" | "chromium"
                ) {
                    continue;
                }
                for sub in ELECTRON_CACHE_SUBDIRS {
                    let candidate = app_path.join(sub);
                    if let Some(item) = evaluate_candidate(
                        &candidate,
                        format!("{app_name} · {sub}"),
                        CleanCategory::SystemTemp,
                        RiskTier::Safe,
                        Platform::Linux,
                        "linux.app.electron_cache",
                        "Desktop/IDE app cache subdir only (sessions, logins, settings, and extensions are protected)",
                        true,
                        config,
                        cancel,
                    ) {
                        out.push(item);
                    }
                }
            }
        }

        // Microsoft Teams nested under ~/.config/Microsoft/Teams
        let teams_root = config_home.join("Microsoft").join("Teams");
        if teams_root.is_dir() {
            for sub in ELECTRON_CACHE_SUBDIRS {
                let candidate = teams_root.join(sub);
                if let Some(item) = evaluate_candidate(
                    &candidate,
                    format!("Microsoft Teams · {sub}"),
                    CleanCategory::SystemTemp,
                    RiskTier::Safe,
                    Platform::Linux,
                    "linux.app.electron_cache",
                    "Desktop/IDE app cache subdir only (sessions, logins, settings, and extensions are protected)",
                    true,
                    config,
                    cancel,
                ) {
                    out.push(item);
                }
            }
        }
    }

    // Steam htmlcache only (never touches game shader caches)
    for steam_html in [
        roots
            .local_share_dir
            .as_ref()
            .map(|d| d.join("Steam").join("config").join("htmlcache")),
        Some(
            roots
                .home_dir
                .join(".steam")
                .join("steam")
                .join("config")
                .join("htmlcache"),
        ),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(item) = evaluate_candidate(
            &steam_html,
            "Steam · htmlcache",
            CleanCategory::SystemTemp,
            RiskTier::Safe,
            Platform::Linux,
            "linux.app.steam_htmlcache",
            "Steam client web view cache only (games, saves, logins, and game shader caches are untouched)",
            true,
            config,
            cancel,
        ) {
            out.push(item);
        }
    }

    // Flatpak per-app caches: ~/.var/app/*/cache
    if let Some(ref flatpak_dir) = roots.flatpak_app_dir {
        if let Ok(apps) = fs::read_dir(flatpak_dir) {
            for app in apps.flatten() {
                if cancel.load(Ordering::Relaxed) {
                    return out;
                }
                let app_id = app.file_name().to_string_lossy().to_string();
                let cache_path = app.path().join("cache");
                if let Some(item) = evaluate_candidate(
                    &cache_path,
                    format!("Flatpak Cache · {app_id}"),
                    CleanCategory::SystemTemp,
                    RiskTier::Safe,
                    Platform::Linux,
                    "linux.flatpak.cache",
                    "Flatpak sandboxed application cache",
                    true,
                    config,
                    cancel,
                ) {
                    out.push(item);
                }
            }
        }
    }

    // User coredumps
    if let Some(ref local_share) = roots.local_share_dir {
        let coredump = local_share.join("systemd").join("coredump");
        if let Some(item) = evaluate_candidate(
            &coredump,
            "User Systemd Coredumps",
            CleanCategory::CrashLogs,
            RiskTier::Safe,
            Platform::Linux,
            "linux.coredumps",
            "User-local crash coredump archives",
            true,
            config,
            cancel,
        ) {
            out.push(item);
        }
    }

    out
}
