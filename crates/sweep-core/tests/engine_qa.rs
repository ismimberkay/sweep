use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use sweep_core::cleaner::{build_dry_run, execute_clean, lifetime_reclaimed_bytes, load_history};
use sweep_core::dev_ai::{
    discover_ai_models, discover_package_stores, discover_workspace_artifacts,
};
use sweep_core::git_guard::inspect_project;
use sweep_core::models::{
    AppConfig, CleanCategory, CleanMode, GitStatus, Platform, RiskTier, ScanItem, ScanProfile,
    SweepError,
};
use sweep_core::platforms::{discover_platform_items, PlatformRoots};
use sweep_core::safety::{
    is_cloud_synced_path, is_protected_path, is_symlink_or_junction, measure_path,
};
use sweep_core::{load_settings, run_scan_with_roots, save_settings};
use tempfile::TempDir;

fn write_bytes(path: &Path, size: usize) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, vec![b'a'; size]).unwrap();
}

fn make_scan_item(id: &str, path: PathBuf, size_bytes: u64, risk_tier: RiskTier) -> ScanItem {
    ScanItem {
        id: id.to_string(),
        name: id.to_string(),
        path,
        category: CleanCategory::SystemTemp,
        risk_tier,
        size_bytes,
        file_count: 1,
        modified_days_ago: 20,
        git_status: GitStatus::NotRepo,
        platform: Platform::current(),
        default_selected: risk_tier == RiskTier::Safe,
        reason: "qa test".to_string(),
        rule_id: "qa.test".to_string(),
    }
}

// ============================================================================
// 1. Windows Discovery & Safety Rules (TempDir sandbox)
// ============================================================================

#[test]
fn windows_discovers_temp_wer_all_shaders_and_chromium_caches() {
    let dir = TempDir::new().unwrap();
    let roots = PlatformRoots::for_sandbox(Platform::Windows, dir.path());
    let local = roots.local_app_data.as_ref().unwrap();

    write_bytes(&local.join("Temp/build_tmp.dat"), 1024);
    write_bytes(
        &local.join("Microsoft/Windows/WER/ReportArchive/r1.wer"),
        512,
    );
    write_bytes(&local.join("Microsoft/Windows/WER/ReportQueue/r2.wer"), 512);
    write_bytes(&local.join("CrashDumps/app.dmp"), 2048);

    write_bytes(&local.join("D3DSCache/s1.bin"), 1024);
    write_bytes(&local.join("NVIDIA/DXCache/s2.bin"), 1024);
    write_bytes(&local.join("NVIDIA/GLCache/s3.bin"), 1024);
    write_bytes(&local.join("AMD/DxCache/s4.bin"), 1024);
    write_bytes(&local.join("Intel/ShaderCache/s5.bin"), 1024);

    for rel in [
        "Google/Chrome/User Data/Default/Cache/data_0",
        "Google/Chrome/User Data/Profile 1/Code Cache/js.bin",
        "Microsoft/Edge/User Data/Default/GPUCache/data_0",
        "BraveSoftware/Brave-Browser/User Data/Default/DawnCache/data_0",
        "Microsoft/EdgeWebView/User Data/Default/ShaderCache/data_0",
    ] {
        write_bytes(&local.join(rel), 1024);
    }

    let cfg = AppConfig {
        include_orphaned_apps: false,
        ..AppConfig::default()
    };
    let cancel = AtomicBool::new(false);
    let items = discover_platform_items(&roots, &cfg, &cancel);

    for expected_rule in [
        "win.temp",
        "win.wer.archive",
        "win.wer.queue",
        "win.crashdumps",
        "win.shader.d3d",
        "win.shader.nvdx",
        "win.shader.nvgl",
        "win.shader.amd",
        "win.shader.intel",
    ] {
        assert!(
            items.iter().any(|i| i.rule_id == expected_rule),
            "missing expected Windows rule: {expected_rule}"
        );
    }

    let browser_items: Vec<_> = items
        .iter()
        .filter(|i| i.rule_id == "win.browser.cache")
        .collect();
    assert_eq!(browser_items.len(), 5);
}

