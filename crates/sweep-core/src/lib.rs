pub mod cleaner;
pub mod dev_ai;
pub mod git_guard;
pub mod models;
pub mod platforms;
pub mod safety;

use models::{
    AppConfig, CleanCategory, DiskOverview, Platform, ScanItem, ScanProfile, ScanProgressEvent,
    ScanSummary, SystemOverview,
};
use platforms::{all_platform_rule_info, discover_platform_items, PlatformRoots};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use sysinfo::{Disks, System};
use uuid::Uuid;

pub fn default_app_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .or_else(dirs::config_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("sweep")
}

pub fn default_journal_path() -> PathBuf {
    default_app_data_dir().join("sessions.json")
}

pub fn default_settings_path() -> PathBuf {
    default_app_data_dir().join("settings.json")
}

pub fn load_settings(settings_path: &std::path::Path) -> AppConfig {
    let Ok(raw) = std::fs::read_to_string(settings_path) else {
        return AppConfig::default();
    };
    serde_json::from_str::<AppConfig>(&raw).unwrap_or_default()
}

pub fn save_settings(
    settings_path: &std::path::Path,
    config: &AppConfig,
) -> Result<(), models::SweepError> {
    if let Some(parent) = settings_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(config)?;
    std::fs::write(settings_path, json)?;
    Ok(())
}

pub fn collect_system_overview(journal_path: &std::path::Path) -> SystemOverview {
    let mut sys = System::new_all();
    sys.refresh_all();

    let disks_info = Disks::new_with_refreshed_list();
    let mut seen_mounts = HashSet::new();
    let mut disks = Vec::new();
    for disk in disks_info.list() {
        let mount = disk.mount_point().to_string_lossy().to_string();
        if !seen_mounts.insert(mount.clone()) {
            continue;
        }
        let total = disk.total_space();
        let avail = disk.available_space();
        if total == 0 {
            continue;
        }
        disks.push(DiskOverview {
            mount_point: mount,
            name: disk.name().to_string_lossy().to_string(),
            total_bytes: total,
            available_bytes: avail,
            used_bytes: total.saturating_sub(avail),
            file_system: disk.file_system().to_string_lossy().to_string(),
        });
    }

    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| std::env::consts::ARCH.to_string());

    let platform_rules = all_platform_rule_info();
    let current_platform = Platform::current();
    let active_rules_count = platform_rules
        .iter()
        .find(|p| p.platform == current_platform)
        .map(|p| p.rule_count)
        .unwrap_or(0)
        + 48; // dev_ai + global store rules

    SystemOverview {
        platform: current_platform,
        os_name: System::name().unwrap_or_else(|| current_platform.display_name().to_string()),
        os_version: System::os_version().unwrap_or_else(|| "Unknown".to_string()),
        arch: std::env::consts::ARCH.to_string(),
        hostname: System::host_name().unwrap_or_else(|| "localhost".to_string()),
        cpu_brand,
        total_memory_bytes: sys.total_memory(),
        disks,
        lifetime_reclaimed_bytes: cleaner::lifetime_reclaimed_bytes(journal_path),
        active_rules_count,
        platform_rules,
    }
}

pub fn run_scan_with_roots<F>(
    roots: &PlatformRoots,
    profile: ScanProfile,
    config: &AppConfig,
    cancel: &AtomicBool,
    on_progress: F,
) -> ScanSummary
where
    F: FnMut(ScanProgressEvent),
{
    run_scan_with_roots_and_drives(roots, profile, config, &[], cancel, on_progress)
}

