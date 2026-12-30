import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  ArrowDown,
  ArrowRight,
  ArrowUp,
  FolderOpen,
  GitBranch,
  Globe,
  Search,
  ShieldAlert,
  ShieldCheck,
} from "lucide-react";
import type {
  AppLocale,
  CleanCategory,
  RiskTier,
  ScanItem,
} from "../types/sweep";
import { formatBytes, formatRelativeDays } from "../lib/format";
import { localizeItemReason } from "../lib/localizeCatalog";
import { MiddleEllipsisPath } from "../components/MiddleEllipsisPath";
import { TriStateCheckbox, type TriState } from "../components/TriStateCheckbox";

export interface ExplorerViewProps {
  items: ScanItem[];
  selectedIds: Set<string>;
  dormancyDays: number;
  locale: AppLocale;
  activeCategory?: CleanCategory | "all";
  onCategoryChange?: (category: CleanCategory | "all") => void;
  onToggleItem: (id: string) => void;
  onSetCategorySelected: (category: CleanCategory | "all", select: boolean) => void;
  onSelectSafeOnly: () => void;
  onClearSelection: () => void;
  onDormancyDaysChange: (days: number) => void;
  onRevealPath: (path: string) => void;
  onSearchWeb: (itemName: string) => void;
  onOpenDryRun: () => void;
  onRunDeepScan: () => void;
}

const CATEGORIES: readonly CleanCategory[] = [
  "system_temp",
  "shader_cache",
  "browser_cache",
  "crash_logs",
  "dev_artifact",
  "package_store",
  "ai_model",
  "orphaned_app",
] as const;

const DORMANCY_OPTIONS = [7, 14, 30, 60] as const;

