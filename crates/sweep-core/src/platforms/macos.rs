use crate::models::{AppConfig, CleanCategory, Platform, PlatformRuleInfo, RiskTier, ScanItem};
use crate::platforms::{evaluate_candidate, PlatformRoots, ELECTRON_CACHE_SUBDIRS};
use crate::safety::{is_protected_path, is_symlink_or_junction};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use walkdir::WalkDir;

const MACOS_SUPPORT_ALLOWLIST: &[&str] = &[
    "apple",
    "cloudkit",
    "crashreporter",
    "dock",
    "icloud",
    "knowledge",
    "mobileme",
    "addressbook",
    "callhistorydb",
    "sweep",
];

pub fn rule_info() -> PlatformRuleInfo {
    PlatformRuleInfo {
        platform: Platform::Macos,
        rule_count: 11,
        highlights: vec![
            "~/Library/Caches (excluding com.apple.*, CloudKit, Keychains)".to_string(),
            "~/Library/Logs & DiagnosticReports".to_string(),
            "Xcode DerivedData, CoreSimulator, iOS DeviceSupport & Archives".to_string(),
            "Firefox/Zen/Floorp/LibreWolf, Opera, Vivaldi, Arc & Electron App Caches".to_string(),
            "Homebrew, CocoaPods, SwiftPM, .DS_Store & Orphaned App Support".to_string(),
        ],
    }
}

