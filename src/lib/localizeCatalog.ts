import type { TFunction } from "i18next";
import type { ScanItem } from "../types/sweep";

const HIGHLIGHT_KEY_BY_TEXT: Readonly<Record<string, string>> = {
  "%TEMP% & LocalAppData\\Temp": "win_temp",
  "%TEMP%, Windows\\Temp & INetCache": "win_temp",
  "DirectX / NVIDIA / AMD / Intel Shader Caches": "win_shaders",
  "DirectX / NVIDIA (DX, GL, NV_Cache) / AMD / Intel Shaders": "win_shaders",
  "WER & CrashDumps": "win_wer",
  "Chromium / Edge / Brave / WebView2 Cache Subdirs Only": "win_browsers",
  "Chrome, Edge, Brave, Firefox/Zen/Floorp/LibreWolf, Opera, Vivaldi & Arc Caches": "win_browsers",
  "Orphaned AppData Candidates": "win_orphaned",
  "VS Code, Cursor, Windsurf, Discord, Slack, Teams, Notion, Obsidian & Steam Caches":
    "win_electron",
  "~/Library/Caches (excluding com.apple.*, CloudKit, Keychains)": "mac_caches",
  "~/Library/Logs & DiagnosticReports": "mac_logs",
  "Xcode DerivedData & CoreSimulator Caches": "mac_xcode",
  "Xcode DerivedData, CoreSimulator, iOS DeviceSupport & Archives": "mac_xcode",
  "Homebrew, CocoaPods & SwiftPM Caches": "mac_pkg",
  "Firefox/Zen/Floorp/LibreWolf, Opera, Vivaldi, Arc & Electron App Caches": "mac_browsers",
  "Workspace .DS_Store & Orphaned Application Support": "mac_orphaned",
  "Homebrew, CocoaPods, SwiftPM, .DS_Store & Orphaned App Support": "mac_orphaned",
  "$XDG_CACHE_HOME / ~/.cache Thumbnails & General App Caches": "linux_xdg",
  "Mesa, RADV & NVIDIA Shader Caches": "linux_shaders",
  "Chrome, Chromium & Firefox Cache Subdirs Only": "linux_browsers",
  "Chrome, Chromium, Brave, Vivaldi, Edge & Firefox/Zen/Floorp/LibreWolf Caches":
    "linux_browsers",
  "Flatpak ~/.var/app/*/cache": "linux_flatpak",
  "Electron App ~/.config/*/Cache, Steam htmlcache & Flatpak Caches": "linux_flatpak",
  "User Coredumps & pip/yay/paru Package Caches": "linux_pkgs",
};

export function localizeItemReason(
  item: ScanItem,
  dormancyDays: number,
  t: TFunction,
  exists: (key: string) => boolean,
): string {
  const normalizedRule = item.rule_id.replace(/\./g, "_");
  const devKindKey = `devArtifactKinds.${normalizedRule}`;
  if (exists(devKindKey)) {
    const kind = t(devKindKey);
    if (item.git_status === "dirty_git") {
      return t("devReasonTemplates.dirty_git", { kind });
    }
    if (item.git_status === "active") {
      return t("devReasonTemplates.active", {
        kind,
        days: item.modified_days_ago,
        threshold: dormancyDays,
      });
    }
    return t("devReasonTemplates.dormant", {
      kind,
      days: item.modified_days_ago,
    });
  }

  const ruleKey = `ruleReasons.${normalizedRule}`;
  if (exists(ruleKey)) {
    return t(ruleKey);
  }

  return item.reason;
}

export function localizeHostHighlight(
  highlight: string,
  t: TFunction,
  exists: (key: string) => boolean,
): string {
  const mappedKey = HIGHLIGHT_KEY_BY_TEXT[highlight];
  if (mappedKey && exists(`ruleHighlights.${mappedKey}`)) {
    return t(`ruleHighlights.${mappedKey}`);
  }
  return highlight;
}
