export type Platform = "windows" | "macos" | "linux";

export type CleanCategory =
  | "system_temp"
  | "shader_cache"
  | "browser_cache"
  | "crash_logs"
  | "dev_artifact"
  | "package_store"
  | "ai_model"
  | "orphaned_app";

export type RiskTier = "safe" | "review_recommended" | "large_asset" | "blocked";

export type GitStatus = "not_repo" | "active" | "dormant_clean" | "dirty_git";

export type ScanProfile = "quick_system" | "deep_workspace";

export type CleanMode = "trash" | "permanent";

export type AppView = "overview" | "explorer" | "ai_stores" | "history_settings";

export type ThemeMode = "dark" | "light";
export type AppLocale = "en" | "tr";

export interface ScanItem {
  id: string;
  name: string;
  path: string;
  category: CleanCategory;
  risk_tier: RiskTier;
  size_bytes: number;
  file_count: number;
  modified_days_ago: number;
  git_status: GitStatus;
  platform: Platform;
  default_selected: boolean;
  reason: string;
  rule_id: string;
}

export interface ScanSummary {
  scan_id: string;
  platform: Platform;
  profile: ScanProfile;
  total_bytes: number;
  selected_bytes: number;
  item_count: number;
  category_totals: Partial<Record<CleanCategory, number>>;
  items: ScanItem[];
  duration_ms: number;
  cancelled: boolean;
}

export interface SkippedItem {
  path: string;
  reason: string;
}

export interface DryRunReport {
  total_bytes: number;
  item_count: number;
  mode: CleanMode;
  items: ScanItem[];
  blocked_skipped: SkippedItem[];
}

export interface CleanedItemRecord {
  id: string;
  name: string;
  path: string;
  category: CleanCategory;
  size_bytes: number;
}

export interface CleanReceipt {
  session_id: string;
  timestamp_utc: string;
  platform: Platform;
  mode: CleanMode;
  freed_bytes: number;
  cleaned_count: number;
  skipped_items: SkippedItem[];
  items: CleanedItemRecord[];
}

export interface AppConfig {
  dormancy_days: number;
  workspace_roots: string[];
  protected_whitelist: string[];
  include_orphaned_apps: boolean;
  include_ai_models: boolean;
  scan_profile: ScanProfile;
}

export interface DiskOverview {
  mount_point: string;
  name: string;
  total_bytes: number;
  available_bytes: number;
  used_bytes: number;
  file_system: string;
}

export interface PlatformRuleInfo {
  platform: Platform;
  rule_count: number;
  highlights: string[];
}

export interface SystemOverview {
  platform: Platform;
  os_name: string;
  os_version: string;
  arch: string;
  hostname: string;
  cpu_brand: string;
  total_memory_bytes: number;
  disks: DiskOverview[];
  lifetime_reclaimed_bytes: number;
  active_rules_count: number;
  platform_rules: PlatformRuleInfo[];
}

export interface ScanProgressEvent {
  phase: string;
  scanned_paths: number;
  found_items: number;
  found_bytes: number;
  current_target: string;
}

export type UpdateCheckStatus = "up_to_date" | "update_available" | "no_release" | "error";

export interface UpdateCheckResult {
  status: UpdateCheckStatus;
  currentVersion: string;
  latestVersion: string | null;
  releaseUrl: string | null;
  publishedAt: string | null;
  message: string;
}
