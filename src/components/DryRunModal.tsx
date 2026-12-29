import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { AlertTriangle, CheckCircle2, ShieldAlert, Trash2 } from "lucide-react";
import type { AppLocale, CleanMode, CleanReceipt, DryRunReport, Platform } from "../types/sweep";
import { formatBytes } from "../lib/format";
import { Modal } from "./Modal";
import { MiddleEllipsisPath } from "./MiddleEllipsisPath";

export interface DryRunModalProps {
  open: boolean;
  onClose: () => void;
  platform: Platform;
  locale: AppLocale;
  mode: CleanMode;
  onModeChange: (mode: CleanMode) => void;
  report: DryRunReport | null;
  receipt: CleanReceipt | null;
  executing: boolean;
  errorMessage: string | null;
  onExecute: (confirmToken?: string) => void;
}

export function DryRunModal({
  open,
  onClose,
  platform,
  locale,
  mode,
  onModeChange,
  report,
  receipt,
  executing,
  errorMessage,
  onExecute,
}: DryRunModalProps) {
  const { t } = useTranslation();
  const confirmInputId = useId();
  const [confirmInput, setConfirmInput] = useState("");

  useEffect(() => {
    if (!open || mode !== "permanent") {
      setConfirmInput("");
    }
  }, [open, mode]);

  const expectedToken = t("dryRun.confirmToken");
  const isPermanentUnlocked =
    mode === "trash" ||
    confirmInput.trim() === expectedToken ||
    confirmInput.trim() === "DELETE" ||
    confirmInput.trim() === "SİL";

  const totalSize = report ? formatBytes(report.total_bytes, locale) : formatBytes(0, locale);
  const hasLockProneAppCache = Boolean(
    report?.items.some(
      (item) =>
        item.category === "browser_cache" ||
        item.rule_id.includes(".app."),
    ),
  );

  return (
    <Modal
      open={open}
      onClose={onClose}
      title={t("dryRun.title")}
      subtitle={t("dryRun.subtitle")}
      closeLabel={t("app.close")}
      maxWidthClass="max-w-[740px]"
    >
      {receipt ? (
        <div className="space-y-4">
          <div
            className="flex items-start gap-3 rounded-[8px] border p-4"
            style={{
              backgroundColor: "var(--ok-soft)",
              borderColor: "var(--ok-border)",
            }}
          >
            <CheckCircle2 size={20} style={{ color: "var(--ok-fg)" }} aria-hidden="true" />
            <div>
              <h3 className="text-[15px] font-semibold" style={{ color: "var(--ink-1)" }}>
                {t("dryRun.completeTitle")}
              </h3>
              <p className="mt-1 text-[13px]" style={{ color: "var(--ink-2)" }}>
                {t("dryRun.completeDesc", {
                  size: formatBytes(receipt.freed_bytes, locale),
                  count: receipt.cleaned_count,
                })}
              </p>
            </div>
          </div>

          {receipt.skipped_items.length > 0 && (
            <div className="sw-raised space-y-2 p-3">
              <div className="text-[12.5px] font-semibold" style={{ color: "var(--warn-fg)" }}>
                {t("dryRun.skippedTitle")}
              </div>
              <ul className="space-y-1 text-[12px]" style={{ color: "var(--ink-2)" }}>
                {receipt.skipped_items.map((skip) => (
                  <li key={skip.path} className="flex flex-col gap-0.5">
                    <MiddleEllipsisPath path={skip.path} maxChars={62} />
                    <span style={{ color: "var(--ink-3)" }}>{skip.reason}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}

          <div className="flex justify-end">
            <button type="button" className="sw-btn sw-btn-primary" onClick={onClose}>
              {t("app.done")}
            </button>
          </div>
        </div>
      ) : (
        <div className="space-y-4">
          <div className="space-y-2">
            <div className="text-[12px] font-semibold" style={{ color: "var(--ink-2)" }}>
              {t("dryRun.modeLabel")}
            </div>
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <button
                type="button"
                aria-pressed={mode === "trash"}
                onClick={() => onModeChange("trash")}
                className={`flex flex-col items-start gap-1 rounded-[8px] border p-3 text-left ${
                  mode === "trash" ? "sw-btn-soft-acc" : "sw-mode-card"
                }`}
              >
                <div className="flex items-center gap-2 text-[13px] font-semibold">
                  <Trash2 size={14} aria-hidden="true" />
                  <span>
                    {t("dryRun.trashModeTitle", {
                      trashName: t(`dryRun.trashNames.${platform}`),
                    })}
                  </span>
                </div>
                <span className="text-[12px]" style={{ color: "var(--ink-2)" }}>
                  {t("dryRun.trashModeDesc")}
                </span>
              </button>

              <button
                type="button"
                aria-pressed={mode === "permanent"}
                onClick={() => onModeChange("permanent")}
                className={`flex flex-col items-start gap-1 rounded-[8px] border p-3 text-left ${
                  mode === "permanent" ? "" : "sw-mode-card"
                }`}
                style={
                  mode === "permanent"
                    ? {
                        backgroundColor: "var(--err-soft)",
                        borderColor: "var(--err-border)",
                        color: "var(--err-fg)",
                      }
                    : undefined
                }
              >
                <div className="flex items-center gap-2 text-[13px] font-semibold">
                  <AlertTriangle size={14} aria-hidden="true" />
                  <span>{t("dryRun.permModeTitle")}</span>
                </div>
                <span className="text-[12px]" style={{ color: "var(--ink-2)" }}>
                  {t("dryRun.permModeDesc")}
                </span>
              </button>
            </div>
          </div>

          {mode === "permanent" && (
            <div
              className="space-y-2 rounded-[8px] border p-3"
              style={{
                backgroundColor: "var(--err-soft)",
                borderColor: "var(--err-border)",
              }}
            >
              <label
                htmlFor={confirmInputId}
                className="block text-[12.5px] font-semibold"
                style={{ color: "var(--err-fg)" }}
              >
                {t("dryRun.confirmPrompt", { token: expectedToken })}
              </label>
              <input
                id={confirmInputId}
                type="text"
                value={confirmInput}
                onChange={(e) => setConfirmInput(e.target.value)}
                placeholder={t("dryRun.confirmPlaceholder")}
                className="sw-input"
                autoComplete="off"
              />
            </div>
          )}

          {hasLockProneAppCache && (
            <div
              className="flex items-start gap-2 rounded-[7px] border px-3 py-2 text-[12px]"
              style={{
                backgroundColor: "var(--warn-soft)",
                borderColor: "var(--warn-border)",
                color: "var(--warn-fg)",
              }}
            >
              <AlertTriangle size={15} className="mt-0.5 shrink-0" aria-hidden="true" />
              <span>{t("dryRun.closeAppsNotice")}</span>
            </div>
          )}

          {report && report.blocked_skipped.length > 0 && (
            <div
              className="flex items-center gap-2 rounded-[7px] border px-3 py-2 text-[12px]"
              style={{
                backgroundColor: "var(--warn-soft)",
                borderColor: "var(--warn-border)",
                color: "var(--warn-fg)",
              }}
            >
              <ShieldAlert size={15} aria-hidden="true" />
              <span>{t("dryRun.blockedNotice", { count: report.blocked_skipped.length })}</span>
            </div>
          )}

          {report && (
            <div className="sw-raised overflow-hidden">
              <div
                className="flex items-center justify-between border-b px-3 py-2 text-[12.5px] font-semibold"
                style={{ borderColor: "var(--line-1)", color: "var(--ink-1)" }}
              >
                <span>
                  {t("dryRun.summaryLine", {
                    count: report.item_count,
                    size: totalSize,
                  })}
                </span>
              </div>
              <div className="sw-scroll max-h-[240px] divide-y divide-[var(--line-1)]">
                {report.items.map((item) => (
                  <div
                    key={item.id}
                    className="flex items-center justify-between gap-3 px-3 py-2 text-[12.5px]"
                  >
                    <div className="min-w-0 flex-1">
                      <div className="truncate font-medium" style={{ color: "var(--ink-1)" }}>
                        {item.name}
                      </div>
                      <MiddleEllipsisPath path={item.path} maxChars={58} />
                    </div>
                    <span className="tabular shrink-0 font-semibold" style={{ color: "var(--ink-1)" }}>
                      {formatBytes(item.size_bytes, locale)}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          )}

          {errorMessage && (
            <div
              role="alert"
              className="rounded-[7px] border px-3 py-2 text-[12.5px]"
              style={{
                backgroundColor: "var(--err-soft)",
                borderColor: "var(--err-border)",
                color: "var(--err-fg)",
              }}
            >
              {errorMessage}
            </div>
          )}

          <div className="flex items-center justify-end gap-2 pt-1">
            <button type="button" className="sw-btn" onClick={onClose} disabled={executing}>
              {t("app.cancel")}
            </button>
            <button
              type="button"
              disabled={
                executing || !report || report.item_count === 0 || !isPermanentUnlocked
              }
              onClick={() => onExecute(mode === "permanent" ? confirmInput.trim() : undefined)}
              className={mode === "permanent" ? "sw-btn sw-btn-err" : "sw-btn sw-btn-primary"}
            >
              {executing
                ? t("dryRun.executing")
                : mode === "permanent"
                  ? t("dryRun.executePermanent", { size: totalSize })
                  : t("dryRun.executeTrash", { size: totalSize })}
            </button>
          </div>
        </div>
      )}
    </Modal>
  );
}