#[test]
fn windows_never_returns_cookies_logins_bookmarks_history_or_storage() {
    let dir = TempDir::new().unwrap();
    let roots = PlatformRoots::for_sandbox(Platform::Windows, dir.path());
    let local = roots.local_app_data.as_ref().unwrap();

    write_bytes(
        &local.join("Google/Chrome/User Data/Default/Cache/c.bin"),
        1024,
    );
    for sensitive in [
        "Google/Chrome/User Data/Default/Cookies",
        "Google/Chrome/User Data/Default/Login Data",
        "Google/Chrome/User Data/Default/Login Data For Account",
        "Google/Chrome/User Data/Default/Bookmarks",
        "Google/Chrome/User Data/Default/History",
        "Google/Chrome/User Data/Default/Web Data",
        "Google/Chrome/User Data/Default/Local Storage/leveldb/0001.ldb",
        "Google/Chrome/User Data/Default/IndexedDB/db/0001.log",
        "Microsoft/Edge/User Data/Default/Cookies",
        "BraveSoftware/Brave-Browser/User Data/Default/Bookmarks",
    ] {
        write_bytes(&local.join(sensitive), 512);
    }

    let cfg = AppConfig {
        include_orphaned_apps: false,
        ..AppConfig::default()
    };
    let cancel = AtomicBool::new(false);
    let items = discover_platform_items(&roots, &cfg, &cancel);

    assert_eq!(items.len(), 1);
    assert!(items[0].path.ends_with("Cache"));
    for forbidden in [
        "Cookies",
        "Login Data",
        "Bookmarks",
        "History",
        "Web Data",
        "Local Storage",
        "IndexedDB",
    ] {
        assert!(
            !items
                .iter()
                .any(|i| i.path.to_string_lossy().contains(forbidden)),
            "sensitive browser artifact leaked: {forbidden}"
        );
    }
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
fn windows_orphaned_appdata_respects_flag_and_allowlist() {
    let dir = TempDir::new().unwrap();
    let mut roots = PlatformRoots::for_sandbox(Platform::Windows, dir.path());
    let local = roots.local_app_data.as_ref().unwrap().clone();

    write_bytes(&local.join("OldUninstalledApp/cache.dat"), 2048);
    write_bytes(&local.join("Microsoft/Edge/keep.dat"), 2048);
    write_bytes(&local.join("Sweep/sessions.json"), 512);
    set_mtime_days_ago(&local.join("OldUninstalledApp/cache.dat"), 45);
    set_mtime_days_ago(&local.join("OldUninstalledApp"), 45);

    let cancel = AtomicBool::new(false);
    let on_cfg = AppConfig {
        include_orphaned_apps: true,
        ..AppConfig::default()
    };
    // Empty installed_apps_hints must suppress orphaned AppData emission
    let items_empty_hints = discover_platform_items(&roots, &on_cfg, &cancel);
    assert!(!items_empty_hints
        .iter()
        .any(|i| i.category == CleanCategory::OrphanedApp));

    roots.installed_apps_hints = vec!["microsoft edge".to_string()];

    let off_cfg = AppConfig {
        include_orphaned_apps: false,
        ..AppConfig::default()
    };
    let items_off = discover_platform_items(&roots, &off_cfg, &cancel);
    assert!(!items_off
        .iter()
        .any(|i| i.category == CleanCategory::OrphanedApp));

    let items_on = discover_platform_items(&roots, &on_cfg, &cancel);
    let orphans: Vec<_> = items_on
        .iter()
        .filter(|i| i.category == CleanCategory::OrphanedApp)
        .collect();
    assert_eq!(orphans.len(), 1);
    assert!(orphans[0].name.contains("OldUninstalledApp"));
    assert!(!orphans[0].default_selected);
    assert_eq!(orphans[0].risk_tier, RiskTier::ReviewRecommended);
}

// ============================================================================
// 2. macOS Discovery & Safety Rules (TempDir sandbox)
// ============================================================================

#[test]
fn macos_discovers_caches_logs_xcode_homebrew_ds_store_and_protects_apple_stores() {
    let dir = TempDir::new().unwrap();
    let roots = PlatformRoots::for_sandbox(Platform::Macos, dir.path());
    let lib = roots.library_dir.as_ref().unwrap();

    // Safe caches & package managers
    write_bytes(&lib.join("Caches/com.spotify.client/data.bin"), 4096);
    write_bytes(&lib.join("Caches/Homebrew/bottle.tar.gz"), 8192);
    write_bytes(&lib.join("Caches/CocoaPods/pods.tar"), 2048);
    write_bytes(&lib.join("Caches/org.swift.swiftpm/repo.pack"), 2048);

    // Protected Apple/iCloud/Keychain dirs that MUST NEVER be returned
    write_bytes(&lib.join("Caches/com.apple.Safari/cache.db"), 4096);
    write_bytes(&lib.join("Caches/CloudKit/cloud.db"), 4096);
    write_bytes(&lib.join("Caches/com.apple.keychain/kc.db"), 4096);
    write_bytes(&lib.join("Keychains/login.keychain-db"), 4096);
    write_bytes(
        &lib.join("Mobile Documents/com~apple~CloudDocs/notes.txt"),
        4096,
    );

    // Logs & Xcode
    write_bytes(&lib.join("Logs/DiagnosticReports/app.ips"), 1024);
    write_bytes(&lib.join("Developer/Xcode/DerivedData/Proj/a.o"), 16384);
    write_bytes(&lib.join("Developer/CoreSimulator/Caches/dyld.bin"), 4096);

    // Workspace .DS_Store
    let ws = dir.path().join("Projects");
    write_bytes(&ws.join("app/.DS_Store"), 128);

    let cfg = AppConfig {
        workspace_roots: vec![ws],
        include_orphaned_apps: false,
        ..AppConfig::default()
    };
    let cancel = AtomicBool::new(false);
    let items = discover_platform_items(&roots, &cfg, &cancel);

    assert!(items
        .iter()
        .any(|i| i.rule_id == "mac.library.cache" && i.name.contains("com.spotify.client")));
    assert!(items.iter().any(|i| i.rule_id == "mac.pkg.homebrew"));
    assert!(items.iter().any(|i| i.rule_id == "mac.pkg.cocoapods"));
    assert!(items.iter().any(|i| i.rule_id == "mac.pkg.swiftpm"));
    assert!(items.iter().any(|i| i.rule_id == "mac.logs.diagnostic"));
    assert!(items.iter().any(|i| i.rule_id == "mac.xcode.coresim"));
    assert!(items.iter().any(|i| i.rule_id == "mac.ds_store"));

    let xcode = items
        .iter()
        .find(|i| i.rule_id == "mac.xcode.deriveddata")
        .unwrap();
    assert_eq!(xcode.risk_tier, RiskTier::ReviewRecommended);
    assert!(!xcode.default_selected);

    for forbidden in [
        "com.apple.",
        "CloudKit",
        "Keychains",
        "Mobile Documents",
        "keychain",
    ] {
        assert!(
            !items.iter().any(|i| i
                .path
                .to_string_lossy()
                .to_lowercase()
                .contains(&forbidden.to_lowercase())),
            "protected macOS store leaked: {forbidden}"
        );
    }
}

#[test]
fn macos_ds_store_respects_protected_whitelist() {
    let dir = TempDir::new().unwrap();
    let roots = PlatformRoots::for_sandbox(Platform::Macos, dir.path());
    let ws = dir.path().join("Projects");
    let protected = ws.join("vault");
    write_bytes(&protected.join(".DS_Store"), 256);
    write_bytes(&ws.join("scratch/.DS_Store"), 256);

    let cfg = AppConfig {
        workspace_roots: vec![ws],
        protected_whitelist: vec![protected],
        include_orphaned_apps: false,
        ..AppConfig::default()
    };
    let cancel = AtomicBool::new(false);
    let items = discover_platform_items(&roots, &cfg, &cancel);

    assert!(items
        .iter()
        .any(|i| i.path.to_string_lossy().contains("scratch")));
    assert!(!items
        .iter()
        .any(|i| i.path.to_string_lossy().contains("vault")));
}

// ============================================================================
// 3. Linux Discovery & Safety Rules (TempDir sandbox)
// ============================================================================

#[test]
fn linux_discovers_xdg_mesa_flatpak_pip_browsers_and_protects_ssh_gnupg_config() {
    let dir = TempDir::new().unwrap();
    let roots = PlatformRoots::for_sandbox(Platform::Linux, dir.path());
    let cache = roots.xdg_cache_home.as_ref().unwrap();

    write_bytes(&cache.join("thumbnails/large/thumb.png"), 1024);
    write_bytes(&cache.join("mesa_shader_cache/idx"), 2048);
    write_bytes(&cache.join("radv_builtin_shaders/s.bin"), 2048);
    write_bytes(&cache.join("nvidia/GLCache/nv.bin"), 2048);
    write_bytes(&cache.join("pip/http/wheel.whl"), 2048);
    write_bytes(&cache.join("yay/pkg/src.zst"), 2048);
    write_bytes(&cache.join("paru/pkg/src.zst"), 2048);
    write_bytes(&cache.join("google-chrome/Default/Cache/data_0"), 2048);
    write_bytes(&cache.join("chromium/Default/Code Cache/js"), 1024);
    write_bytes(
        &cache.join("mozilla/firefox/abc.default-release/cache2/entries/1"),
        2048,
    );
    write_bytes(
        &roots
            .flatpak_app_dir
            .as_ref()
            .unwrap()
            .join("com.obsproject.Studio/cache/tmp"),
        1024,
    );
    write_bytes(
        &roots
            .local_share_dir
            .as_ref()
            .unwrap()
            .join("systemd/coredump/core.1.lz4"),
        1024,
    );

    // Sensitive Linux directories & files MUST NEVER be returned
    write_bytes(&dir.path().join(".ssh/id_ed25519"), 256);
    write_bytes(&dir.path().join(".gnupg/secring.gpg"), 256);
    write_bytes(&dir.path().join(".config/autostart/app.desktop"), 256);
    write_bytes(&cache.join("google-chrome/Default/Cookies"), 256);
    write_bytes(
        &cache.join("mozilla/firefox/abc.default-release/places.sqlite"),
        256,
    );

    let cfg = AppConfig::default();
    let cancel = AtomicBool::new(false);
    let items = discover_platform_items(&roots, &cfg, &cancel);

    for expected_rule in [
        "linux.xdg.thumbnails",
        "linux.shader.mesa",
        "linux.shader.radv",
        "linux.shader.nvidia",
        "linux.pkg.pip",
        "linux.pkg.yay",
        "linux.pkg.paru",
        "linux.browser.cache",
        "linux.flatpak.cache",
        "linux.coredumps",
    ] {
        assert!(
            items.iter().any(|i| i.rule_id == expected_rule),
            "missing Linux rule: {expected_rule}"
        );
    }

    for forbidden in [".ssh", ".gnupg", ".config", "Cookies", "places.sqlite"] {
        assert!(
            !items
                .iter()
                .any(|i| i.path.to_string_lossy().contains(forbidden)),
            "sensitive Linux artifact leaked: {forbidden}"
        );
    }
}

// ============================================================================
// 4. Dev & AI Scanner Tests
// ============================================================================

#[test]
fn dev_scanner_bin_obj_requires_csproj_or_fsproj_and_target_requires_cargo() {
    let dir = TempDir::new().unwrap();
    let ws = dir.path().join("workspace");

    // Plain directories that happen to share artifact names without project manifests
    write_bytes(&ws.join("usr-scripts/bin/deploy.sh"), 1024);
    write_bytes(&ws.join("random-assets/obj/mesh.obj"), 1024);
    write_bytes(&ws.join("non-rust/target/readme.txt"), 1024);
    write_bytes(&ws.join("non-node/node_modules/data.txt"), 1024);

    // Valid .csproj & .fsproj projects
    write_bytes(&ws.join("dotnet-cs/App.csproj"), 64);
    write_bytes(&ws.join("dotnet-cs/bin/Debug/app.dll"), 2048);
    write_bytes(&ws.join("dotnet-cs/obj/Debug/app.pdb"), 1024);

    write_bytes(&ws.join("dotnet-fs/Lib.fsproj"), 64);
    write_bytes(&ws.join("dotnet-fs/bin/Release/lib.dll"), 2048);

    let cfg = AppConfig {
        workspace_roots: vec![ws],
        dormancy_days: 0,
        ..AppConfig::default()
    };
    let cancel = AtomicBool::new(false);
    let items = discover_workspace_artifacts(&cfg, Platform::Linux, &cancel);

    assert!(!items
        .iter()
        .any(|i| i.path.to_string_lossy().contains("usr-scripts")));
    assert!(!items
        .iter()
        .any(|i| i.path.to_string_lossy().contains("random-assets")));
    assert!(!items
        .iter()
        .any(|i| i.path.to_string_lossy().contains("non-rust")));
    assert!(!items
        .iter()
        .any(|i| i.path.to_string_lossy().contains("non-node")));

    assert_eq!(
        items
            .iter()
            .filter(|i| i.rule_id == "dev.dotnet.bin")
            .count(),
        2
    );
    assert_eq!(
        items
            .iter()
            .filter(|i| i.rule_id == "dev.dotnet.obj")
            .count(),
        1
    );
}

#[test]
fn dev_scanner_discovers_next_dist_turbo_venv_pycache_pytest_gradle() {
    let dir = TempDir::new().unwrap();
    let ws = dir.path().join("workspace");

    write_bytes(&ws.join("web/package.json"), 32);
    write_bytes(&ws.join("web/.next/cache/chunk.js"), 1024);
    write_bytes(&ws.join("web/dist/bundle.js"), 1024);
    write_bytes(&ws.join("web/.turbo/cache.json"), 512);

    write_bytes(&ws.join("py/.venv/lib/site.py"), 1024);
    write_bytes(&ws.join("py/__pycache__/mod.pyc"), 512);
    write_bytes(&ws.join("py/.pytest_cache/v/state"), 256);

    write_bytes(&ws.join("android/.gradle/8.0/gc.properties"), 512);

    let cfg = AppConfig {
        workspace_roots: vec![ws],
        dormancy_days: 0,
        ..AppConfig::default()
    };
    let cancel = AtomicBool::new(false);
    let items = discover_workspace_artifacts(&cfg, Platform::Windows, &cancel);

    for rule_id in [
        "dev.node.next",
        "dev.build.dist",
        "dev.node.turbo",
        "dev.python.venv",
        "dev.python.pycache",
        "dev.python.pytest",
        "dev.java.gradle",
    ] {
        assert!(
            items.iter().any(|i| i.rule_id == rule_id),
            "missing dev rule: {rule_id}"
        );
    }
}

#[test]
fn git_guard_distinguishes_active_dormant_clean_and_all_dirty_markers() {
    let dir = TempDir::new().unwrap();

    // Active repo (< dormancy_days)
    let active = dir.path().join("active-repo");
    write_bytes(&active.join("Cargo.toml"), 32);
    write_bytes(&active.join(".git/HEAD"), 24);
    let (status, _) = inspect_project(&active, 14);
    assert_eq!(status, GitStatus::Active);

    // Dormant clean repo (dormancy_days = 0 => modified_days_ago >= 0)
    let (dormant_status, _) = inspect_project(&active, 0);
    assert_eq!(dormant_status, GitStatus::DormantClean);

    // Every dirty git marker forces DirtyGit regardless of dormancy
    for marker in [
        "index.lock",
        "MERGE_HEAD",
        "REBASE_HEAD",
        "CHERRY_PICK_HEAD",
        "BISECT_LOG",
        "SWEEP_DIRTY",
    ] {
        let dirty = dir.path().join(format!("dirty-{marker}"));
        write_bytes(&dirty.join(".git/HEAD"), 24);
        write_bytes(&dirty.join(format!(".git/{marker}")), 8);
        let (st, _) = inspect_project(&dirty, 0);
        assert_eq!(
            st,
            GitStatus::DirtyGit,
            "marker {marker} failed to trigger DirtyGit"
        );
    }
}

#[test]
fn dev_scanner_dormant_clean_is_safe_selected_while_active_and_dirty_are_unchecked() {
    let dir = TempDir::new().unwrap();
    let ws = dir.path().join("workspace");

    let clean_proj = ws.join("clean-crate");
    write_bytes(&clean_proj.join("Cargo.toml"), 32);
    write_bytes(&clean_proj.join(".git/HEAD"), 24);
    write_bytes(&clean_proj.join("target/debug/app"), 2048);

    let dirty_proj = ws.join("dirty-crate");
    write_bytes(&dirty_proj.join("Cargo.toml"), 32);
    write_bytes(&dirty_proj.join(".git/REBASE_HEAD"), 16);
    write_bytes(&dirty_proj.join("target/debug/app"), 2048);

    // With dormancy_days = 0, clean_proj is DormantClean (Safe + default_selected),
    // whereas dirty_proj is still DirtyGit (ReviewRecommended + NOT default_selected).
    let cfg_dormant = AppConfig {
        workspace_roots: vec![ws.clone()],
        dormancy_days: 0,
        ..AppConfig::default()
    };
    let cancel = AtomicBool::new(false);
    let items_dormant = discover_workspace_artifacts(&cfg_dormant, Platform::Linux, &cancel);

    let clean_item = items_dormant
        .iter()
        .find(|i| i.name.contains("clean-crate"))
        .unwrap();
    assert_eq!(clean_item.git_status, GitStatus::DormantClean);
    assert_eq!(clean_item.risk_tier, RiskTier::Safe);
    assert!(clean_item.default_selected);

    let dirty_item = items_dormant
        .iter()
        .find(|i| i.name.contains("dirty-crate"))
        .unwrap();
    assert_eq!(dirty_item.git_status, GitStatus::DirtyGit);
    assert_eq!(dirty_item.risk_tier, RiskTier::ReviewRecommended);
    assert!(!dirty_item.default_selected);

    // With dormancy_days = 14, clean_proj becomes Active and default_selected == false
    let cfg_active = AppConfig {
        workspace_roots: vec![ws],
        dormancy_days: 14,
        ..AppConfig::default()
    };
    let items_active = discover_workspace_artifacts(&cfg_active, Platform::Linux, &cancel);
    let active_item = items_active
        .iter()
        .find(|i| i.name.contains("clean-crate"))
        .unwrap();
    assert_eq!(active_item.git_status, GitStatus::Active);
    assert!(!active_item.default_selected);
}

#[test]
fn ai_models_are_large_asset_never_auto_selected_and_respect_toggle() {
    let dir = TempDir::new().unwrap();
    let roots = PlatformRoots::for_sandbox(Platform::Linux, dir.path());

    // LM Studio always resolves from roots.home_dir
    write_bytes(
        &dir.path()
            .join(".lmstudio/models/lmstudio-community/model.gguf"),
        16384,
    );
    write_bytes(
        &dir.path()
            .join(".cache/lm-studio/models/mlx-community/weights.safetensors"),
        8192,
    );

    if std::env::var_os("HF_HOME").is_none() {
        write_bytes(
            &dir.path()
                .join(".cache/huggingface/hub/models--meta--Llama-3/snapshots/1/model.bin"),
            16384,
        );
    }
    if std::env::var_os("OLLAMA_MODELS").is_none() {
        write_bytes(&dir.path().join(".ollama/models/blobs/sha256-abc"), 8192);
    }

    let cancel = AtomicBool::new(false);
    let disabled_cfg = AppConfig {
        include_ai_models: false,
        ..AppConfig::default()
    };
    assert!(discover_ai_models(&roots, &disabled_cfg, &cancel).is_empty());

    let enabled_cfg = AppConfig {
        include_ai_models: true,
        ..AppConfig::default()
    };
    let items = discover_ai_models(&roots, &enabled_cfg, &cancel);
    assert!(items.len() >= 2);
    for item in &items {
        assert_eq!(item.category, CleanCategory::AiModel);
        assert_eq!(item.risk_tier, RiskTier::LargeAsset);
        assert!(!item.default_selected);
    }
}

#[test]
fn package_stores_mark_pnpm_review_recommended_and_npm_pip_uv_safe() {
    let dir = TempDir::new().unwrap();
    let roots = PlatformRoots::for_sandbox(Platform::Windows, dir.path());
    let local = roots.local_app_data.as_ref().unwrap();

    write_bytes(&local.join("npm-cache/pkg.tgz"), 1024);
    write_bytes(&local.join("pnpm/store/v3/files/00/abc"), 2048);
    write_bytes(&local.join("pip/cache/http/a"), 1024);
    write_bytes(&local.join("uv/cache/archive.whl"), 1024);

    let cfg = AppConfig::default();
    let cancel = AtomicBool::new(false);
    let items = discover_package_stores(&roots, &cfg, &cancel);

    let pnpm = items
        .iter()
        .find(|i| i.rule_id == "store.pnpm.store")
        .unwrap();
    assert_eq!(pnpm.risk_tier, RiskTier::ReviewRecommended);
    assert!(!pnpm.default_selected);

    for safe_rule in ["store.npm.cache", "store.pip.cache", "store.uv.cache"] {
        let item = items.iter().find(|i| i.rule_id == safe_rule).unwrap();
        assert_eq!(item.risk_tier, RiskTier::Safe);
        assert!(item.default_selected);
    }
}

// ============================================================================
// 5. Security Bounds, Blocklist, Whitelist & Cleaner Guards
// ============================================================================

#[test]
fn safety_hard_blocklist_protects_all_os_roots_and_credential_files() {
    let empty: Vec<PathBuf> = vec![];
    for protected in [
        "/",
        "/System",
        "/Library",
        "/Library/Keychains",
        "/Applications",
        "/usr",
        "/bin",
        "/etc",
        "/var",
        "C:\\",
        "D:\\",
        "C:\\Windows",
        "C:\\Program Files",
        "C:\\Program Files (x86)",
        "C:\\ProgramData",
        "C:\\Users",
        "/home/user/.ssh/id_rsa",
        "/home/user/.gnupg/pubring.kbx",
        "/home/user/.aws/credentials",
        "/home/user/.kube/config",
        "/repo/.git/HEAD",
        "/Users/u/Library/Keychains/login.keychain-db",
        "/Users/u/AppData/Roaming/Mozilla/Firefox/Profiles/p/key4.db",
        "/Users/u/AppData/Roaming/Mozilla/Firefox/Profiles/p/logins.json",
        "/Users/u/AppData/Local/Google/Chrome/User Data/Default/Login Data",
        "/Users/u/AppData/Local/Google/Chrome/User Data/Default/Bookmarks",
        "/Users/u/AppData/Local/Google/Chrome/User Data/Default/History",
        "/Users/u/AppData/Local/Google/Chrome/User Data/Default/IndexedDB",
    ] {
        assert!(
            is_protected_path(Path::new(protected), &empty),
            "expected path to be protected: {protected}"
        );
    }
}

#[test]
fn whitelist_protects_exact_descendant_and_ancestor_paths() {
    let dir = TempDir::new().unwrap();
    let wl = dir.path().join("keep/important");
    let whitelist = vec![wl.clone()];

    assert!(is_protected_path(&wl, &whitelist));
    assert!(is_protected_path(&wl.join("nested/cache"), &whitelist));
    assert!(is_protected_path(&dir.path().join("keep"), &whitelist));
    assert!(!is_protected_path(
        &dir.path().join("other/cache"),
        &whitelist
    ));
}

#[test]
fn cleaner_rejects_whitelisted_and_blocked_paths_even_if_passed_directly() {
    let dir = TempDir::new().unwrap();
    let whitelisted_file = dir.path().join("protected_cache/keep.bin");
    let normal_file = dir.path().join("temp/drop.bin");
    write_bytes(&whitelisted_file, 2048);
    write_bytes(&normal_file, 1024);

    let cfg = AppConfig {
        protected_whitelist: vec![whitelisted_file.parent().unwrap().to_path_buf()],
        ..AppConfig::default()
    };

    let items = vec![
        make_scan_item("wl", whitelisted_file.clone(), 2048, RiskTier::Safe),
        make_scan_item(
            "blocked",
            PathBuf::from("C:\\Windows\\Temp\\x.tmp"),
            512,
            RiskTier::Blocked,
        ),
        make_scan_item("ok", normal_file.clone(), 1024, RiskTier::Safe),
    ];
    let selected = vec!["wl".to_string(), "blocked".to_string(), "ok".to_string()];

    let dry_run = build_dry_run(&items, &selected, CleanMode::Permanent, &cfg);
    assert_eq!(dry_run.item_count, 1);
    assert_eq!(dry_run.total_bytes, 1024);
    assert_eq!(dry_run.blocked_skipped.len(), 2);

    let journal = dir.path().join("sessions.json");
    let receipt = execute_clean(
        &items,
        &selected,
        CleanMode::Permanent,
        Some("DELETE"),
        &cfg,
        &journal,
    )
    .unwrap();

    assert_eq!(receipt.cleaned_count, 1);
    assert_eq!(receipt.freed_bytes, dry_run.total_bytes);
    assert_eq!(receipt.skipped_items.len(), 2);
    assert!(whitelisted_file.exists());
    assert!(!normal_file.exists());
}

#[test]
fn cleaner_permanent_mode_accepts_turkish_sil_and_rejects_invalid_tokens() {
    let dir = TempDir::new().unwrap();
    let target = dir.path().join("cache/blob.bin");
    write_bytes(&target, 512);
    let journal = dir.path().join("sessions.json");
    let cfg = AppConfig::default();
    let items = vec![make_scan_item("1", target.clone(), 512, RiskTier::Safe)];
    let ids = vec!["1".to_string()];

    for bad_token in [None, Some(""), Some("delete"), Some("sil"), Some("CONFIRM")] {
        let err = execute_clean(
            &items,
            &ids,
            CleanMode::Permanent,
            bad_token,
            &cfg,
            &journal,
        )
        .unwrap_err();
        assert!(matches!(err, SweepError::ConfirmationRequired));
        assert!(target.exists());
    }

    let receipt = execute_clean(
        &items,
        &ids,
        CleanMode::Permanent,
        Some("SİL"),
        &cfg,
        &journal,
    )
    .unwrap();
    assert_eq!(receipt.cleaned_count, 1);
    assert_eq!(receipt.freed_bytes, 512);
    assert!(!target.exists());
}

#[test]
fn dry_run_byte_totals_match_simulated_cleanup_across_multiple_items() {
    let dir = TempDir::new().unwrap();
    let f1 = dir.path().join("a.bin");
    let f2 = dir.path().join("sub/b.bin");
    let f3 = dir.path().join("unselected.bin");
    write_bytes(&f1, 1234);
    write_bytes(&f2, 5678);
    write_bytes(&f3, 9999);

    let items = vec![
        make_scan_item("1", f1.clone(), 1234, RiskTier::Safe),
        make_scan_item("2", f2.clone(), 5678, RiskTier::Safe),
        make_scan_item("3", f3.clone(), 9999, RiskTier::Safe),
    ];
    let selected = vec!["1".to_string(), "2".to_string()];
    let cfg = AppConfig::default();

    let report = build_dry_run(&items, &selected, CleanMode::Permanent, &cfg);
    assert_eq!(report.item_count, 2);
    assert_eq!(report.total_bytes, 1234 + 5678);

    let journal = dir.path().join("sessions.json");
    let receipt = execute_clean(
        &items,
        &selected,
        CleanMode::Permanent,
        Some("DELETE"),
        &cfg,
        &journal,
    )
    .unwrap();

    assert_eq!(receipt.cleaned_count, report.item_count);
    assert_eq!(receipt.freed_bytes, report.total_bytes);
    assert!(!f1.exists());
    assert!(!f2.exists());
    assert!(f3.exists());
    assert_eq!(lifetime_reclaimed_bytes(&journal), 1234 + 5678);
}

#[test]
fn scan_cancellation_flag_stops_scan_and_marks_summary_cancelled() {
    let dir = TempDir::new().unwrap();
    let roots = PlatformRoots::for_sandbox(Platform::Windows, dir.path());
    write_bytes(
        &roots.local_app_data.as_ref().unwrap().join("Temp/a.tmp"),
        1024,
    );

    let cfg = AppConfig::default();
    let cancel = AtomicBool::new(true);
    let summary = run_scan_with_roots(&roots, ScanProfile::DeepWorkspace, &cfg, &cancel, |_| {});

    assert!(summary.cancelled);
    assert_eq!(summary.item_count, 0);
}

#[test]
fn settings_and_journal_roundtrip_and_corrupt_fallback() {
    let dir = TempDir::new().unwrap();
    let settings_path = dir.path().join("nested/settings.json");

    let cfg = AppConfig {
        dormancy_days: 30,
        workspace_roots: vec![dir.path().join("ws")],
        protected_whitelist: vec![dir.path().join("keep")],
        include_orphaned_apps: false,
        include_ai_models: false,
        scan_profile: ScanProfile::DeepWorkspace,
    };
    save_settings(&settings_path, &cfg).unwrap();

    let loaded = load_settings(&settings_path);
    assert_eq!(loaded.dormancy_days, 30);
    assert_eq!(loaded.workspace_roots, cfg.workspace_roots);
    assert_eq!(loaded.protected_whitelist, cfg.protected_whitelist);
    assert!(!loaded.include_orphaned_apps);
    assert!(!loaded.include_ai_models);

    // Corrupt settings & journal fall back safely without panicking
    fs::write(&settings_path, "{ not valid json").unwrap();
    let fallback = load_settings(&settings_path);
    assert_eq!(fallback.dormancy_days, 14);

    let bad_journal = dir.path().join("bad_sessions.json");
    fs::write(&bad_journal, "corrupt").unwrap();
    assert!(load_history(&bad_journal).is_empty());
    assert_eq!(lifetime_reclaimed_bytes(&bad_journal), 0);
}

#[test]
fn cloud_synced_detector_blocks_onedrive_gdrive_icloud_and_dropbox() {
    assert!(is_cloud_synced_path(Path::new(
        "C:\\Users\\a\\OneDrive\\Desktop"
    )));
    assert!(is_cloud_synced_path(Path::new(
        "G:\\My Drive\\projects\\demo"
    )));
    assert!(is_cloud_synced_path(Path::new(
        "/Users/a/Google Drive/work"
    )));
    assert!(is_cloud_synced_path(Path::new("/Users/a/Dropbox/code")));
    assert!(is_cloud_synced_path(Path::new(
        "/Users/a/Library/Mobile Documents/com~apple~CloudDocs/doc"
    )));
    assert!(!is_cloud_synced_path(Path::new("C:\\dev-local\\sweep")));
}

#[test]
fn measure_path_handles_single_files_and_ignores_missing() {
    let dir = TempDir::new().unwrap();
    let f = dir.path().join("single.bin");
    write_bytes(&f, 4096);
    let cancel = AtomicBool::new(false);

    let m = measure_path(&f, &cancel).unwrap();
    assert_eq!(m.size_bytes, 4096);
    assert_eq!(m.file_count, 1);
    assert!(!is_symlink_or_junction(&f));

    assert!(measure_path(&dir.path().join("missing.bin"), &cancel).is_none());
}

// ============================================================================
// 8. Expanded Rules: Rust Ecosystem, Multi-Language Stores, Project Artifacts,
//    Browsers/Electron, OS/GPU & Protected Section 6 Invariants
// ============================================================================

#[test]
fn rust_ecosystem_and_shared_cargo_target_discovery_protects_toolchains() {
    let dir = TempDir::new().unwrap();
    let roots = PlatformRoots::for_sandbox(Platform::Windows, dir.path());

    // Rust caches in sandbox CARGO_HOME / RUSTUP_HOME
    let cargo_home = dir.path().join(".cargo");
    write_bytes(&cargo_home.join("registry/cache/crate.crate"), 1024);
    write_bytes(&cargo_home.join("registry/src/serde/lib.rs"), 4096);
    write_bytes(&cargo_home.join("git/checkouts/dep/lib.rs"), 2048);
    write_bytes(&cargo_home.join("git/db/dep/pack"), 2048);

    let rustup_home = dir.path().join(".rustup");
    write_bytes(&rustup_home.join("downloads/rust-pkg.tar.xz"), 2048);
    write_bytes(&rustup_home.join("tmp/unpack.tmp"), 1024);
    // MUST NEVER be returned (Section 6 protected)
    write_bytes(&rustup_home.join("toolchains/stable/bin/rustc.exe"), 8192);

    // Shared cargo target-dir parsed from config.toml
    let shared_target = dir.path().join("shared-cargo-target");
    write_bytes(&shared_target.join("release/app.exe"), 4096);
    let escaped_target = shared_target.to_string_lossy().replace('\\', "\\\\");
    fs::write(
        cargo_home.join("config.toml"),
        format!("[build]\ntarget-dir = \"{escaped_target}\"\n"),
    )
    .unwrap();

    assert_eq!(
        sweep_core::dev_ai::parse_cargo_config_target_dir(
            "[build]\ntarget-dir = \"C:\\\\Users\\\\dev\\\\cargo-target\" # comment\n"
        )
        .as_deref(),
        Some(r"C:\Users\dev\cargo-target")
    );
    assert_eq!(
        sweep_core::dev_ai::parse_cargo_config_target_dir(
            "build.target-dir = 'D:\\cargo-target'\n"
        )
        .as_deref(),
        Some(r"D:\cargo-target")
    );

    let cfg = AppConfig::default();
    let cancel = AtomicBool::new(false);

    let shared_items = sweep_core::dev_ai::discover_shared_cargo_target_in(
        &cargo_home,
        dir.path(),
        None,
        &cfg,
        Platform::Windows,
        &cancel,
    );
    assert_eq!(shared_items.len(), 1);
    assert_eq!(shared_items[0].rule_id, "dev.rust.shared_target");
    assert_eq!(shared_items[0].category, CleanCategory::DevArtifact);
    assert_eq!(shared_items[0].risk_tier, RiskTier::ReviewRecommended);
    assert!(!shared_items[0].default_selected);

    // Only assert sandbox CARGO_HOME/RUSTUP_HOME when host env overrides are unset
    if std::env::var_os("CARGO_HOME").is_none() && std::env::var_os("RUSTUP_HOME").is_none() {
        let stores = discover_package_stores(&roots, &cfg, &cancel);
        for rule in [
            "store.cargo.registry",
            "store.cargo.registry_src",
            "store.cargo.git_checkouts",
            "store.cargo.git_db",
            "store.rustup.downloads",
            "store.rustup.tmp",
        ] {
            assert!(
                stores.iter().any(|i| i.rule_id == rule),
                "missing expected Rust store rule: {rule}"
            );
        }
        assert!(
            !stores
                .iter()
                .any(|i| i.path.to_string_lossy().contains("toolchains")),
            "rustup/toolchains MUST NEVER be discovered"
        );
    }
}

#[test]
fn language_and_package_stores_cover_js_python_java_dotnet_go_dart_php_ruby() {
    let dir = TempDir::new().unwrap();
    let roots = PlatformRoots::for_sandbox(Platform::Windows, dir.path());
    let local = roots.local_app_data.as_ref().unwrap();

    // JS / TS
    write_bytes(&local.join("Yarn/Cache/pkg.zip"), 1024);
    write_bytes(&dir.path().join(".bun/install/cache/pkg.tgz"), 1024);
    write_bytes(&local.join("deno/gen/mod.js"), 1024);
    write_bytes(&local.join("node-gyp/Cache/22.0.0/include.h"), 1024);
    write_bytes(&local.join("electron/Cache/electron.zip"), 1024);
    write_bytes(&local.join("electron-builder/Cache/nsis.7z"), 1024);
    write_bytes(&local.join("tauri/wix.zip"), 1024);
    write_bytes(&local.join("ms-playwright/chromium/chrome.exe"), 8192);
    write_bytes(&local.join("Cypress/Cache/13.0/cypress.bin"), 8192);
    // Python
    write_bytes(&local.join("pypoetry/Cache/artifacts/a.whl"), 1024);
    write_bytes(&dir.path().join(".conda/pkgs/numpy.conda"), 1024);
    write_bytes(&local.join("pre-commit/repo.db"), 1024);
    write_bytes(&local.join("ruff/cache/cache.bin"), 1024);
    // Java / .NET / Go / Dart / PHP / Ruby
    write_bytes(&dir.path().join(".gradle/caches/modules.bin"), 1024);
    write_bytes(&dir.path().join(".gradle/daemon/daemon.log"), 1024);
    write_bytes(&dir.path().join(".m2/repository/junit.jar"), 1024);
    write_bytes(&local.join("NuGet/v3-cache/index.dat"), 1024);
    write_bytes(&dir.path().join(".nuget/packages/pkg.nupkg"), 1024);
    write_bytes(&local.join("go-build/00/obj.a"), 1024);
    write_bytes(&dir.path().join("go/pkg/mod/cache/download/mod.zip"), 1024);
    write_bytes(&local.join("Pub/Cache/hosted/pkg.tar.gz"), 1024);
    write_bytes(&local.join("Composer/files/pkg.zip"), 1024);
    write_bytes(&dir.path().join(".bundle/cache/rails.gem"), 1024);

    let cfg = AppConfig::default();
    let cancel = AtomicBool::new(false);
    let items = discover_package_stores(&roots, &cfg, &cancel);

    for rule in [
        "store.yarn.cache",
        "store.bun.cache",
        "store.deno.cache",
        "store.node_gyp.cache",
        "store.electron.cache",
        "store.electron_builder.cache",
        "store.tauri.cache",
        "store.playwright.browsers",
        "store.cypress.cache",
        "store.poetry.cache",
        "store.conda.pkgs",
        "store.precommit.cache",
        "store.ruff.cache",
        "store.gradle.caches",
        "store.gradle.daemon",
        "store.maven.repo",
        "store.nuget.v3cache",
        "store.nuget.packages",
        "store.go.build",
        "store.dart.pub",
        "store.composer.cache",
        "store.bundler.cache",
    ] {
        assert!(
            items.iter().any(|i| i.rule_id == rule),
            "missing expected package store rule: {rule}"
        );
    }

    // Verify LargeAsset / Review tiers are NEVER auto-selected
    for guarded_rule in [
        "store.playwright.browsers",
        "store.cypress.cache",
        "store.maven.repo",
        "store.nuget.packages",
    ] {
        let item = items.iter().find(|i| i.rule_id == guarded_rule).unwrap();
        assert!(
            !item.default_selected,
            "{guarded_rule} must not be default_selected"
        );
    }
    assert_eq!(
        items
            .iter()
            .find(|i| i.rule_id == "store.playwright.browsers")
            .unwrap()
            .risk_tier,
        RiskTier::LargeAsset
    );
    assert_eq!(
        items
            .iter()
            .find(|i| i.rule_id == "store.cypress.cache")
            .unwrap()
            .risk_tier,
        RiskTier::LargeAsset
    );
}

#[test]
fn project_artifacts_enforce_strict_sibling_markers_and_discover_all_ecosystems() {
    let dir = TempDir::new().unwrap();
    let ws = dir.path().join("dev-local");

    // Web/JS project
    let web = ws.join("web-app");
    write_bytes(&web.join("package.json"), 16);
    for rel in [
        ".nuxt/a.js",
        ".svelte-kit/b.js",
        ".astro/c.js",
        ".vite/d.js",
        ".parcel-cache/e.bin",
        ".angular/cache/f.bin",
        "storybook-static/index.html",
        "coverage/lcov.info",
        "out/index.html",
    ] {
        write_bytes(&web.join(rel), 512);
    }

    // Python project
    let py = ws.join("py-app");
    for rel in [
        ".mypy_cache/a.json",
        ".ruff_cache/b.bin",
        ".tox/py313/lib",
        ".nox/lint/lib",
        "htmlcov/index.html",
    ] {
        write_bytes(&py.join(rel), 512);
    }

    // Gradle & Maven projects
    let gradle_proj = ws.join("kotlin-app");
    write_bytes(&gradle_proj.join("build.gradle.kts"), 32);
    write_bytes(&gradle_proj.join("build/classes/Main.class"), 512);

    let maven_proj = ws.join("java-app");
    write_bytes(&maven_proj.join("pom.xml"), 32);
    write_bytes(&maven_proj.join("target/app.jar"), 512);

    // CMake project
    let cpp_proj = ws.join("cpp-app");
    write_bytes(&cpp_proj.join("CMakeLists.txt"), 32);
    write_bytes(&cpp_proj.join("cmake-build-debug/app.obj"), 512);
    write_bytes(&cpp_proj.join("CMakeFiles/a.o"), 512);

    // Flutter/Dart project
    let flutter_proj = ws.join("flutter-app");
    write_bytes(&flutter_proj.join("pubspec.yaml"), 32);
    write_bytes(&flutter_proj.join(".dart_tool/package_config.json"), 512);
    write_bytes(&flutter_proj.join("build/app.apk"), 512);

    // Unrelated folders WITHOUT sibling markers MUST NOT match
    let unrelated = ws.join("random-notes");
    write_bytes(&unrelated.join("build/important.txt"), 512);
    write_bytes(&unrelated.join("target/important.txt"), 512);
    write_bytes(&unrelated.join("out/important.txt"), 512);
    write_bytes(&unrelated.join("cmake-build-foo/important.txt"), 512);
    write_bytes(&unrelated.join(".dart_tool/important.txt"), 512);

    let discovered_roots =
        sweep_core::models::discover_workspace_roots_in(&[dir.path().to_path_buf()]);
    assert_eq!(discovered_roots, vec![ws.clone()]);

    let cfg = AppConfig {
        workspace_roots: discovered_roots,
        ..AppConfig::default()
    };
    let cancel = AtomicBool::new(false);
    let items = discover_workspace_artifacts(&cfg, Platform::Windows, &cancel);

    for expected in [
        "dev.node.nuxt",
        "dev.node.sveltekit",
        "dev.node.astro",
        "dev.node.vite",
        "dev.node.parcel",
        "dev.node.angular",
        "dev.node.storybook",
        "dev.node.coverage",
        "dev.node.out",
        "dev.python.mypy",
        "dev.python.ruff",
        "dev.python.tox",
        "dev.python.nox",
        "dev.python.htmlcov",
        "dev.java.gradle_build",
        "dev.java.maven_target",
        "dev.cpp.cmake_build",
        "dev.cpp.cmake_files",
        "dev.dart.tool",
        "dev.flutter.build",
    ] {
        assert!(
            items.iter().any(|i| i.rule_id == expected),
            "missing expected dev artifact rule: {expected}"
        );
    }

    assert!(
        !items
            .iter()
            .any(|i| i.path.to_string_lossy().contains("random-notes")),
        "unmarked folders must never match project artifact rules"
    );
    let angular = items
        .iter()
        .find(|i| i.rule_id == "dev.node.angular")
        .unwrap();
    assert_eq!(angular.name, "web-app / .angular/cache");
}

#[test]
fn windows_expanded_browsers_electron_os_gpu_and_section6_exclusions() {
    let dir = TempDir::new().unwrap();
    let roots = PlatformRoots::for_sandbox(Platform::Windows, dir.path());
    let local = roots.local_app_data.as_ref().unwrap();
    let roaming = roots.roaming_app_data.as_ref().unwrap();
    let prog_data = roots.program_data.as_ref().unwrap();
    let win_dir = roots.windows_dir.as_ref().unwrap();

    // Expanded browsers (cache only)
    write_bytes(
        &local.join("Mozilla/Firefox/Profiles/abc.default/cache2/entry"),
        1024,
    );
    write_bytes(&local.join("Zen/Profiles/p1/cache2/entry"), 1024);
    write_bytes(&local.join("Floorp/Profiles/p1/cache2/entry"), 1024);
    write_bytes(&local.join("LibreWolf/Profiles/p1/cache2/entry"), 1024);
    write_bytes(
        &local.join("Opera Software/Opera Stable/Cache/data_0"),
        1024,
    );
    write_bytes(
        &local.join("Opera Software/Opera GX Stable/GPUCache/data_0"),
        1024,
    );
    write_bytes(
        &local.join("Vivaldi/User Data/Default/Code Cache/js.bin"),
        1024,
    );
    write_bytes(&local.join("Arc/User Data/Default/DawnCache/d.bin"), 1024);

    // Electron & IDE caches ONLY — sensitive storage MUST stay untouched
    write_bytes(&roaming.join("Code/CachedData/code.bin"), 2048);
    write_bytes(&roaming.join("Cursor/Cache/c.bin"), 1024);
    write_bytes(&roaming.join("Windsurf/GPUCache/g.bin"), 1024);
    write_bytes(&roaming.join("discord/Code Cache/d.bin"), 1024);
    write_bytes(&roaming.join("Slack/Cache/s.bin"), 1024);
    write_bytes(&roaming.join("Microsoft/Teams/DawnCache/t.bin"), 1024);
    write_bytes(&roaming.join("Notion/Cache/n.bin"), 1024);
    write_bytes(&roaming.join("obsidian/Cache/o.bin"), 1024);
    write_bytes(
        &roaming.join("discord/Local Storage/leveldb/token.ldb"),
        512,
    );
    write_bytes(&roaming.join("Code/IndexedDB/state.db"), 512);
    write_bytes(&roaming.join("Slack/Cookies"), 512);

    // Steam htmlcache ONLY (NOT game shader cache)
    write_bytes(&local.join("Steam/htmlcache/Cache/s.bin"), 1024);
    write_bytes(
        &roots
            .program_files_x86
            .as_ref()
            .unwrap()
            .join("Steam/steamapps/shadercache/12345/game.bin"),
        4096,
    );

    // Windows OS & GPU
    write_bytes(&local.join("NVIDIA Corporation/NV_Cache/n1.bin"), 1024);
    write_bytes(&prog_data.join("NVIDIA Corporation/NV_Cache/n2.bin"), 1024);
    write_bytes(&local.join("Microsoft/Windows/INetCache/IE/temp.tmp"), 1024);
    write_bytes(&win_dir.join("Temp/sys_temp_child.tmp"), 1024);

    // Section 6 strictly excluded paths MUST NEVER be discovered
    write_bytes(&win_dir.join("Prefetch/APP.PF"), 1024);
    write_bytes(&win_dir.join("Installer/pkg.msi"), 4096);
    write_bytes(&local.join("Package Cache/{guid}/setup.exe"), 4096);

    let cfg = AppConfig {
        include_orphaned_apps: false,
        ..AppConfig::default()
    };
    let cancel = AtomicBool::new(false);
    let items = discover_platform_items(&roots, &cfg, &cancel);

    for rule in [
        "win.browser.gecko_cache",
        "win.browser.cache",
        "win.app.electron_cache",
        "win.app.steam_htmlcache",
        "win.shader.nv_cache_local",
        "win.shader.nv_cache_programdata",
        "win.inetcache",
        "win.windows_temp",
    ] {
        assert!(
            items.iter().any(|i| i.rule_id == rule),
            "missing expected Windows rule: {rule}"
        );
    }

    for forbidden in [
        "Prefetch",
        "Installer",
        "Package Cache",
        "shadercache",
        "Local Storage",
        "IndexedDB",
        "Cookies",
    ] {
        assert!(
            !items
                .iter()
                .any(|i| i.path.to_string_lossy().contains(forbidden)),
            "protected path leaked into discovery: {forbidden}"
        );
    }

    // Verify container-root cleaning for Windows\Temp & ProgramData\NV_Cache cleans children
    // WITHOUT removing the container directories themselves!
    let win_temp_item = items
        .iter()
        .find(|i| i.rule_id == "win.windows_temp")
        .unwrap()
        .clone();
    let nv_pd_item = items
        .iter()
        .find(|i| i.rule_id == "win.shader.nv_cache_programdata")
        .unwrap()
        .clone();
    let journal = dir.path().join("sessions.json");
    let receipt = execute_clean(
        &[win_temp_item.clone(), nv_pd_item.clone()],
        &[win_temp_item.id.clone(), nv_pd_item.id.clone()],
        CleanMode::Permanent,
        Some("DELETE"),
        &cfg,
        &journal,
    )
    .unwrap();
    assert_eq!(receipt.cleaned_count, 2);
    assert!(
        win_dir.join("Temp").is_dir(),
        "Windows\\Temp container dir must stay intact"
    );
    assert!(!win_dir.join("Temp/sys_temp_child.tmp").exists());
    assert!(
        prog_data.join("NVIDIA Corporation/NV_Cache").is_dir(),
        "ProgramData NV_Cache container dir must stay intact"
    );
    assert!(!prog_data
        .join("NVIDIA Corporation/NV_Cache/n2.bin")
        .exists());
}

#[test]
fn macos_and_linux_expanded_xcode_browsers_and_electron_caches() {
    // macOS
    let mac_dir = TempDir::new().unwrap();
    let mac_roots = PlatformRoots::for_sandbox(Platform::Macos, mac_dir.path());
    let lib = mac_roots.library_dir.as_ref().unwrap();

    write_bytes(
        &lib.join("Developer/Xcode/iOS DeviceSupport/18.0/symbols"),
        4096,
    );
    write_bytes(
        &lib.join("Developer/Xcode/Archives/2026-01-01/App.xcarchive"),
        4096,
    );
    write_bytes(&lib.join("Caches/Firefox/Profiles/p1/cache2/entry"), 1024);
    write_bytes(
        &lib.join("Application Support/Vivaldi/Default/Cache/v.bin"),
        1024,
    );
    write_bytes(
        &lib.join("Application Support/Cursor/CachedData/c.bin"),
        1024,
    );
    write_bytes(
        &lib.join("Application Support/Cursor/Local Storage/s.ldb"),
        512,
    );
    write_bytes(
        &lib.join("Application Support/Steam/config/htmlcache/h.bin"),
        1024,
    );

    let cfg = AppConfig {
        include_orphaned_apps: false,
        ..AppConfig::default()
    };
    let cancel = AtomicBool::new(false);
    let mac_items = discover_platform_items(&mac_roots, &cfg, &cancel);

    for rule in [
        "mac.xcode.device_support",
        "mac.xcode.archives",
        "mac.browser.gecko_cache",
        "mac.browser.cache",
        "mac.app.electron_cache",
        "mac.app.steam_htmlcache",
    ] {
        assert!(
            mac_items.iter().any(|i| i.rule_id == rule),
            "missing expected macOS rule: {rule}"
        );
    }
    assert!(
        !mac_items
            .iter()
            .find(|i| i.rule_id == "mac.xcode.device_support")
            .unwrap()
            .default_selected
    );
    assert!(
        !mac_items
            .iter()
            .find(|i| i.rule_id == "mac.xcode.archives")
            .unwrap()
            .default_selected
    );
    assert!(!mac_items
        .iter()
        .any(|i| i.path.to_string_lossy().contains("Local Storage")));

    // Linux
    let lin_dir = TempDir::new().unwrap();
    let lin_roots = PlatformRoots::for_sandbox(Platform::Linux, lin_dir.path());
    let xdg_cfg = lin_roots.xdg_config_home.as_ref().unwrap();
    let local_share = lin_roots.local_share_dir.as_ref().unwrap();

    write_bytes(
        &xdg_cfg.join("BraveSoftware/Brave-Browser/Default/Cache/b.bin"),
        1024,
    );
    write_bytes(&xdg_cfg.join("vivaldi/Default/GPUCache/v.bin"), 1024);
    write_bytes(
        &xdg_cfg.join("microsoft-edge/Default/Code Cache/e.bin"),
        1024,
    );
    write_bytes(&xdg_cfg.join("Code/Cache/c.bin"), 1024);
    write_bytes(&xdg_cfg.join("discord/Local Storage/tok.ldb"), 512);
    write_bytes(&local_share.join("Steam/config/htmlcache/h.bin"), 1024);

    let lin_items = discover_platform_items(&lin_roots, &cfg, &cancel);
    assert!(lin_items.iter().any(|i| i.rule_id == "linux.browser.cache"));
    assert!(lin_items
        .iter()
        .any(|i| i.rule_id == "linux.app.electron_cache"));
    assert!(lin_items
        .iter()
        .any(|i| i.rule_id == "linux.app.steam_htmlcache"));
    assert!(!lin_items
        .iter()
        .any(|i| i.path.to_string_lossy().contains("Local Storage")));
}