pub fn run_scan_with_roots_and_drives<F>(
    roots: &PlatformRoots,
    profile: ScanProfile,
    config: &AppConfig,
    target_drives: &[String],
    cancel: &AtomicBool,
    mut on_progress: F,
) -> ScanSummary
where
    F: FnMut(ScanProgressEvent),
{
    let start = Instant::now();
    let mut items: Vec<ScanItem> = Vec::new();
    let mut seen_paths = HashSet::<PathBuf>::new();

    on_progress(ScanProgressEvent {
        phase: "platform_caches".to_string(),
        scanned_paths: 0,
        found_items: 0,
        found_bytes: 0,
        current_target: roots.platform.display_name().to_string(),
    });

    for item in discover_platform_items(roots, config, cancel) {
        if safety::path_matches_target_drives(&item.path, target_drives)
            && seen_paths.insert(item.path.clone())
        {
            items.push(item);
        }
    }

    if !target_drives.is_empty() && !cancel.load(Ordering::Relaxed) {
        for item in dev_ai::discover_selected_drive_items(
            target_drives,
            config,
            profile,
            roots.platform,
            cancel,
        ) {
            if safety::path_matches_target_drives(&item.path, target_drives)
                && seen_paths.insert(item.path.clone())
            {
                items.push(item);
            }
        }
    }

    if !cancel.load(Ordering::Relaxed) && profile == ScanProfile::DeepWorkspace {
        let bytes_so_far: u64 = items.iter().map(|i| i.size_bytes).sum();
        on_progress(ScanProgressEvent {
            phase: "dev_workspaces".to_string(),
            scanned_paths: items.len(),
            found_items: items.len(),
            found_bytes: bytes_so_far,
            current_target: "Developer artifacts".to_string(),
        });

        for item in dev_ai::discover_workspace_artifacts(config, roots.platform, cancel) {
            if safety::path_matches_target_drives(&item.path, target_drives)
                && seen_paths.insert(item.path.clone())
            {
                items.push(item);
            }
        }

        if !cancel.load(Ordering::Relaxed) {
            for item in dev_ai::discover_shared_cargo_target(roots, config, cancel) {
                if safety::path_matches_target_drives(&item.path, target_drives)
                    && seen_paths.insert(item.path.clone())
                {
                    items.push(item);
                }
            }
        }

        if !cancel.load(Ordering::Relaxed) {
            let bytes_so_far: u64 = items.iter().map(|i| i.size_bytes).sum();
            on_progress(ScanProgressEvent {
                phase: "package_stores".to_string(),
                scanned_paths: items.len(),
                found_items: items.len(),
                found_bytes: bytes_so_far,
                current_target: "Global package stores".to_string(),
            });
            for item in dev_ai::discover_package_stores(roots, config, cancel) {
                if safety::path_matches_target_drives(&item.path, target_drives)
                    && seen_paths.insert(item.path.clone())
                {
                    items.push(item);
                }
            }
        }

        if !cancel.load(Ordering::Relaxed) {
            let bytes_so_far: u64 = items.iter().map(|i| i.size_bytes).sum();
            on_progress(ScanProgressEvent {
                phase: "ai_models".to_string(),
                scanned_paths: items.len(),
                found_items: items.len(),
                found_bytes: bytes_so_far,
                current_target: "Local AI model weights".to_string(),
            });
            for item in dev_ai::discover_ai_models(roots, config, cancel) {
                if safety::path_matches_target_drives(&item.path, target_drives)
                    && seen_paths.insert(item.path.clone())
                {
                    items.push(item);
                }
            }
        }
    }

    finalize_scan_summary(roots.platform, profile, items, start, cancel, on_progress)
}

fn finalize_scan_summary<F>(
    platform: Platform,
    profile: ScanProfile,
    mut items: Vec<ScanItem>,
    start: Instant,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> ScanSummary
where
    F: FnMut(ScanProgressEvent),
{
    items.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));

    let mut total_bytes: u64 = 0;
    let mut selected_bytes: u64 = 0;
    let mut category_totals = BTreeMap::<CleanCategory, u64>::new();
    for item in &items {
        total_bytes = total_bytes.saturating_add(item.size_bytes);
        if item.default_selected {
            selected_bytes = selected_bytes.saturating_add(item.size_bytes);
        }
        *category_totals.entry(item.category).or_insert(0) += item.size_bytes;
    }

    let cancelled = cancel.load(Ordering::Relaxed);
    on_progress(ScanProgressEvent {
        phase: "complete".to_string(),
        scanned_paths: items.len(),
        found_items: items.len(),
        found_bytes: total_bytes,
        current_target: "Done".to_string(),
    });

    ScanSummary {
        scan_id: Uuid::new_v4().to_string(),
        platform,
        profile,
        total_bytes,
        selected_bytes,
        item_count: items.len(),
        category_totals,
        items,
        duration_ms: start.elapsed().as_millis() as u64,
        cancelled,
    }
}

pub fn run_workspace_scan<F>(config: &AppConfig, cancel: &AtomicBool, on_progress: F) -> ScanSummary
where
    F: FnMut(ScanProgressEvent),
{
    run_workspace_scan_for_drives(config, &[], cancel, on_progress)
}

pub fn run_workspace_scan_for_drives<F>(
    config: &AppConfig,
    target_drives: &[String],
    cancel: &AtomicBool,
    mut on_progress: F,
) -> ScanSummary
where
    F: FnMut(ScanProgressEvent),
{
    let start = Instant::now();
    let platform = Platform::current();
    on_progress(ScanProgressEvent {
        phase: "dev_workspaces".to_string(),
        scanned_paths: 0,
        found_items: 0,
        found_bytes: 0,
        current_target: "Developer artifacts".to_string(),
    });

    let mut seen_paths = HashSet::<PathBuf>::new();
    let mut items = Vec::new();
    for item in dev_ai::discover_workspace_artifacts(config, platform, cancel) {
        if safety::path_matches_target_drives(&item.path, target_drives)
            && seen_paths.insert(item.path.clone())
        {
            items.push(item);
        }
    }
    if !cancel.load(Ordering::Relaxed) {
        let roots = PlatformRoots::from_host();
        for item in dev_ai::discover_shared_cargo_target(&roots, config, cancel) {
            if safety::path_matches_target_drives(&item.path, target_drives)
                && seen_paths.insert(item.path.clone())
            {
                items.push(item);
            }
        }
    }

    finalize_scan_summary(
        platform,
        ScanProfile::DeepWorkspace,
        items,
        start,
        cancel,
        on_progress,
    )
}

pub fn run_scan<F>(
    profile: ScanProfile,
    config: &AppConfig,
    cancel: &AtomicBool,
    on_progress: F,
) -> ScanSummary
where
    F: FnMut(ScanProgressEvent),
{
    let roots = PlatformRoots::from_host();
    run_scan_with_roots_and_drives(&roots, profile, config, &[], cancel, on_progress)
}