export function ExplorerView({
  items,
  selectedIds,
  dormancyDays,
  locale,
  activeCategory: controlledCategory,
  onCategoryChange,
  onToggleItem,
  onSetCategorySelected,
  onSelectSafeOnly,
  onClearSelection,
  onDormancyDaysChange,
  onRevealPath,
  onSearchWeb,
  onOpenDryRun,
  onRunDeepScan,
}: ExplorerViewProps) {
  const { t, i18n } = useTranslation();
  const [internalCategory, setInternalCategory] = useState<CleanCategory | "all">("all");
  const activeCategory = controlledCategory ?? internalCategory;
  const setActiveCategory = (cat: CleanCategory | "all") => {
    setInternalCategory(cat);
    onCategoryChange?.(cat);
  };
  const [riskFilter, setRiskFilter] = useState<RiskTier | "all">("all");
  const [minAgeDays, setMinAgeDays] = useState<number | null>(null);
  const [sizeSort, setSizeSort] = useState<"desc" | "asc">("desc");
  const [searchQuery, setSearchQuery] = useState("");
  const searchInputRef = useRef<HTMLInputElement>(null);
  const checkKey = (key: string) => i18n.exists(key);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
        if (document.querySelector('[role="dialog"]')) {
          return;
        }
        event.preventDefault();
        searchInputRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const totalBytes = useMemo(
    () => items.reduce((acc, item) => acc + item.size_bytes, 0),
    [items],
  );

  const filteredItems = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const matched = items.filter((item) => {
      if (activeCategory !== "all" && item.category !== activeCategory) {
        return false;
      }
      if (riskFilter !== "all" && item.risk_tier !== riskFilter) {
        return false;
      }
      if (minAgeDays !== null && item.modified_days_ago < minAgeDays) {
        return false;
      }
      if (q.length > 0) {
        const localizedReason = localizeItemReason(item, dormancyDays, t, checkKey);
        const hay = `${item.name} ${item.path} ${item.rule_id} ${item.reason} ${localizedReason}`.toLowerCase();
        if (!hay.includes(q)) {
          return false;
        }
      }
      return true;
    });
    return matched.sort((a, b) => {
      const diff = sizeSort === "desc" ? b.size_bytes - a.size_bytes : a.size_bytes - b.size_bytes;
      return diff !== 0 ? diff : a.name.localeCompare(b.name);
    });
  }, [items, activeCategory, riskFilter, minAgeDays, sizeSort, searchQuery, dormancyDays, t, i18n]);

  const getCategoryTriState = (cat: CleanCategory | "all"): TriState => {
    const matching =
      cat === "all" ? items : items.filter((i) => i.category === cat);
    if (matching.length === 0) {
      return "unchecked";
    }
    const checkedCount = matching.filter((i) => selectedIds.has(i.id)).length;
    if (checkedCount === 0) {
      return "unchecked";
    }
    if (checkedCount === matching.length) {
      return "checked";
    }
    return "indeterminate";
  };

  const selectedTotals = useMemo(() => {
    let count = 0;
    let bytes = 0;
    for (const item of items) {
      if (selectedIds.has(item.id)) {
        count += 1;
        bytes += item.size_bytes;
      }
    }
    return { count, bytes };
  }, [items, selectedIds]);

  const renderRiskBadge = (risk: RiskTier) => {
    const cls =
      risk === "safe"
        ? "sw-badge sw-badge-ok"
        : risk === "review_recommended"
          ? "sw-badge sw-badge-warn"
          : risk === "large_asset"
            ? "sw-badge sw-badge-acc"
            : "sw-badge sw-badge-err";
    return <span className={cls}>{t(`risk.${risk}`)}</span>;
  };

  const renderGitCell = (item: ScanItem) => {
    const ageLabel = formatRelativeDays(item.modified_days_ago, locale);
    if (item.git_status === "not_repo") {
      return (
        <span className="text-[11.5px]" style={{ color: "var(--ink-3)" }}>
          {ageLabel}
        </span>
      );
    }
    const badgeCls =
      item.git_status === "dormant_clean"
        ? "sw-badge sw-badge-ok"
        : "sw-badge sw-badge-warn";
    return (
      <div className="flex flex-wrap items-center gap-1.5">
        <span className={badgeCls}>
          <GitBranch size={10} aria-hidden="true" />
          <span>{t(`git.${item.git_status}`, { days: dormancyDays })}</span>
        </span>
        <span className="text-[11px]" style={{ color: "var(--ink-3)" }}>
          {ageLabel}
        </span>
      </div>
    );
  };

  const riskOptions: { value: RiskTier | "all"; label: string }[] = [
    { value: "all", label: t("explorer.riskFilterAll") },
    { value: "safe", label: t("risk.safe") },
    { value: "review_recommended", label: t("risk.review_recommended") },
    { value: "large_asset", label: t("risk.large_asset") },
  ];

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div
        className="flex flex-wrap items-center justify-between gap-3 border-b px-5 py-3"
        style={{ borderColor: "var(--line-1)" }}
      >
        <div>
          <h1 className="text-[18px] font-semibold" style={{ color: "var(--ink-1)" }}>
            {t("explorer.title")}
          </h1>
          <p className="text-[12.5px]" style={{ color: "var(--ink-2)" }}>
            {t("explorer.subtitle")}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button type="button" className="sw-btn sw-btn-sm" onClick={onSelectSafeOnly}>
            {t("explorer.selectSafe")}
          </button>
          <button type="button" className="sw-btn sw-btn-sm" onClick={onClearSelection}>
            {t("explorer.clearSelection")}
          </button>
        </div>
      </div>

      <div className="flex min-h-0 flex-1">
        <aside
          data-tour="explorer-filters"
          aria-label={t("categories.all")}
          className="sw-scroll hidden w-[248px] shrink-0 space-y-1.5 border-r p-3 md:block"
          style={{ backgroundColor: "var(--bg-panel)", borderColor: "var(--line-1)" }}
        >
          {(["all", ...CATEGORIES] as const).map((cat) => {
            const catItems =
              cat === "all" ? items : items.filter((i) => i.category === cat);
            const catBytes = catItems.reduce((a, b) => a + b.size_bytes, 0);
            const sharePct = totalBytes > 0 ? (catBytes / totalBytes) * 100 : 0;
            const state = getCategoryTriState(cat);
            const isActive = activeCategory === cat;
            const fillColor = cat === "all" ? "var(--acc-fill)" : `var(--seg-${cat})`;

            return (
              <div
                key={cat}
                className="space-y-1.5 rounded-[8px] border px-2.5 py-2"
                style={{
                  backgroundColor: isActive ? "var(--acc-soft)" : "var(--bg-raised)",
                  borderColor: isActive ? "var(--acc-border)" : "transparent",
                }}
              >
                <div className="flex items-center gap-2">
                  <TriStateCheckbox
                    state={state}
                    ariaLabel={t(`categories.${cat}`)}
                    disabled={catItems.length === 0}
                    onChange={() => onSetCategorySelected(cat, state !== "checked")}
                  />
                  <button
                    type="button"
                    onClick={() => setActiveCategory(cat)}
                    className="flex min-w-0 flex-1 items-center justify-between gap-2 text-left text-[12.5px]"
                    style={{ color: isActive ? "var(--acc-fg)" : "var(--ink-1)" }}
                  >
                    <span className="truncate font-medium">{t(`categories.${cat}`)}</span>
                    <span className="tabular shrink-0 text-[11px]" style={{ color: "var(--ink-2)" }}>
                      {formatBytes(catBytes, locale)}
                    </span>
                  </button>
                </div>

                <div
                  className="h-1 w-full overflow-hidden rounded-full"
                  style={{ backgroundColor: "var(--bg-app)" }}
                >
                  <div
                    className="h-full rounded-full"
                    style={{
                      width: catBytes > 0 ? `${Math.max(4, Math.min(100, sharePct))}%` : "0%",
                      backgroundColor: fillColor,
                    }}
                  />
                </div>
              </div>
            );
          })}
        </aside>

        <div className="flex min-w-0 flex-1 flex-col">
          <div
            className="flex flex-wrap items-center gap-2.5 border-b px-4 py-2.5"
            style={{ borderColor: "var(--line-1)" }}
          >
            <div className="relative min-w-[200px] flex-1">
              <Search
                size={14}
                aria-hidden="true"
                className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2"
                style={{ color: "var(--ink-3)" }}
              />
              <input
                ref={searchInputRef}
                type="search"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder={t("explorer.searchPlaceholder")}
                aria-label={t("explorer.searchPlaceholder")}
                className="sw-input pl-8"
              />
            </div>

            <select
              aria-label={t("explorer.colCategory")}
              value={activeCategory}
              onChange={(e) => setActiveCategory(e.target.value as CleanCategory | "all")}
              className="sw-input w-auto md:hidden"
            >
              {(["all", ...CATEGORIES] as const).map((cat) => (
                <option key={cat} value={cat}>
                  {t(`categories.${cat}`)}
                </option>
              ))}
            </select>

            <div
              role="group"
              aria-label={t("explorer.riskFilterAll")}
              className="flex flex-wrap items-center gap-1 rounded-[8px] border p-1"
              style={{ backgroundColor: "var(--bg-raised)", borderColor: "var(--line-1)" }}
            >
              {riskOptions.map((opt) => (
                <button
                  key={opt.value}
                  type="button"
                  aria-pressed={riskFilter === opt.value}
                  onClick={() => setRiskFilter(opt.value)}
                  className={
                    riskFilter === opt.value
                      ? "sw-btn sw-btn-soft-acc sw-btn-xs"
                      : "sw-btn sw-btn-ghost sw-btn-xs"
                  }
                >
                  {opt.label}
                </button>
              ))}
            </div>

            <div
              role="group"
              aria-label={t("explorer.dormancyLabel")}
              className="flex items-center gap-1 rounded-[8px] border p-1"
              style={{ backgroundColor: "var(--bg-raised)", borderColor: "var(--line-1)" }}
            >
              <span className="px-1.5 text-[11.5px] font-medium" style={{ color: "var(--ink-2)" }}>
                {t("explorer.dormancyLabel")}:
              </span>
              <button
                type="button"
                aria-pressed={minAgeDays === null}
                onClick={() => setMinAgeDays(null)}
                className={
                  minAgeDays === null
                    ? "sw-btn sw-btn-soft-acc sw-btn-xs"
                    : "sw-btn sw-btn-ghost sw-btn-xs"
                }
              >
                {t("explorer.dormancyAll")}
              </button>
              {DORMANCY_OPTIONS.map((days) => (
                <button
                  key={days}
                  type="button"
                  aria-pressed={minAgeDays === days}
                  onClick={() => {
                    const next = minAgeDays === days ? null : days;
                    setMinAgeDays(next);
                    if (next !== null) {
                      onDormancyDaysChange(next);
                    }
                  }}
                  className={
                    minAgeDays === days
                      ? "sw-btn sw-btn-soft-acc sw-btn-xs"
                      : "sw-btn sw-btn-ghost sw-btn-xs"
                  }
                >
                  {t("explorer.dormancyOption", { days })}
                </button>
              ))}
            </div>
          </div>

          <div className="sw-scroll flex-1">
            {filteredItems.length === 0 ? (
              <div className="flex h-full flex-col items-center justify-center gap-3 p-8 text-center">
                <ShieldAlert size={28} style={{ color: "var(--ink-3)" }} aria-hidden="true" />
                <div className="space-y-1">
                  <h2 className="text-[15px] font-semibold" style={{ color: "var(--ink-1)" }}>
                    {t("explorer.emptyTitle")}
                  </h2>
                  <p className="max-w-md text-[12.5px]" style={{ color: "var(--ink-2)" }}>
                    {t("explorer.emptyDesc")}
                  </p>
                </div>
                {items.length === 0 && (
                  <button type="button" className="sw-btn sw-btn-primary" onClick={onRunDeepScan}>
                    {t("explorer.runDeepNow")}
                  </button>
                )}
              </div>
            ) : (
              <table className="w-full border-collapse text-left">
                <thead
                  className="sticky top-0 z-10 border-b text-[11.5px] font-semibold"
                  style={{
                    backgroundColor: "var(--bg-panel)",
                    borderColor: "var(--line-1)",
                    color: "var(--ink-2)",
                  }}
                >
                  <tr>
                    <th className="w-10 px-4 py-2.5" aria-label={t("explorer.colItem")} />
                    <th className="px-2 py-2.5">{t("explorer.colItem")}</th>
                    <th className="hidden px-2 py-2.5 lg:table-cell">{t("explorer.colCategory")}</th>
                    <th className="px-2 py-2.5">{t("explorer.colRisk")}</th>
                    <th
                      className="whitespace-nowrap px-3 py-2.5 text-right"
                      aria-sort={sizeSort === "desc" ? "descending" : "ascending"}
                    >
                      <button
                        type="button"
                        onClick={() => setSizeSort((prev) => (prev === "desc" ? "asc" : "desc"))}
                        className="inline-flex items-center justify-end gap-1 font-semibold transition-colors hover:opacity-80"
                        style={{ color: "var(--ink-1)" }}
                        title={
                          sizeSort === "desc"
                            ? t("explorer.sortSizeAsc")
                            : t("explorer.sortSizeDesc")
                        }
                        aria-label={
                          sizeSort === "desc"
                            ? t("explorer.sortSizeAsc")
                            : t("explorer.sortSizeDesc")
                        }
                      >
                        <span>{t("explorer.colSize")}</span>
                        {sizeSort === "desc" ? (
                          <ArrowDown size={13} aria-hidden="true" />
                        ) : (
                          <ArrowUp size={13} aria-hidden="true" />
                        )}
                      </button>
                    </th>
                    <th className="whitespace-nowrap px-3 py-2.5 text-right">{t("explorer.colActions")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[var(--line-1)]">
                  {filteredItems.map((item, idx) => {
                    const checked = selectedIds.has(item.id);
                    const webAria = t("explorer.searchOnWebAria", { name: item.name });
                    const localizedReason = localizeItemReason(item, dormancyDays, t, checkKey);
                    return (
                      <tr key={item.id} className="sw-row">
                        <td className="px-4 py-2.5 align-top">
                          <TriStateCheckbox
                            state={checked ? "checked" : "unchecked"}
                            ariaLabel={item.name}
                            onChange={() => onToggleItem(item.id)}
                          />
                        </td>
                        <td className="max-w-[360px] px-2 py-2.5 align-top">
                          <div className="truncate text-[13px] font-medium" style={{ color: "var(--ink-1)" }}>
                            {item.name}
                          </div>
                          <MiddleEllipsisPath path={item.path} maxChars={52} />
                          <div className="mt-0.5 text-[11.5px]" style={{ color: "var(--ink-3)" }}>
                            {localizedReason}
                          </div>
                        </td>
                        <td className="hidden px-2 py-2.5 align-top lg:table-cell">
                          <span className="sw-badge sw-badge-neutral">
                            <span
                              aria-hidden="true"
                              className="h-2 w-2 rounded-full"
                              style={{ backgroundColor: `var(--seg-${item.category})` }}
                            />
                            <span>{t(`categories.${item.category}`)}</span>
                          </span>
                        </td>
                        <td className="px-2 py-2.5 align-top">
                          <div className="flex flex-col items-start gap-1">
                            {renderRiskBadge(item.risk_tier)}
                            {renderGitCell(item)}
                          </div>
                        </td>
                        <td
                          className="tabular whitespace-nowrap px-3 py-2.5 text-right align-top text-[13px] font-semibold"
                          style={{ color: "var(--ink-1)" }}
                        >
                          {formatBytes(item.size_bytes, locale)}
                        </td>
                        <td className="whitespace-nowrap px-3 py-2.5 text-right align-top">
                          <div
                            data-tour={idx === 0 ? "row-actions" : undefined}
                            className="inline-flex items-center justify-end gap-1.5"
                          >
                            <button
                              type="button"
                              className="sw-btn sw-btn-xs"
                              aria-label={`${t("explorer.revealFolder")}: ${item.name}`}
                              title={t("explorer.revealFolder")}
                              onClick={() => onRevealPath(item.path)}
                            >
                              <FolderOpen size={13} aria-hidden="true" />
                              <span className="hidden sm:inline">{t("explorer.revealShort")}</span>
                            </button>

                            <button
                              type="button"
                              className="sw-btn sw-btn-xs"
                              aria-label={webAria}
                              title={webAria}
                              onClick={() => onSearchWeb(item.name)}
                            >
                              <Globe size={13} aria-hidden="true" />
                              <span className="hidden sm:inline">{t("explorer.searchWebShort")}</span>
                            </button>
                          </div>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            )}
          </div>
        </div>
      </div>

      <div className="sr-only" aria-live="polite">
        {t("explorer.liveStatus", {
          shown: filteredItems.length,
          total: items.length,
          selected: selectedTotals.count,
          size: formatBytes(selectedTotals.bytes, locale),
        })}
      </div>

      <div
        data-tour="clean-dock"
        className="sw-dock sticky bottom-0 z-20 flex shrink-0 flex-wrap items-center justify-between gap-3 px-5 py-3"
      >
        <div className="flex flex-wrap items-center gap-3">
          <span className="tabular text-[13.5px] font-semibold" style={{ color: "var(--ink-1)" }}>
            {t("explorer.selectedSummary", {
              count: selectedTotals.count,
              size: formatBytes(selectedTotals.bytes, locale),
            })}
          </span>
          <span className="sw-badge sw-badge-ok">
            <ShieldCheck size={12} aria-hidden="true" />
            <span>{t("explorer.trashShield")}</span>
          </span>
        </div>

        <button
          type="button"
          disabled={selectedTotals.count === 0}
          onClick={onOpenDryRun}
          className="sw-btn sw-btn-primary"
        >
          <span>{t("explorer.reviewDryRun")}</span>
          <ArrowRight size={14} aria-hidden="true" />
        </button>
      </div>
    </div>
  );
}
