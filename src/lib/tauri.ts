import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import packageJson from "../../package.json";
import type {
  AppConfig,
  AppLocale,
  CleanMode,
  CleanReceipt,
  DryRunReport,
  Platform,
  ScanItem,
  ScanProfile,
  ScanProgressEvent,
  ScanSummary,
  SystemOverview,
  UpdateCheckResult,
} from "../types/sweep";

export const APP_VERSION = packageJson.version;

const ALLOWED_RELEASE_URL_RE =
  /^https:\/\/github\.com\/ismimberkay\/sweep\/releases\/(?:latest|tag\/[A-Za-z0-9._+-]+(?:%[2][Bb][A-Za-z0-9._+-]*)*|download\/[A-Za-z0-9._+-]+(?:%[2][Bb][A-Za-z0-9._+-]*)*\/[A-Za-z0-9._+-]+)$/;
import {
  getMockPlatform,
  mockExecuteClean,
  mockGetHistory,
  mockGetSettings,
  mockGetSystemOverview,
  mockPreviewDryRun,
  mockStartScan,
  mockUpdateSettings,
} from "./mockBackend";

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    Boolean((window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__)
  );
}

export function getHostPlatform(): Platform {
  return getMockPlatform();
}

export async function getSystemOverview(): Promise<SystemOverview> {
  if (isTauriRuntime()) {
    return invoke<SystemOverview>("get_system_overview");
  }
  return mockGetSystemOverview();
}

export async function startScan(
  profile: ScanProfile,
  config: AppConfig,
  onProgress?: (event: ScanProgressEvent) => void,
  targetDrives?: string[],
): Promise<ScanSummary> {
  const normalizedDrives =
    targetDrives && targetDrives.length > 0 ? targetDrives : undefined;
  if (isTauriRuntime()) {
    let unlisten: (() => void) | undefined;
    if (onProgress) {
      unlisten = await listen<ScanProgressEvent>("sweep://scan-progress", (e) => {
        onProgress(e.payload);
      });
    }
    try {
      return await invoke<ScanSummary>("start_scan", {
        profile,
        config,
        targetDrives: normalizedDrives ?? null,
      });
    } finally {
      unlisten?.();
    }
  }
  return mockStartScan(profile, config, onProgress, normalizedDrives);
}

export async function cancelScan(): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("cancel_scan");
  }
}

export async function previewDryRun(
  items: ScanItem[],
  selectedIds: string[],
  mode: CleanMode,
  config: AppConfig,
): Promise<DryRunReport> {
  if (isTauriRuntime()) {
    return invoke<DryRunReport>("preview_dry_run", {
      items,
      selectedIds,
      mode,
      config,
    });
  }
  return mockPreviewDryRun(items, selectedIds, mode);
}

export async function executeCleanBatch(
  items: ScanItem[],
  selectedIds: string[],
  mode: CleanMode,
  confirmToken: string | undefined,
  config: AppConfig,
): Promise<CleanReceipt> {
  if (isTauriRuntime()) {
    return invoke<CleanReceipt>("execute_clean_batch", {
      items,
      selectedIds,
      mode,
      confirmToken: confirmToken ?? null,
      config,
    });
  }
  return mockExecuteClean(items, selectedIds, mode, confirmToken);
}

export async function getHistory(): Promise<CleanReceipt[]> {
  if (isTauriRuntime()) {
    return invoke<CleanReceipt[]>("get_history");
  }
  return mockGetHistory();
}

export async function getSettings(): Promise<AppConfig> {
  if (isTauriRuntime()) {
    return invoke<AppConfig>("get_settings");
  }
  return mockGetSettings();
}

export async function updateSettings(config: AppConfig): Promise<AppConfig> {
  if (isTauriRuntime()) {
    return invoke<AppConfig>("update_settings", { config });
  }
  return mockUpdateSettings(config);
}

export async function revealInFileManager(path: string): Promise<void> {
  if (isTauriRuntime()) {
    await invoke("reveal_in_file_manager", { path });
  }
}

export async function searchItemOnWeb(itemName: string, locale: AppLocale): Promise<string> {
  if (isTauriRuntime()) {
    return invoke<string>("search_item_on_web", { itemName, locale });
  }
  const cleaned = itemName.trim().slice(0, 120);
  if (!cleaned) {
    throw new Error("Search term cannot be empty");
  }
  const query = locale === "tr" ? `${cleaned} nedir?` : `What is ${cleaned}?`;
  const url = `https://www.google.com/search?q=${encodeURIComponent(query)}`;
  if (typeof window !== "undefined" && typeof window.open === "function") {
    window.open(url, "_blank", "noopener,noreferrer");
  }
  return url;
}

export async function pickDirectoryDialog(): Promise<string | null> {
  if (isTauriRuntime()) {
    const selected = await open({ directory: true, multiple: false });
    return typeof selected === "string" ? selected : null;
  }
  return null;
}

export async function checkForUpdates(): Promise<UpdateCheckResult> {
  if (isTauriRuntime()) {
    return invoke<UpdateCheckResult>("check_for_updates");
  }
  return {
    status: "no_release",
    currentVersion: APP_VERSION,
    latestVersion: null,
    releaseUrl: null,
    publishedAt: null,
    message: "No published GitHub release was found yet.",
  };
}

export async function openReleaseUrl(url: string): Promise<void> {
  const trimmed = url.trim();
  if (isTauriRuntime()) {
    await invoke("open_release_url", { url: trimmed });
    return;
  }
  if (
    !ALLOWED_RELEASE_URL_RE.test(trimmed) ||
    trimmed.includes("..") ||
    trimmed.includes("\\") ||
    trimmed.includes("@")
  ) {
    throw new Error("Invalid or untrusted GitHub release URL");
  }
  if (typeof window !== "undefined" && typeof window.open === "function") {
    window.open(trimmed, "_blank", "noopener,noreferrer");
  }
}
