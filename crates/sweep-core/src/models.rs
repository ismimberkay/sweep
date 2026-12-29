use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SweepError {
    #[error("Explicit confirmation token ('DELETE' or 'SİL') is required for permanent deletion")]
    ConfirmationRequired,
    #[error("Path is protected by safety policy: {0}")]
    ProtectedPath(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Windows,
    Macos,
    Linux,
}

impl Platform {
    pub fn current() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(target_os = "macos")]
        {
            Self::Macos
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            Self::Linux
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Macos => "macOS",
            Self::Linux => "Linux",
        }
    }

    pub fn trash_name(self) -> &'static str {
        match self {
            Self::Windows => "Recycle Bin",
            Self::Macos => "macOS Trash",
            Self::Linux => "XDG Trash",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanCategory {
    SystemTemp,
    ShaderCache,
    BrowserCache,
    CrashLogs,
    DevArtifact,
    PackageStore,
    AiModel,
    OrphanedApp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskTier {
    Safe,
    ReviewRecommended,
    LargeAsset,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GitStatus {
    NotRepo,
    Active,
    DormantClean,
    DirtyGit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScanProfile {
    QuickSystem,
    DeepWorkspace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanMode {
    Trash,
    Permanent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanItem {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub category: CleanCategory,
    pub risk_tier: RiskTier,
    pub size_bytes: u64,
    pub file_count: u64,
    pub modified_days_ago: u64,
    pub git_status: GitStatus,
    pub platform: Platform,
    pub default_selected: bool,
    pub reason: String,
    pub rule_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSummary {
    pub scan_id: String,
    pub platform: Platform,
    pub profile: ScanProfile,
    pub total_bytes: u64,
    pub selected_bytes: u64,
    pub item_count: usize,
    pub category_totals: BTreeMap<CleanCategory, u64>,
    pub items: Vec<ScanItem>,
    pub duration_ms: u64,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkippedItem {
    pub path: PathBuf,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DryRunReport {
    pub total_bytes: u64,
    pub item_count: usize,
    pub mode: CleanMode,
    pub items: Vec<ScanItem>,
    pub blocked_skipped: Vec<SkippedItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanedItemRecord {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub category: CleanCategory,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanReceipt {
    pub session_id: String,
    pub timestamp_utc: String,
    pub platform: Platform,
    pub mode: CleanMode,
    pub freed_bytes: u64,
    pub cleaned_count: usize,
    pub skipped_items: Vec<SkippedItem>,
    pub items: Vec<CleanedItemRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub dormancy_days: u64,
    pub workspace_roots: Vec<PathBuf>,
    pub protected_whitelist: Vec<PathBuf>,
    pub include_orphaned_apps: bool,
    pub include_ai_models: bool,
    pub scan_profile: ScanProfile,
}

const WORKSPACE_DIR_CANDIDATES: &[&str] = &[
    "dev",
    "dev-local",
    "projects",
    "Projects",
    "src",
    "code",
    "workspace",
];

pub fn discover_workspace_roots_in(base_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut workspace_roots = Vec::new();
    let mut seen = std::collections::HashSet::<String>::new();

    for base in base_dirs {
        for candidate in WORKSPACE_DIR_CANDIDATES {
            let p = base.join(candidate);
            if !p.exists()
                || !p.is_dir()
                || crate::safety::is_symlink_or_junction(&p)
                || crate::safety::is_cloud_synced_path(&p)
            {
                continue;
            }
            let key = p.to_string_lossy().to_lowercase();
            if seen.insert(key) {
                workspace_roots.push(p);
            }
        }
    }

    workspace_roots
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut base_dirs = Vec::new();
        if let Some(home) = dirs::home_dir() {
            base_dirs.push(home);
        }
        #[cfg(target_os = "windows")]
        {
            let disks = sysinfo::Disks::new_with_refreshed_list();
            for disk in disks.list() {
                let mount = disk.mount_point().to_path_buf();
                if mount.is_dir() {
                    base_dirs.push(mount);
                }
            }
        }
        let workspace_roots = discover_workspace_roots_in(&base_dirs);
        Self {
            dormancy_days: 14,
            workspace_roots,
            protected_whitelist: Vec::new(),
            include_orphaned_apps: true,
            include_ai_models: true,
            scan_profile: ScanProfile::QuickSystem,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskOverview {
    pub mount_point: String,
    pub name: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub file_system: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformRuleInfo {
    pub platform: Platform,
    pub rule_count: usize,
    pub highlights: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemOverview {
    pub platform: Platform,
    pub os_name: String,
    pub os_version: String,
    pub arch: String,
    pub hostname: String,
    pub cpu_brand: String,
    pub total_memory_bytes: u64,
    pub disks: Vec<DiskOverview>,
    pub lifetime_reclaimed_bytes: u64,
    pub active_rules_count: usize,
    pub platform_rules: Vec<PlatformRuleInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProgressEvent {
    pub phase: String,
    pub scanned_paths: usize,
    pub found_items: usize,
    pub found_bytes: u64,
    pub current_target: String,
}