pub fn run_scan_for_drives<F>(
    profile: ScanProfile,
    config: &AppConfig,
    target_drives: &[String],
    cancel: &AtomicBool,
    on_progress: F,
) -> ScanSummary
where
    F: FnMut(ScanProgressEvent),
{
    let roots = PlatformRoots::from_host();
    run_scan_with_roots_and_drives(&roots, profile, config, target_drives, cancel, on_progress)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleaner::{build_dry_run, execute_clean, load_history};
    use crate::models::{CleanMode, GitStatus, RiskTier, SweepError};
    use std::fs;
    use std::path::Path;
    use tempfile::TempDir;

    fn write_bytes(path: &Path, size: usize) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, vec![b'x'; size]).unwrap();
    }

    #[test]
    fn windows_rules_discover_caches_and_protect_credentials() {
        let dir = TempDir::new().unwrap();
        let roots = PlatformRoots::for_sandbox(Platform::Windows, dir.path());
        let local = roots.local_app_data.as_ref().unwrap();

        write_bytes(&local.join("Temp/installer.tmp"), 2048);
        write_bytes(&local.join("D3DSCache/shader.bin"), 4096);
        write_bytes(
            &local.join("Microsoft/Windows/WER/ReportArchive/err.wer"),
            1024,
        );
        write_bytes(
            &local.join("Google/Chrome/User Data/Default/Cache/data_0"),
            8192,
        );
        // Sensitive browser files MUST NEVER be discovered
        write_bytes(&local.join("Google/Chrome/User Data/Default/Cookies"), 512);
        write_bytes(
            &local.join("Google/Chrome/User Data/Default/Login Data"),
            512,
        );
        write_bytes(
            &local.join("Google/Chrome/User Data/Default/Local Storage/leveldb"),
            512,
        );

        let cfg = AppConfig::default();
        let cancel = AtomicBool::new(false);
        let items = discover_platform_items(&roots, &cfg, &cancel);

        assert!(items.iter().any(|i| i.rule_id == "win.temp"));
        assert!(items.iter().any(|i| i.rule_id == "win.shader.d3d"));
        assert!(items.iter().any(|i| i.rule_id == "win.wer.archive"));
        assert!(items.iter().any(|i| i.rule_id == "win.browser.cache"));
        assert!(!items
            .iter()
            .any(|i| i.path.to_string_lossy().contains("Cookies")));
        assert!(!items
            .iter()
            .any(|i| i.path.to_string_lossy().contains("Login Data")));
        assert!(!items
            .iter()
            .any(|i| i.path.to_string_lossy().contains("Local Storage")));
    }

    #[test]
    fn macos_rules_exclude_apple_system_caches_and_find_xcode_homebrew() {
        let dir = TempDir::new().unwrap();
        let roots = PlatformRoots::for_sandbox(Platform::Macos, dir.path());
        let lib = roots.library_dir.as_ref().unwrap();

        write_bytes(&lib.join("Caches/com.apple.Safari/cache.db"), 4096);
        write_bytes(&lib.join("Caches/CloudKit/zone.db"), 4096);
        write_bytes(&lib.join("Caches/Homebrew/downloads/pkg.tar.gz"), 8192);
        write_bytes(&lib.join("Logs/DiagnosticReports/crash.ips"), 1024);
        write_bytes(
            &lib.join("Developer/Xcode/DerivedData/MyApp/build.o"),
            16384,
        );

        let cfg = AppConfig {
            workspace_roots: vec![],
            ..AppConfig::default()
        };
        let cancel = AtomicBool::new(false);
        let items = discover_platform_items(&roots, &cfg, &cancel);

        assert!(!items
            .iter()
            .any(|i| i.path.to_string_lossy().contains("com.apple.")));
        assert!(!items
            .iter()
            .any(|i| i.path.to_string_lossy().contains("CloudKit")));
        assert!(items.iter().any(|i| i.rule_id == "mac.pkg.homebrew"));
        assert!(items.iter().any(|i| i.rule_id == "mac.logs.diagnostic"));
        let xcode = items
            .iter()
            .find(|i| i.rule_id == "mac.xcode.deriveddata")
            .unwrap();
        assert!(!xcode.default_selected);
    }

    #[test]
    fn linux_rules_discover_xdg_mesa_flatpak_and_aur_caches() {
        let dir = TempDir::new().unwrap();
        let roots = PlatformRoots::for_sandbox(Platform::Linux, dir.path());
        let cache = roots.xdg_cache_home.as_ref().unwrap();

        write_bytes(&cache.join("thumbnails/normal/thumb.png"), 2048);
        write_bytes(&cache.join("mesa_shader_cache/index"), 4096);
        write_bytes(&cache.join("yay/aur-pkg/src.tar.zst"), 4096);
        write_bytes(
            &roots
                .flatpak_app_dir
                .as_ref()
                .unwrap()
                .join("org.mozilla.firefox/cache/tmp.bin"),
            3072,
        );
        write_bytes(
            &roots
                .local_share_dir
                .as_ref()
                .unwrap()
                .join("systemd/coredump/core.lz4"),
            2048,
        );

        let cfg = AppConfig::default();
        let cancel = AtomicBool::new(false);
        let items = discover_platform_items(&roots, &cfg, &cancel);

        assert!(items.iter().any(|i| i.rule_id == "linux.xdg.thumbnails"));
        assert!(items.iter().any(|i| i.rule_id == "linux.shader.mesa"));
        assert!(items.iter().any(|i| i.rule_id == "linux.pkg.yay"));
        assert!(items.iter().any(|i| i.rule_id == "linux.flatpak.cache"));
        assert!(items.iter().any(|i| i.rule_id == "linux.coredumps"));
    }

    #[test]
    fn safety_blocklist_protects_os_roots_ssh_git_and_whitelist() {
        let whitelist = vec![PathBuf::from("/home/user/important-project")];
        assert!(safety::is_protected_path(
            Path::new("C:\\Windows"),
            &whitelist
        ));
        assert!(safety::is_protected_path(Path::new("/System"), &whitelist));
        assert!(safety::is_protected_path(
            Path::new("/home/user/.ssh/id_ed25519"),
            &whitelist
        ));
        assert!(safety::is_protected_path(
            Path::new("/home/user/repo/.git"),
            &whitelist
        ));
        assert!(safety::is_protected_path(
            Path::new("/home/user/important-project/target"),
            &whitelist
        ));
        assert!(safety::is_protected_path(
            Path::new("/Users/dev/Library/Application Support/Google/Chrome/Default/Cookies"),
            &whitelist
        ));
        assert!(!safety::is_protected_path(
            Path::new("/Users/dev/Library/Caches/Google/Chrome/Default/Cache"),
            &whitelist
        ));
    }

    #[test]
    fn dev_scanner_respects_csproj_rule_git_active_guard_and_ai_large_asset() {
        let dir = TempDir::new().unwrap();
        let roots = PlatformRoots::for_sandbox(Platform::Linux, dir.path());

        // 1. Active Rust project with .git -> unchecked by default
        let active_rust = dir.path().join("workspace/active-crate");
        write_bytes(&active_rust.join("Cargo.toml"), 64);
        write_bytes(&active_rust.join("src/main.rs"), 128);
        write_bytes(&active_rust.join(".git/HEAD"), 24);
        write_bytes(&active_rust.join("target/debug/app.bin"), 4096);

        // 2. Dirty Git project -> DirtyGit & unchecked
        let dirty_node = dir.path().join("workspace/dirty-web");
        write_bytes(&dirty_node.join("package.json"), 64);
        write_bytes(&dirty_node.join(".git/MERGE_HEAD"), 16);
        write_bytes(&dirty_node.join("node_modules/pkg/index.js"), 2048);

        // 3. Plain `bin/` WITHOUT `.csproj` must NOT be touched; WITH `.csproj` MUST be found
        let plain_bin = dir.path().join("workspace/shell-scripts");
        write_bytes(&plain_bin.join("bin/my-tool.sh"), 1024);

        let dotnet_app = dir.path().join("workspace/dotnet-svc");
        write_bytes(&dotnet_app.join("Service.csproj"), 128);
        write_bytes(&dotnet_app.join("bin/Debug/svc.dll"), 2048);
        write_bytes(&dotnet_app.join("obj/Debug/svc.o"), 1024);

        // 4. AI Model weights -> LargeAsset & NEVER auto-selected
        write_bytes(
            &dir.path().join(
                ".cache/huggingface/hub/models--Qwen--Qwen2.5-7B/snapshots/1/model.safetensors",
            ),
            16384,
        );

        let cfg = AppConfig {
            dormancy_days: 14,
            workspace_roots: vec![dir.path().join("workspace")],
            protected_whitelist: vec![],
            include_orphaned_apps: false,
            include_ai_models: true,
            scan_profile: ScanProfile::DeepWorkspace,
        };
        let cancel = AtomicBool::new(false);
        let summary =
            run_scan_with_roots(&roots, ScanProfile::DeepWorkspace, &cfg, &cancel, |_| {});

        let rust_item = summary
            .items
            .iter()
            .find(|i| {
                i.path.ends_with("active-crate/target") || i.path.ends_with("active-crate\\target")
            })
            .unwrap();
        assert_eq!(rust_item.git_status, GitStatus::Active);
        assert!(!rust_item.default_selected);

        let dirty_item = summary
            .items
            .iter()
            .find(|i| i.name.contains("dirty-web"))
            .unwrap();
        assert_eq!(dirty_item.git_status, GitStatus::DirtyGit);
        assert!(!dirty_item.default_selected);

        assert!(!summary
            .items
            .iter()
            .any(|i| i.path.to_string_lossy().contains("shell-scripts")));
        assert!(summary.items.iter().any(|i| i.rule_id == "dev.dotnet.bin"));
        assert!(summary.items.iter().any(|i| i.rule_id == "dev.dotnet.obj"));

        let hf_item = summary
            .items
            .iter()
            .find(|i| i.category == CleanCategory::AiModel)
            .unwrap();
        assert_eq!(hf_item.risk_tier, RiskTier::LargeAsset);
        assert!(!hf_item.default_selected);
    }

    #[test]
    fn dry_run_permanent_token_gate_and_receipt_journal_work_in_tempdir() {
        let dir = TempDir::new().unwrap();
        let target_file = dir.path().join("cache/temp_blob.bin");
        write_bytes(&target_file, 4096);
        let journal = dir.path().join("journal/sessions.json");

        let item = ScanItem {
            id: "test-1".to_string(),
            name: "Temp Blob".to_string(),
            path: target_file.clone(),
            category: CleanCategory::SystemTemp,
            risk_tier: RiskTier::Safe,
            size_bytes: 4096,
            file_count: 1,
            modified_days_ago: 20,
            git_status: GitStatus::NotRepo,
            platform: Platform::current(),
            default_selected: true,
            reason: "test".to_string(),
            rule_id: "test.temp".to_string(),
        };

        let cfg = AppConfig::default();
        let report = build_dry_run(
            std::slice::from_ref(&item),
            &["test-1".to_string()],
            CleanMode::Permanent,
            &cfg,
        );
        assert_eq!(report.total_bytes, 4096);
        assert_eq!(report.item_count, 1);

        // Missing or wrong token must fail without deleting
        let err = execute_clean(
            std::slice::from_ref(&item),
            &["test-1".to_string()],
            CleanMode::Permanent,
            Some("WRONG"),
            &cfg,
            &journal,
        )
        .unwrap_err();
        assert!(matches!(err, SweepError::ConfirmationRequired));
        assert!(target_file.exists());

        // Valid token deletes and records receipt
        let receipt = execute_clean(
            std::slice::from_ref(&item),
            &["test-1".to_string()],
            CleanMode::Permanent,
            Some("DELETE"),
            &cfg,
            &journal,
        )
        .unwrap();
        assert_eq!(receipt.freed_bytes, 4096);
        assert_eq!(receipt.cleaned_count, 1);
        assert!(!target_file.exists());
        assert_eq!(load_history(&journal).len(), 1);
    }

    #[test]
    fn cloud_synced_paths_and_locked_error_isolation_behave_safely() {
        let dir = TempDir::new().unwrap();
        assert!(safety::is_cloud_synced_path(Path::new(
            "C:\\Users\\user\\OneDrive\\Projects"
        )));
        assert!(safety::is_cloud_synced_path(Path::new(
            "G:\\My Drive\\projects"
        )));
        assert!(safety::is_cloud_synced_path(Path::new(
            "/Users/user/Library/Mobile Documents/com~apple~CloudDocs"
        )));
        assert!(!safety::is_cloud_synced_path(Path::new(
            "C:\\dev-local\\sweep"
        )));

        let existing = dir.path().join("ok_cache.bin");
        write_bytes(&existing, 1024);
        let missing = dir.path().join("already_gone.bin");
        let protected = PathBuf::from("C:\\Windows\\System32\\Cookies");

        let items = vec![
            ScanItem {
                id: "ok".to_string(),
                name: "OK Cache".to_string(),
                path: existing.clone(),
                category: CleanCategory::SystemTemp,
                risk_tier: RiskTier::Safe,
                size_bytes: 1024,
                file_count: 1,
                modified_days_ago: 15,
                git_status: GitStatus::NotRepo,
                platform: Platform::current(),
                default_selected: true,
                reason: "ok".to_string(),
                rule_id: "test.ok".to_string(),
            },
            ScanItem {
                id: "missing".to_string(),
                name: "Missing Cache".to_string(),
                path: missing,
                category: CleanCategory::SystemTemp,
                risk_tier: RiskTier::Safe,
                size_bytes: 512,
                file_count: 1,
                modified_days_ago: 15,
                git_status: GitStatus::NotRepo,
                platform: Platform::current(),
                default_selected: true,
                reason: "missing".to_string(),
                rule_id: "test.missing".to_string(),
            },
            ScanItem {
                id: "blocked".to_string(),
                name: "Protected Cookies".to_string(),
                path: protected,
                category: CleanCategory::BrowserCache,
                risk_tier: RiskTier::Safe,
                size_bytes: 256,
                file_count: 1,
                modified_days_ago: 15,
                git_status: GitStatus::NotRepo,
                platform: Platform::current(),
                default_selected: false,
                reason: "blocked".to_string(),
                rule_id: "test.blocked".to_string(),
            },
        ];

        let cfg = AppConfig::default();
        let journal = dir.path().join("sessions.json");
        let receipt = execute_clean(
            &items,
            &[
                "ok".to_string(),
                "missing".to_string(),
                "blocked".to_string(),
            ],
            CleanMode::Permanent,
            Some("DELETE"),
            &cfg,
            &journal,
        )
        .unwrap();

        assert_eq!(receipt.cleaned_count, 1);
        assert_eq!(receipt.freed_bytes, 1024);
        assert_eq!(receipt.skipped_items.len(), 2);
        assert!(!existing.exists());
    }

    #[cfg(unix)]
    #[test]
    fn symlink_traversal_is_blocked() {
        let dir = TempDir::new().unwrap();
        let secret = dir.path().join("real_secret/secret.txt");
        write_bytes(&secret, 1024);
        let link = dir.path().join("cache_dir/linked_secret");
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(secret.parent().unwrap(), &link).unwrap();

        let cancel = AtomicBool::new(false);
        assert!(safety::is_symlink_or_junction(&link));
        assert!(safety::measure_path(&link, &cancel).is_none());
    }

    fn set_mtime_days_ago(path: &Path, days: u64) {
        let target = std::time::SystemTime::now()
            .checked_sub(std::time::Duration::from_secs(days * 86_400))
            .unwrap();
        if path.is_dir() {
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                let file = fs::OpenOptions::new()
                    .access_mode(0x0100)
                    .custom_flags(0x0200_0000)
                    .open(path)
                    .unwrap();
                file.set_modified(target).unwrap();
            }
            #[cfg(not(windows))]
            {
                let file = fs::File::open(path).unwrap();
                file.set_modified(target).unwrap();
            }
        } else {
            let file = fs::OpenOptions::new().write(true).open(path).unwrap();
            file.set_modified(target).unwrap();
        }
    }

    #[test]
    fn non_git_active_project_with_old_node_modules_is_not_auto_selected() {
        let dir = TempDir::new().unwrap();
        let project = dir.path().join("workspace/active-non-git-web");
        write_bytes(&project.join("package.json"), 64);
        write_bytes(&project.join("src/index.ts"), 128);
        write_bytes(&project.join("node_modules/pkg/index.js"), 2048);

        // Age node_modules to 40 days ago while src/index.ts stays fresh (0d ago)
        set_mtime_days_ago(&project.join("node_modules/pkg/index.js"), 40);
        set_mtime_days_ago(&project.join("node_modules/pkg"), 40);
        set_mtime_days_ago(&project.join("node_modules"), 40);

        let cfg = AppConfig {
            dormancy_days: 14,
            workspace_roots: vec![dir.path().join("workspace")],
            protected_whitelist: vec![],
            include_orphaned_apps: false,
            include_ai_models: false,
            scan_profile: ScanProfile::DeepWorkspace,
        };
        let cancel = AtomicBool::new(false);
        let summary = run_workspace_scan(&cfg, &cancel, |_| {});

        let nm = summary
            .items
            .iter()
            .find(|i| i.rule_id == "dev.node.modules")
            .unwrap();
        assert_eq!(nm.git_status, GitStatus::NotRepo);
        assert!(nm.modified_days_ago < 14);
        assert_eq!(nm.risk_tier, RiskTier::ReviewRecommended);
        assert!(!nm.default_selected);
    }

    #[test]
    fn macos_logs_and_diagnostic_reports_have_zero_double_counting() {
        let dir = TempDir::new().unwrap();
        let roots = PlatformRoots::for_sandbox(Platform::Macos, dir.path());
        let logs = roots.library_dir.as_ref().unwrap().join("Logs");

        write_bytes(&logs.join("DiagnosticReports/crash.ips"), 1024);
        write_bytes(&logs.join("MyApp/app.log"), 2048);
        write_bytes(&logs.join("updater.log"), 512);

        let cfg = AppConfig {
            workspace_roots: vec![],
            include_orphaned_apps: false,
            include_ai_models: false,
            ..AppConfig::default()
        };
        let cancel = AtomicBool::new(false);
        let summary = run_scan_with_roots(&roots, ScanProfile::QuickSystem, &cfg, &cancel, |_| {});

        assert_eq!(summary.total_bytes, 1024 + 2048 + 512);
        let ids: Vec<String> = summary.items.iter().map(|i| i.id.clone()).collect();
        let journal = dir.path().join("sessions.json");
        let receipt = execute_clean(
            &summary.items,
            &ids,
            CleanMode::Permanent,
            Some("DELETE"),
            &cfg,
            &journal,
        )
        .unwrap();

        assert!(receipt.skipped_items.is_empty());
        assert_eq!(receipt.freed_bytes, 1024 + 2048 + 512);
        assert!(logs.is_dir());
    }

    #[test]
    fn safety_blocks_traversal_home_roots_and_browser_network_subpaths() {
        let whitelist = vec![PathBuf::from("/home/u/safe-proj")];

        // 1. .. and . lexical traversal
        assert!(safety::is_protected_path(
            Path::new(r"C:\Users\u\Temp\..\..\Windows"),
            &whitelist
        ));
        assert!(safety::is_protected_path(
            Path::new(r"C:\Users\u\Temp\..\..\..\Windows"),
            &whitelist
        ));
        assert!(safety::is_protected_path(
            Path::new("/home/u/cache/../../.ssh"),
            &whitelist
        ));
        assert!(safety::is_protected_path(
            Path::new("/home/u/cache/../.ssh/id_ed25519"),
            &whitelist
        ));
        assert!(safety::is_protected_path(
            Path::new("/home/u/safe-proj/sub/../target"),
            &whitelist
        ));

        // 2. User home directory roots
        assert!(safety::is_protected_path(
            Path::new(r"C:\Users\user"),
            &whitelist
        ));
        assert!(safety::is_protected_path(
            Path::new("/Users/user"),
            &whitelist
        ));
        assert!(safety::is_protected_path(
            Path::new("/home/user"),
            &whitelist
        ));
        assert!(!safety::is_protected_path(
            Path::new(r"C:\Users\user\AppData\Local\Temp"),
            &whitelist
        ));

        // 3. Any path inside a browser Network directory
        assert!(safety::is_protected_path(
            Path::new(
                r"C:\Users\u\AppData\Local\Google\Chrome\User Data\Default\Network\Cookies-journal"
            ),
            &whitelist
        ));
        assert!(safety::is_protected_path(
            Path::new("User Data/Default/Network/TransportSecurity"),
            &whitelist
        ));
        assert!(safety::is_protected_path(
            Path::new("User Data/Default/Network"),
            &whitelist
        ));
        assert!(!safety::is_protected_path(
            Path::new(r"C:\Users\u\AppData\Local\Google\Chrome\User Data\Default\Cache\Cache_Data"),
            &whitelist
        ));
    }

    #[test]
    fn windows_temp_container_cleaning_preserves_root_and_cleans_children() {
        let dir = TempDir::new().unwrap();
        let roots = PlatformRoots::for_sandbox(Platform::Windows, dir.path());
        let temp_dir = roots.temp_dirs[0].clone();

        let child_a = temp_dir.join("installer.tmp");
        let child_b = temp_dir.join("nested/chunk.bin");
        let protected_child = temp_dir.join("Cookies");
        write_bytes(&child_a, 1024);
        write_bytes(&child_b, 2048);
        write_bytes(&protected_child, 512);

        let cfg = AppConfig {
            workspace_roots: vec![],
            protected_whitelist: vec![],
            include_orphaned_apps: false,
            include_ai_models: false,
            ..AppConfig::default()
        };
        let cancel = AtomicBool::new(false);
        let items = discover_platform_items(&roots, &cfg, &cancel);
        let temp_item = items.iter().find(|i| i.rule_id == "win.temp").unwrap();

        #[cfg(windows)]
        let locked_file = {
            use std::os::windows::fs::OpenOptionsExt;
            let p = temp_dir.join("in_use.lock");
            write_bytes(&p, 256);
            let handle = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .share_mode(0)
                .open(&p)
                .unwrap();
            Some((p, handle))
        };

        let journal = dir.path().join("sessions.json");
        let receipt = execute_clean(
            std::slice::from_ref(temp_item),
            std::slice::from_ref(&temp_item.id),
            CleanMode::Permanent,
            Some("DELETE"),
            &cfg,
            &journal,
        )
        .unwrap();

        assert!(temp_dir.exists() && temp_dir.is_dir());
        assert!(!child_a.exists());
        assert!(!temp_dir.join("nested").exists());
        assert!(protected_child.exists());
        assert_eq!(receipt.cleaned_count, 1);
        assert_eq!(receipt.freed_bytes, 1024 + 2048);

        #[cfg(windows)]
        {
            let (locked_path, handle) = locked_file.unwrap();
            assert!(locked_path.exists());
            drop(handle);
            assert_eq!(receipt.skipped_items.len(), 2);
        }
        #[cfg(not(windows))]
        assert_eq!(receipt.skipped_items.len(), 1);
    }

    #[test]
    fn dotnet_vbproj_and_windows_installed_hints_work() {
        let dir = TempDir::new().unwrap();

        // 1. .vbproj gates bin/ and obj/
        let vb_app = dir.path().join("workspace/vb-app");
        write_bytes(&vb_app.join("App.vbproj"), 128);
        write_bytes(&vb_app.join("bin/Debug/app.dll"), 1024);
        write_bytes(&vb_app.join("obj/Debug/app.o"), 512);

        let cfg = AppConfig {
            dormancy_days: 14,
            workspace_roots: vec![dir.path().join("workspace")],
            protected_whitelist: vec![],
            include_orphaned_apps: true,
            include_ai_models: false,
            scan_profile: ScanProfile::DeepWorkspace,
        };
        let cancel = AtomicBool::new(false);
        let summary = run_workspace_scan(&cfg, &cancel, |_| {});
        assert!(summary.items.iter().any(|i| i.rule_id == "dev.dotnet.bin"));
        assert!(summary.items.iter().any(|i| i.rule_id == "dev.dotnet.obj"));

        // 2. Installed hints collect %LOCALAPPDATA%\Programs and Start Menu\Programs
        let programs_dir = dir.path().join("Local/Programs");
        fs::create_dir_all(programs_dir.join("Microsoft VS Code")).unwrap();
        let start_menu = dir.path().join("StartMenu/Programs");
        write_bytes(&start_menu.join("Discord.lnk"), 32);

        let hints =
            platforms::collect_windows_installed_hints_from_dirs(&[programs_dir], &[start_menu]);
        assert!(hints.iter().any(|h| h == "microsoft vs code"));
        assert!(hints.iter().any(|h| h == "discord"));

        // 3. Empty hints must skip orphaned AppData emission; populated hints protect matching apps
        let mut win_roots = PlatformRoots::for_sandbox(Platform::Windows, dir.path());
        let local = win_roots.local_app_data.as_ref().unwrap().clone();
        write_bytes(&local.join("Discord/cache.bin"), 2048);
        write_bytes(&local.join("LegacyOrphan/old.bin"), 2048);
        set_mtime_days_ago(&local.join("Discord/cache.bin"), 45);
        set_mtime_days_ago(&local.join("Discord"), 45);
        set_mtime_days_ago(&local.join("LegacyOrphan/old.bin"), 45);
        set_mtime_days_ago(&local.join("LegacyOrphan"), 45);

        let empty_hint_items = discover_platform_items(&win_roots, &cfg, &cancel);
        assert!(!empty_hint_items
            .iter()
            .any(|i| i.rule_id == "win.orphaned.appdata"));

        win_roots.installed_apps_hints = hints;
        let with_hint_items = discover_platform_items(&win_roots, &cfg, &cancel);
        assert!(!with_hint_items
            .iter()
            .any(|i| i.rule_id == "win.orphaned.appdata" && i.name.contains("Discord")));
        assert!(with_hint_items
            .iter()
            .any(|i| i.rule_id == "win.orphaned.appdata" && i.name.contains("LegacyOrphan")));
    }

    #[test]
    fn target_drive_selection_isolates_selected_disk_and_discovers_drive_caches() {
        assert!(safety::path_matches_target_drives(
            Path::new(r"E:\Projects\demo\target"),
            &[r"E:\".to_string()]
        ));
        assert!(!safety::path_matches_target_drives(
            Path::new(r"C:\Users\user\AppData\Local\Temp"),
            &[r"E:\".to_string()]
        ));
        assert!(safety::path_matches_target_drives(
            Path::new(r"C:\Users\user\AppData\Local\Temp"),
            &[]
        ));

        let dir = TempDir::new().unwrap();
        let disk_c = dir.path().join("DiskC");
        let disk_e = dir.path().join("DiskE");
        let roots = PlatformRoots::for_sandbox(Platform::Windows, &disk_c);
        let local_c = roots.local_app_data.as_ref().unwrap();
        write_bytes(&local_c.join("Temp/c_temp.bin"), 1024);

        // Populate DiskE with a drive-level Temp directory and a dormant Rust project
        write_bytes(&disk_e.join("Temp/e_temp.bin"), 4096);
        write_bytes(&disk_e.join("Work/alpha-engine/Cargo.toml"), 64);
        write_bytes(&disk_e.join("Work/alpha-engine/src/lib.rs"), 128);
        write_bytes(
            &disk_e.join("Work/alpha-engine/target/debug/lib.rlib"),
            8192,
        );
        set_mtime_days_ago(&disk_e.join("Work/alpha-engine/Cargo.toml"), 30);
        set_mtime_days_ago(&disk_e.join("Work/alpha-engine/src/lib.rs"), 30);
        set_mtime_days_ago(&disk_e.join("Work/alpha-engine/target"), 30);

        let cfg = AppConfig {
            dormancy_days: 14,
            workspace_roots: vec![],
            protected_whitelist: vec![],
            include_orphaned_apps: false,
            include_ai_models: true,
            scan_profile: ScanProfile::DeepWorkspace,
        };
        let cancel = AtomicBool::new(false);

        let disk_e_str = vec![disk_e.to_string_lossy().to_string()];
        let summary_e = run_scan_with_roots_and_drives(
            &roots,
            ScanProfile::DeepWorkspace,
            &cfg,
            &disk_e_str,
            &cancel,
            |_| {},
        );
        assert!(summary_e.items.iter().all(|i| i.path.starts_with(&disk_e)));
        assert!(summary_e.items.iter().any(|i| i.rule_id == "win.temp"));
        assert!(summary_e
            .items
            .iter()
            .any(|i| i.rule_id == "dev.rust.target" && i.name.contains("alpha-engine")));

        let disk_c_str = vec![disk_c.to_string_lossy().to_string()];
        let summary_c = run_scan_with_roots_and_drives(
            &roots,
            ScanProfile::QuickSystem,
            &cfg,
            &disk_c_str,
            &cancel,
            |_| {},
        );
        assert!(summary_c.items.iter().all(|i| i.path.starts_with(&disk_c)));
        assert!(!summary_c.items.is_empty());
    }

    #[test]
    fn workspace_scan_for_drives_filters_by_target_drives() {
        let dir = TempDir::new().unwrap();
        let disk_a = dir.path().join("DiskA");
        let disk_b = dir.path().join("DiskB");

        write_bytes(&disk_a.join("proj-a/Cargo.toml"), 64);
        write_bytes(&disk_a.join("proj-a/target/debug/a.rlib"), 4096);
        write_bytes(&disk_b.join("proj-b/Cargo.toml"), 64);
        write_bytes(&disk_b.join("proj-b/target/debug/b.rlib"), 4096);

        let cfg = AppConfig {
            dormancy_days: 14,
            workspace_roots: vec![disk_a.clone(), disk_b.clone()],
            protected_whitelist: vec![],
            include_orphaned_apps: false,
            include_ai_models: false,
            scan_profile: ScanProfile::DeepWorkspace,
        };
        let cancel = AtomicBool::new(false);

        let all = run_workspace_scan_for_drives(&cfg, &[], &cancel, |_| {});
        assert!(all.items.iter().any(|i| i.name.contains("proj-a")));
        assert!(all.items.iter().any(|i| i.name.contains("proj-b")));

        let only_b = run_workspace_scan_for_drives(
            &cfg,
            &[disk_b.to_string_lossy().to_string()],
            &cancel,
            |_| {},
        );
        assert!(!only_b.items.is_empty());
        assert!(only_b.items.iter().all(|i| i.path.starts_with(&disk_b)));
        assert!(!only_b.items.iter().any(|i| i.name.contains("proj-a")));

        let non_matching =
            run_workspace_scan_for_drives(&cfg, &[r"Z:\".to_string()], &cancel, |_| {});
        assert!(non_matching.items.is_empty());
    }
}
