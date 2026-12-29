import { useTranslation } from "react-i18next";
import {
  ArrowRight,
  Cpu,
  HardDrive,
  Lock,
  Play,
  Radar,
  ScanSearch,
  ShieldCheck,
  Square,
  Zap,
} from "lucide-react";
import type {
  AppLocale,
  CleanCategory,
  ScanProfile,
  ScanProgressEvent,
  ScanSummary,
  SystemOverview,
} from "../types/sweep";
import { formatBytes, formatPercent } from "../lib/format";
import { localizeHostHighlight } from "../lib/localizeCatalog";

export interface OverviewViewProps {
  overview: SystemOverview | null;
  scanSummary: ScanSummary | null;
  scanning: boolean;
  scanProgress: ScanProgressEvent | null;
  locale: AppLocale;
  selectedDrives?: string[];
  onSelectAllDisks?: () => void;
  onToggleDrive?: (mountPoint: string) => void;
  onScanDisk?: (mountPoint: string) => void;
  onStartScan: (profile: ScanProfile) => void;
  onCancelScan: () => void;
  onOpenExplorer: () => void;
  onInspectCategory?: (category: CleanCategory) => void;
}

const CATEGORY_ORDER: readonly CleanCategory[] = [
  "system_temp",
  "shader_cache",
  "browser_cache",
  "crash_logs",
  "dev_artifact",
  "package_store",
  "ai_model",
  "orphaned_app",
] as const;