fn scan_ds_store_files(
    workspace_roots: &[std::path::PathBuf],
    config: &AppConfig,
    cancel: &AtomicBool,
    out: &mut Vec<ScanItem>,
) {
    for root in workspace_roots {
        if cancel.load(Ordering::Relaxed) || !root.is_dir() {
            continue;
        }
        for entry in WalkDir::new(root)
            .follow_links(false)
            .max_depth(4)
            .into_iter()
            .flatten()
        {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            if entry.file_type().is_file() && entry.file_name() == ".DS_Store" {
                if let Some(item) = evaluate_candidate(
                    entry.path(),
                    format!(
                        ".DS_Store ({})",
                        entry
                            .path()
                            .parent()
                            .and_then(|p| p.file_name())
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "folder".to_string())
                    ),
                    CleanCategory::SystemTemp,
                    RiskTier::Safe,
                    Platform::Macos,
                    "mac.ds_store",
                    "Finder metadata file inside workspace directory",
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

fn scan_orphaned_app_support(
    library: &Path,
    roots: &PlatformRoots,
    config: &AppConfig,
    cancel: &AtomicBool,
    out: &mut Vec<ScanItem>,
) {
    if !config.include_orphaned_apps {
        return;
    }
    let support = library.join("Application Support");
    let Ok(entries) = fs::read_dir(&support) else {
        return;
    };
    for entry in entries.flatten() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        if lower.starts_with("com.apple.")
            || MACOS_SUPPORT_ALLOWLIST.iter().any(|k| lower == *k)
            || roots
                .installed_apps_hints
                .iter()
                .any(|hint| lower.contains(hint) || hint.contains(&lower))
        {
            continue;
        }
        if let Some(item) = evaluate_candidate(
            &path,
            format!("Orphaned App Support: {name}"),
            CleanCategory::OrphanedApp,
            RiskTier::ReviewRecommended,
            Platform::Macos,
            "mac.orphaned.appsupport",
            "Unmatched ~/Library/Application Support directory — review before removing",
            false,
            config,
            cancel,
        ) {
            if item.modified_days_ago >= 30 || roots.installed_apps_hints.is_empty() {
                out.push(item);
            }
        }
    }
}

pub fn discover(roots: &PlatformRoots, config: &AppConfig, cancel: &AtomicBool) -> Vec<ScanItem> {
    let mut out = Vec::new();
    let Some(ref library) = roots.library_dir else {
        return out;
    };

    let caches_dir = library.join("Caches");
    if caches_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&caches_dir) {
            for entry in entries.flatten() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                let lower = name.to_lowercase();

                if lower.starts_with("com.apple.")
                    || lower.contains("cloudkit")
                    || lower.contains("keychain")
                    || matches!(lower.as_str(), "firefox" | "zen" | "floorp" | "librewolf")
                    || is_symlink_or_junction(&path)
                    || is_protected_path(&path, &config.protected_whitelist)
                {
                    continue;
                }

                let (category, rule_id, reason) = match name.as_str() {
                    "Homebrew" => (
                        CleanCategory::PackageStore,
                        "mac.pkg.homebrew",
                        "Homebrew downloaded bottle & formula cache",
                    ),
                    "CocoaPods" => (
                        CleanCategory::PackageStore,
                        "mac.pkg.cocoapods",
                        "CocoaPods podspec & archive cache",
                    ),
                    "org.swift.swiftpm" => (
                        CleanCategory::PackageStore,
                        "mac.pkg.swiftpm",
                        "Swift Package Manager repository cache",
                    ),
                    _ => (
                        CleanCategory::SystemTemp,
                        "mac.library.cache",
                        "Third-party macOS application cache in ~/Library/Caches",
                    ),
                };

                if let Some(item) = evaluate_candidate(
                    &path,
                    format!("Library Cache · {name}"),
                    category,
                    RiskTier::Safe,
                    Platform::Macos,
                    rule_id,
                    reason,
                    true,
                    config,
                    cancel,
                ) {
                    out.push(item);
                }
            }
        }
    }

    let logs_dir = library.join("Logs");
    let diag_reports = logs_dir.join("DiagnosticReports");
    if let Some(item) = evaluate_candidate(
        &diag_reports,
        "macOS DiagnosticReports",
        CleanCategory::CrashLogs,
        RiskTier::Safe,
        Platform::Macos,
        "mac.logs.diagnostic",
        "macOS crash reports and diagnostic logs",
        true,
        config,
        cancel,
    ) {
        out.push(item);
    }

    if logs_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&logs_dir) {
            for entry in entries.flatten() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if name.eq_ignore_ascii_case("DiagnosticReports") {
                    continue;
                }
                if let Some(item) = evaluate_candidate(
                    &path,
                    format!("macOS User Logs · {name}"),
                    CleanCategory::CrashLogs,
                    RiskTier::Safe,
                    Platform::Macos,
                    "mac.logs.user",
                    "macOS application log entry in ~/Library/Logs",
                    true,
                    config,
                    cancel,
                ) {
                    out.push(item);
                }
            }
        }
    }

    let derived_data = library.join("Developer").join("Xcode").join("DerivedData");
    if let Some(item) = evaluate_candidate(
        &derived_data,
        "Xcode DerivedData",
        CleanCategory::DevArtifact,
        RiskTier::ReviewRecommended,
        Platform::Macos,
        "mac.xcode.deriveddata",
        "Xcode compiled intermediates & indexes (rebuilt on next build)",
        false,
        config,
        cancel,
    ) {
        out.push(item);
    }

    let sim_caches = library
        .join("Developer")
        .join("CoreSimulator")
        .join("Caches");
    if let Some(item) = evaluate_candidate(
        &sim_caches,
        "CoreSimulator Caches",
        CleanCategory::DevArtifact,
        RiskTier::Safe,
        Platform::Macos,
        "mac.xcode.coresim",
        "iOS/watchOS Simulator dyld shared caches",
        true,
        config,
        cancel,
    ) {
        out.push(item);
    }

    let ios_device_support = library
        .join("Developer")
        .join("Xcode")
        .join("iOS DeviceSupport");
    if let Some(item) = evaluate_candidate(
        &ios_device_support,
        "Xcode iOS DeviceSupport",
        CleanCategory::DevArtifact,
        RiskTier::ReviewRecommended,
        Platform::Macos,
        "mac.xcode.device_support",
        "iOS device debug symbols in Xcode (re-extracted when device reconnects — review before removing)",
        false,
        config,
        cancel,
    ) {
        out.push(item);
    }

    let xcode_archives = library.join("Developer").join("Xcode").join("Archives");
    if let Some(item) = evaluate_candidate(
        &xcode_archives,
        "Xcode Archives",
        CleanCategory::DevArtifact,
        RiskTier::ReviewRecommended,
        Platform::Macos,
        "mac.xcode.archives",
        "Archived Xcode app builds and dSYMs (review before removing — needed to symbolicate old releases)",
        false,
        config,
        cancel,
    ) {
        out.push(item);
    }

    // Gecko browsers (Firefox, Zen, Floorp, LibreWolf) — ~/Library/Caches/<Browser>/Profiles/*/cache2
    for (browser_name, dir_name) in [
        ("Mozilla Firefox", "Firefox"),
        ("Zen Browser", "Zen"),
        ("Floorp", "Floorp"),
        ("LibreWolf", "LibreWolf"),
    ] {
        let profiles_root = caches_dir.join(dir_name).join("Profiles");
        if let Ok(profiles) = fs::read_dir(&profiles_root) {
            for profile in profiles.flatten() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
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
                    Platform::Macos,
                    "mac.browser.gecko_cache",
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

    let app_support = library.join("Application Support");
    // Chromium-based browsers on macOS (Opera, Opera GX, Vivaldi, Arc) — cache subdirs only
    for (browser_name, rel_path, nested_profiles) in [
        ("Opera", "com.operasoftware.Opera", false),
        ("Opera GX", "com.operasoftware.OperaGX", false),
        ("Vivaldi", "Vivaldi", true),
        ("Arc Browser", "Arc/User Data", true),
    ] {
        let root = app_support.join(rel_path);
        if !root.is_dir() {
            continue;
        }
        if nested_profiles {
            if let Ok(profiles) = fs::read_dir(&root) {
                for profile in profiles.flatten() {
                    let profile_path = profile.path();
                    if !profile_path.is_dir() {
                        continue;
                    }
                    let profile_name = profile.file_name().to_string_lossy().to_string();
                    for subdir in ["Cache", "Code Cache", "GPUCache", "DawnCache"] {
                        let candidate = profile_path.join(subdir);
                        if let Some(item) = evaluate_candidate(
                            &candidate,
                            format!("{browser_name} ({profile_name}) · {subdir}"),
                            CleanCategory::BrowserCache,
                            RiskTier::Safe,
                            Platform::Macos,
                            "mac.browser.cache",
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
        } else {
            for subdir in ["Cache", "Code Cache", "GPUCache", "DawnCache"] {
                let candidate = root.join(subdir);
                if let Some(item) = evaluate_candidate(
                    &candidate,
                    format!("{browser_name} · {subdir}"),
                    CleanCategory::BrowserCache,
                    RiskTier::Safe,
                    Platform::Macos,
                    "mac.browser.cache",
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

    // IDE & Electron desktop apps (strictly cache subdirs only)
    for (app_name, rel_path) in [
        ("VS Code", "Code"),
        ("Cursor", "Cursor"),
        ("Windsurf", "Windsurf"),
        ("Discord", "discord"),
        ("Slack", "Slack"),
        ("Microsoft Teams", "Microsoft/Teams"),
        ("Notion", "Notion"),
        ("Obsidian", "obsidian"),
    ] {
        let app_root = app_support.join(rel_path);
        if !app_root.is_dir() {
            continue;
        }
        for subdir in ELECTRON_CACHE_SUBDIRS {
            let candidate = app_root.join(subdir);
            if let Some(item) = evaluate_candidate(
                &candidate,
                format!("{app_name} · {subdir}"),
                CleanCategory::SystemTemp,
                RiskTier::Safe,
                Platform::Macos,
                "mac.app.electron_cache",
                "Desktop/IDE app cache subdir only (sessions, logins, settings, and extensions are protected)",
                true,
                config,
                cancel,
            ) {
                out.push(item);
            }
        }
    }

    let steam_htmlcache = app_support.join("Steam").join("config").join("htmlcache");
    if let Some(item) = evaluate_candidate(
        &steam_htmlcache,
        "Steam · htmlcache",
        CleanCategory::SystemTemp,
        RiskTier::Safe,
        Platform::Macos,
        "mac.app.steam_htmlcache",
        "Steam client web view cache only (games, saves, logins, and game shader caches are untouched)",
        true,
        config,
        cancel,
    ) {
        out.push(item);
    }

    scan_ds_store_files(&config.workspace_roots, config, cancel, &mut out);
    scan_orphaned_app_support(library, roots, config, cancel, &mut out);

    out
}
