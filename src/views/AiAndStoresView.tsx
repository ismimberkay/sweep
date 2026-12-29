import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { ArrowRight, Boxes, Cpu, FolderOpen, Globe, ShieldAlert, ShieldCheck } from "lucide-react";
import type { AppLocale, ScanItem } from "../types/sweep";
import { formatBytes, formatRelativeDays } from "../lib/format";
import { localizeItemReason } from "../lib/localizeCatalog";
import { MiddleEllipsisPath } from "../components/MiddleEllipsisPath";
import { TriStateCheckbox } from "../components/TriStateCheckbox";

export interface AiAndStoresViewProps {
  items: ScanItem[];
  selectedIds: Set<string>;
  dormancyDays?: number;
  locale: AppLocale;
  onToggleItem: (id: string) => void;
  onRevealPath: (path: string) => void;
  onSearchWeb: (itemName: string) => void;
  onOpenDryRun: () => void;
}

export function AiAndStoresView({
  items,
  selectedIds,
  dormancyDays = 14,
  locale,
  onToggleItem,
  onRevealPath,
  onSearchWeb,
  onOpenDryRun,
}: AiAndStoresViewProps) {
  const { t, i18n } = useTranslation();
  const checkKey = (key: string) => i18n.exists(key);

  const aiModels = items.filter((item) => item.category === "ai_model");
  const pkgStores = items.filter((item) => item.category === "package_store");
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

  const renderItemActions = (item: ScanItem) => {
    const webAria = t("explorer.searchOnWebAria", { name: item.name });
    return (
      <div className="flex shrink-0 items-center gap-2">
        <span className="tabular text-[14px] font-semibold" style={{ color: "var(--ink-1)" }}>
          {formatBytes(item.size_bytes, locale)}
        </span>
        <div className="inline-flex items-center gap-1.5">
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
      </div>
    );
  };

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="sw-scroll flex-1 space-y-5 p-5">
        <div>
          <h1 className="text-[20px] font-semibold" style={{ color: "var(--ink-1)" }}>
            {t("aiStores.title")}
          </h1>
          <p className="mt-1 text-[13px]" style={{ color: "var(--ink-2)" }}>
            {t("aiStores.subtitle")}
          </p>
        </div>

        <div
          className="flex items-start gap-2.5 rounded-[8px] border px-3.5 py-3 text-[12.5px]"
          style={{
            backgroundColor: "var(--acc-soft)",
            borderColor: "var(--acc-border)",
            color: "var(--acc-fg)",
          }}
        >
          <ShieldAlert size={16} className="mt-0.5 shrink-0" aria-hidden="true" />
          <span>{t("aiStores.aiBanner")}</span>
        </div>

        <section className="sw-panel space-y-3 p-4">
          <div className="flex items-center gap-2">
            <Cpu size={15} style={{ color: "var(--acc-fg)" }} aria-hidden="true" />
            <h2 className="text-[15px] font-semibold" style={{ color: "var(--ink-1)" }}>
              {t("aiStores.modelsSection")}
            </h2>
          </div>

          {aiModels.length === 0 ? (
            <p className="text-[12.5px]" style={{ color: "var(--ink-3)" }}>
              {t("aiStores.emptyModels")}
            </p>
          ) : (
            <div className="space-y-2">
              {aiModels.map((item) => (
                <div
                  key={item.id}
                  className="sw-raised flex flex-wrap items-center justify-between gap-3 p-3"
                >
                  <div className="flex min-w-0 flex-1 items-start gap-3">
                    <TriStateCheckbox
                      state={selectedIds.has(item.id) ? "checked" : "unchecked"}
                      ariaLabel={t("aiStores.selectItem", { name: item.name })}
                      onChange={() => onToggleItem(item.id)}
                    />
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="text-[13.5px] font-semibold" style={{ color: "var(--ink-1)" }}>
                          {item.name}
                        </span>
                        <span className="sw-badge sw-badge-acc">{t("risk.large_asset")}</span>
                      </div>
                      <MiddleEllipsisPath path={item.path} maxChars={62} />
                      <div className="mt-0.5 text-[11.5px]" style={{ color: "var(--ink-3)" }}>
                        {t("aiStores.fileCount", { count: item.file_count })} · {formatRelativeDays(item.modified_days_ago, locale)}
                      </div>
                    </div>
                  </div>

                  {renderItemActions(item)}
                </div>
              ))}
            </div>
          )}
        </section>

        <section className="sw-panel space-y-3 p-4">
          <div className="flex items-center gap-2">
            <Boxes size={15} style={{ color: "var(--acc-fg)" }} aria-hidden="true" />
            <h2 className="text-[15px] font-semibold" style={{ color: "var(--ink-1)" }}>
              {t("aiStores.storesSection")}
            </h2>
          </div>

          {pkgStores.length === 0 ? (
            <p className="text-[12.5px]" style={{ color: "var(--ink-3)" }}>
              {t("aiStores.emptyStores")}
            </p>
          ) : (
            <div className="space-y-2">
              {pkgStores.map((item) => (
                <div
                  key={item.id}
                  className="sw-raised flex flex-wrap items-center justify-between gap-3 p-3"
                >
                  <div className="flex min-w-0 flex-1 items-start gap-3">
                    <TriStateCheckbox
                      state={selectedIds.has(item.id) ? "checked" : "unchecked"}
                      ariaLabel={t("aiStores.selectItem", { name: item.name })}
                      onChange={() => onToggleItem(item.id)}
                    />
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="text-[13.5px] font-semibold" style={{ color: "var(--ink-1)" }}>
                          {item.name}
                        </span>
                        <span
                          className={
                            item.risk_tier === "safe"
                              ? "sw-badge sw-badge-ok"
                              : "sw-badge sw-badge-warn"
                          }
                        >
                          {t(`risk.${item.risk_tier}`)}
                        </span>
                      </div>
                      <MiddleEllipsisPath path={item.path} maxChars={62} />
                      <div className="mt-0.5 text-[11.5px]" style={{ color: "var(--ink-3)" }}>
                        {localizeItemReason(item, dormancyDays, t, checkKey)}
                      </div>
                    </div>
                  </div>

                  {renderItemActions(item)}
                </div>
              ))}
            </div>
          )}
        </section>
      </div>

      <div className="sw-dock sticky bottom-0 z-20 flex shrink-0 flex-wrap items-center justify-between gap-3 px-5 py-3">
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