export function OverviewView({
  overview,
  scanSummary,
  scanning,
  scanProgress,
  locale,
  selectedDrives = [],
  onSelectAllDisks,
  onToggleDrive,
  onScanDisk,
  onStartScan,
  onCancelScan,
  onOpenExplorer,
  onInspectCategory,
}: OverviewViewProps) {
  const { t, i18n } = useTranslation();
  const checkKey = (key: string) => i18n.exists(key);
  const scopeLabel =
    selectedDrives.length > 0 ? selectedDrives.join(", ") : t("overview.allDisks");

  const totalFreeBytes =
    overview?.disks.reduce((acc, d) => acc + d.available_bytes, 0) ?? 0;
  const totalCapacityBytes =
    overview?.disks.reduce((acc, d) => acc + d.total_bytes, 0) ?? 0;
  const totalUsedBytes =
    overview?.disks.reduce((acc, d) => acc + d.used_bytes, 0) ?? 0;

  const activeHostRules = overview
    ? overview.platform_rules.filter((pr) => pr.platform === overview.platform)
    : [];
  const hostRule = activeHostRules[0] ?? null;

  const activeSegments = scanSummary
    ? CATEGORY_ORDER.map((cat) => ({
        category: cat,
        bytes: scanSummary.category_totals[cat] ?? 0,
      })).filter((seg) => seg.bytes > 0)
    : [];

  const credentialBoundaries = [
    t("overview.boundaryCookies"),
    t("overview.boundaryKeys"),
    t("overview.boundaryGit"),
    t("overview.boundaryCloud"),
  ];

  return (
    <div className="sw-scroll h-full space-y-5 p-5">
      <section className="sw-hero-panel space-y-5 p-5">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="space-y-1.5">
            <div className="flex flex-wrap items-center gap-2">
              <span className="sw-badge sw-badge-acc">
                <Radar size={11} aria-hidden="true" />
                <span>{t("overview.heroEyebrow")}</span>
              </span>
              {overview && (
                <span className="sw-badge sw-badge-neutral">
                  <Cpu size={11} aria-hidden="true" />
                  <span>{overview.cpu_brand}</span>
                </span>
              )}
            </div>

            <h1
              className="tabular text-[28px] font-bold tracking-[-0.025em] sm:text-[32px]"
              style={{ color: "var(--ink-1)" }}
            >
              {scanSummary
                ? t("overview.reclaimableHeadline", {
                    size: formatBytes(scanSummary.total_bytes, locale),
                  })
                : t("overview.readyHeadline", {
                    size: formatBytes(totalFreeBytes, locale),
                    count: overview?.disks.length ?? 0,
                  })}
            </h1>

            <p className="max-w-2xl text-[13.5px]" style={{ color: "var(--ink-2)" }}>
              {scanSummary
                ? t("overview.heroSubScanned", {
                    count: scanSummary.item_count,
                    selected: formatBytes(scanSummary.selected_bytes, locale),
                  })
                : t("overview.heroSubReady")}
            </p>
          </div>

          <div
            data-tour="disk-selector"
            className="flex flex-col items-start gap-2.5 xl:items-end"
          >
            {overview && overview.disks.length > 0 && (
              <div
                role="group"
                aria-label={t("overview.targetDiskLabel")}
                className="flex flex-wrap items-center gap-1.5 rounded-[10px] border p-1.5"
                style={{ backgroundColor: "var(--bg-raised)", borderColor: "var(--line-1)" }}
              >
                <span
                  className="px-1.5 text-[11.5px] font-semibold"
                  style={{ color: "var(--ink-2)" }}
                >
                  {t("overview.targetDiskLabel")}:
                </span>
                <button
                  type="button"
                  aria-pressed={selectedDrives.length === 0}
                  disabled={scanning}
                  onClick={() => onSelectAllDisks?.()}
                  className={
                    selectedDrives.length === 0
                      ? "sw-btn sw-btn-soft-acc sw-btn-xs"
                      : "sw-btn sw-btn-ghost sw-btn-xs"
                  }
                >
                  {t("overview.allDisks")}
                </button>
                {overview.disks.map((disk) => {
                  const isSelected = selectedDrives.includes(disk.mount_point);
                  return (
                    <button
                      key={disk.mount_point}
                      type="button"
                      aria-pressed={isSelected}
                      disabled={scanning}
                      onClick={() => onToggleDrive?.(disk.mount_point)}
                      className={
                        isSelected
                          ? "sw-btn sw-btn-soft-acc sw-btn-xs tabular"
                          : "sw-btn sw-btn-ghost sw-btn-xs tabular"
                      }
                    >
                      <HardDrive size={11} aria-hidden="true" />
                      <span>
                        {t("overview.diskPill", {
                          drive: disk.mount_point,
                          free: formatBytes(disk.available_bytes, locale),
                        })}
                      </span>
                    </button>
                  );
                })}
              </div>
            )}

            <div className="flex flex-wrap items-center gap-2.5">
              {selectedDrives.length > 0 && (
                <span className="sw-badge sw-badge-acc tabular">
                  {t("overview.scopeBadge", { scope: scopeLabel })}
                </span>
              )}

              <button
                type="button"
                disabled={scanning}
                onClick={() => onStartScan("quick_system")}
                className="sw-btn"
              >
                <Zap size={14} aria-hidden="true" />
                <span>
                  {selectedDrives.length > 0
                    ? `${t("overview.quickAction")} (${scopeLabel})`
                    : t("overview.quickAction")}
                </span>
              </button>

              <button
                type="button"
                disabled={scanning}
                onClick={() => onStartScan("deep_workspace")}
                className="sw-btn sw-btn-primary"
              >
                <ScanSearch size={14} aria-hidden="true" />
                <span>
                  {selectedDrives.length > 0
                    ? `${t("overview.deepAction")} (${scopeLabel})`
                    : t("overview.deepAction")}
                </span>
              </button>

              {scanSummary && (
                <button
                  type="button"
                  className="sw-btn sw-btn-soft-acc"
                  onClick={onOpenExplorer}
                >
                  <span>{t("overview.openExplorer")}</span>
                  <ArrowRight size={14} aria-hidden="true" />
                </button>
              )}
            </div>
          </div>
        </div>

        {scanning && (
          <div
            aria-live="polite"
            className="sw-raised flex flex-wrap items-center justify-between gap-3 px-4 py-3"
            style={{ borderColor: "var(--acc-border)" }}
          >
            <div className="flex items-center gap-3">
              <Play size={14} style={{ color: "var(--acc-fg)" }} aria-hidden="true" />
              <div>
                <div className="text-[13px] font-semibold" style={{ color: "var(--acc-fg)" }}>
                  {t("overview.scanning", {
                    phase: t(`phases.${scanProgress?.phase ?? "platform_caches"}`, {
                      defaultValue: scanProgress?.phase ?? "platform_caches",
                    }),
                  })}
                </div>
                <div className="tabular text-[12px]" style={{ color: "var(--ink-2)" }}>
                  {scanProgress
                    ? `${scanProgress.found_items} · ${formatBytes(scanProgress.found_bytes, locale)} · ${scanProgress.current_target}`
                    : "…"}
                </div>
              </div>
            </div>

            <button type="button" className="sw-btn sw-btn-sm" onClick={onCancelScan}>
              <Square size={12} aria-hidden="true" />
              <span>{t("overview.cancelScan")}</span>
            </button>
          </div>
        )}

        <div className="sw-raised space-y-3 p-3.5">
          <div className="flex flex-wrap items-center justify-between gap-2 text-[12px]">
            <span className="font-semibold" style={{ color: "var(--ink-1)" }}>
              {scanSummary
                ? t("overview.ribbonTitle")
                : t("overview.volumesRibbonTitle")}
            </span>
            <span className="tabular" style={{ color: "var(--ink-2)" }}>
              {scanSummary
                ? formatBytes(scanSummary.total_bytes, locale)
                : totalCapacityBytes > 0
                  ? t("overview.diskUsed", {
                      used: formatBytes(totalUsedBytes, locale),
                      total: formatBytes(totalCapacityBytes, locale),
                      percent: formatPercent(totalUsedBytes, totalCapacityBytes, locale),
                    })
                  : "…"}
            </span>
          </div>

          {scanSummary && scanSummary.total_bytes > 0 ? (
            <>
              <div
                className="flex h-3.5 w-full overflow-hidden rounded-full p-0.5"
                style={{ backgroundColor: "var(--bg-app)" }}
              >
                {activeSegments.map((seg) => {
                  const pct = (seg.bytes / scanSummary.total_bytes) * 100;
                  return (
                    <div
                      key={seg.category}
                      title={`${t(`categories.${seg.category}`)}: ${formatBytes(seg.bytes, locale)}`}
                      className="h-full first:rounded-l-full last:rounded-r-full"
                      style={{
                        width: `${Math.max(1.8, pct)}%`,
                        backgroundColor: `var(--seg-${seg.category})`,
                      }}
                    />
                  );
                })}
              </div>

              <div className="flex flex-wrap gap-2">
                {activeSegments.map((seg) => {
                  const categoryLabel = t(`categories.${seg.category}`);
                  const sizeLabel = formatBytes(seg.bytes, locale);
                  return (
                    <button
                      key={seg.category}
                      type="button"
                      onClick={() =>
                        onInspectCategory
                          ? onInspectCategory(seg.category)
                          : onOpenExplorer()
                      }
                      aria-label={t("overview.inspectCategoryAria", {
                        category: categoryLabel,
                        size: sizeLabel,
                      })}
                      className="sw-ribbon-chip flex items-center gap-1.5 rounded-[6px] border px-2.5 py-1 text-[11.5px]"
                    >
                      <span
                        aria-hidden="true"
                        className="h-2.5 w-2.5 shrink-0 rounded-full"
                        style={{ backgroundColor: `var(--seg-${seg.category})` }}
                      />
                      <span style={{ color: "var(--ink-2)" }}>{categoryLabel}</span>
                      <span className="tabular font-semibold" style={{ color: "var(--ink-1)" }}>
                        {sizeLabel}
                      </span>
                      <span className="tabular" style={{ color: "var(--ink-3)" }}>
                        {formatPercent(seg.bytes, scanSummary.total_bytes, locale)}
                      </span>
                    </button>
                  );
                })}
              </div>
            </>
          ) : (
            <div
              className="flex h-3 w-full overflow-hidden rounded-full"
              style={{ backgroundColor: "var(--bg-app)" }}
            >
              {totalCapacityBytes > 0 && (
                <div
                  className="h-full rounded-full"
                  style={{
                    width: `${Math.min(100, Math.max(4, (totalUsedBytes / totalCapacityBytes) * 100))}%`,
                    backgroundColor: "var(--acc-fill)",
                  }}
                />
              )}
            </div>
          )}
        </div>
      </section>

      <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
        <section className="sw-panel space-y-3 p-4">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <HardDrive size={15} style={{ color: "var(--acc-fg)" }} aria-hidden="true" />
              <h2 className="text-[14.5px] font-semibold" style={{ color: "var(--ink-1)" }}>
                {t("overview.disksTitle")}
              </h2>
            </div>
          </div>

          <div className="space-y-3">
            {overview?.disks.map((disk) => {
              const pct = disk.total_bytes > 0 ? (disk.used_bytes / disk.total_bytes) * 100 : 0;
              return (
                <div key={disk.mount_point} className="sw-raised space-y-2 p-3">
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex min-w-0 items-center gap-2">
                      <span
                        className="font-mono-code text-[12.5px] font-semibold"
                        style={{ color: "var(--ink-1)" }}
                      >
                        {disk.mount_point}
                      </span>
                      <span className="truncate text-[12.5px]" style={{ color: "var(--ink-2)" }}>
                        {disk.name}
                      </span>
                      <span className="sw-badge sw-badge-neutral">{disk.file_system}</span>
                    </div>
                    <span className="tabular shrink-0 text-[12px] font-semibold" style={{ color: "var(--ok-fg)" }}>
                      {t("overview.diskFree", {
                        free: formatBytes(disk.available_bytes, locale),
                      })}
                    </span>
                  </div>

                  <div
                    className="h-2 w-full overflow-hidden rounded-full"
                    style={{ backgroundColor: "var(--bg-app)" }}
                  >
                    <div
                      className="h-full rounded-full"
                      style={{
                        width: `${Math.min(100, Math.max(2, pct))}%`,
                        backgroundColor: pct > 88 ? "var(--warn-fill)" : "var(--acc-fill)",
                      }}
                    />
                  </div>

                  <div className="flex items-center justify-between gap-2">
                    <div className="tabular text-[11.5px]" style={{ color: "var(--ink-3)" }}>
                      {t("overview.diskUsed", {
                        used: formatBytes(disk.used_bytes, locale),
                        total: formatBytes(disk.total_bytes, locale),
                        percent: formatPercent(disk.used_bytes, disk.total_bytes, locale),
                      })}
                    </div>

                    <button
                      type="button"
                      disabled={scanning}
                      aria-label={t("overview.scanThisDiskAria", { drive: disk.mount_point })}
                      onClick={() =>
                        onScanDisk
                          ? onScanDisk(disk.mount_point)
                          : onStartScan("deep_workspace")
                      }
                      className="sw-btn sw-btn-xs sw-btn-soft-acc shrink-0"
                    >
                      <ScanSearch size={12} aria-hidden="true" />
                      <span>{t("overview.scanThisDisk")}</span>
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </section>

        <section className="sw-panel space-y-3.5 p-4">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <ShieldCheck size={15} style={{ color: "var(--acc-fg)" }} aria-hidden="true" />
              <h2 className="text-[14.5px] font-semibold" style={{ color: "var(--ink-1)" }}>
                {t("overview.scopeTitle")}
              </h2>
            </div>
            {overview && (
              <span className="sw-badge sw-badge-acc">
                {t("overview.rulesActive", { count: overview.active_rules_count })}
              </span>
            )}
          </div>

          {hostRule && overview && (
            <div
              className="sw-raised space-y-2 p-3"
              style={{ borderColor: "var(--acc-border)" }}
            >
              <div className="flex items-center justify-between gap-2">
                <span className="text-[12.5px] font-semibold" style={{ color: "var(--ink-1)" }}>
                  {t(`platforms.${overview.platform}`)} · {t("overview.targetsLabel")}
                </span>
                <span className="sw-badge sw-badge-neutral">
                  {t("overview.rulesCount", { count: hostRule.rule_count })}
                </span>
              </div>
              <ul className="space-y-1 text-[12px]" style={{ color: "var(--ink-2)" }}>
                {hostRule.highlights.map((highlight) => {
                  const localized = localizeHostHighlight(highlight, t, checkKey);
                  return (
                    <li key={highlight} className="flex items-center gap-2">
                      <span
                        aria-hidden="true"
                        className="h-1.5 w-1.5 shrink-0 rounded-full"
                        style={{ backgroundColor: "var(--acc-fg)" }}
                      />
                      <span>{localized}</span>
                    </li>
                  );
                })}
              </ul>
            </div>
          )}

          <div className="sw-raised space-y-2 p-3">
            <div className="flex items-center gap-1.5 text-[12.5px] font-semibold" style={{ color: "var(--ink-1)" }}>
              <Lock size={13} style={{ color: "var(--ok-fg)" }} aria-hidden="true" />
              <span>{t("overview.boundariesLabel")}</span>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {credentialBoundaries.map((boundary) => (
                <span key={boundary} className="sw-badge sw-badge-ok">
                  {boundary}
                </span>
              ))}
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
