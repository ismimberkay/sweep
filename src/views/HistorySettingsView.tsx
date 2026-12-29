import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  AlertCircle,
  ArrowUpCircle,
  CheckCircle2,
  ExternalLink,
  FolderPlus,
  History,
  Info,
  Lock,
  Plus,
  RefreshCw,
  Save,
  ShieldAlert,
  Trash2,
} from "lucide-react";
import type { AppConfig, AppLocale, CleanReceipt, UpdateCheckResult } from "../types/sweep";
import { formatBytes, formatDateTime } from "../lib/format";
import {
  APP_VERSION,
  checkForUpdates,
  isTauriRuntime,
  openReleaseUrl,
  pickDirectoryDialog,
} from "../lib/tauri";
import { MiddleEllipsisPath } from "../components/MiddleEllipsisPath";

export interface HistorySettingsViewProps {
  history: CleanReceipt[];
  config: AppConfig;
  locale: AppLocale;
  onSaveConfig: (next: AppConfig) => Promise<void>;
}

export function HistorySettingsView({
  history,
  config,
  locale,
  onSaveConfig,
}: HistorySettingsViewProps) {
  const { t } = useTranslation();
  const [draft, setDraft] = useState<AppConfig>(config);
  const [workspaceInput, setWorkspaceInput] = useState("");
  const [whitelistInput, setWhitelistInput] = useState("");
  const [savedNotice, setSavedNotice] = useState(false);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);
  const [openReleaseError, setOpenReleaseError] = useState<string | null>(null);
  const saveTimerRef = useRef<number | null>(null);
  const mountedRef = useRef(true);

  useEffect(() => {
    setDraft(config);
  }, [config]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      if (saveTimerRef.current !== null) {
        window.clearTimeout(saveTimerRef.current);
      }
    };
  }, []);

  const handleCheckUpdates = async () => {
    setCheckingUpdates(true);
    setOpenReleaseError(null);
    try {
      const result = await checkForUpdates();
      if (mountedRef.current) {
        setUpdateResult(result);
      }
    } catch (err) {
      if (mountedRef.current) {
        setUpdateResult({
          status: "error",
          currentVersion: APP_VERSION,
          latestVersion: null,
          releaseUrl: null,
          publishedAt: null,
          message: err instanceof Error ? err.message : String(err),
        });
      }
    } finally {
      if (mountedRef.current) {
        setCheckingUpdates(false);
      }
    }
  };

  const handleOpenRelease = async (url: string) => {
    setOpenReleaseError(null);
    try {
      await openReleaseUrl(url);
    } catch (err) {
      if (mountedRef.current) {
        setOpenReleaseError(err instanceof Error ? err.message : String(err));
      }
    }
  };

  const addWorkspace = (value: string) => {
    const trimmed = value.trim();
    if (!trimmed || draft.workspace_roots.includes(trimmed)) {
      return;
    }
    setDraft((prev) => ({
      ...prev,
      workspace_roots: [...prev.workspace_roots, trimmed],
    }));
    setWorkspaceInput("");
  };

  const addWhitelist = (value: string) => {
    const trimmed = value.trim();
    if (!trimmed || draft.protected_whitelist.includes(trimmed)) {
      return;
    }
    setDraft((prev) => ({
      ...prev,
      protected_whitelist: [...prev.protected_whitelist, trimmed],
    }));
    setWhitelistInput("");
  };

  const handleSave = async () => {
    await onSaveConfig(draft);
    setSavedNotice(true);
    if (saveTimerRef.current !== null) {
      window.clearTimeout(saveTimerRef.current);
    }
    saveTimerRef.current = window.setTimeout(() => {
      setSavedNotice(false);
      saveTimerRef.current = null;
    }, 2600);
  };

  return (
    <div className="sw-scroll h-full space-y-5 p-5">
      <div>
        <h1 className="text-[20px] font-semibold" style={{ color: "var(--ink-1)" }}>
          {t("historySettings.title")}
        </h1>
        <p className="mt-1 text-[13px]" style={{ color: "var(--ink-2)" }}>
          {t("historySettings.subtitle")}
        </p>
      </div>

      <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
        <section className="sw-panel space-y-4 p-4">
          <div className="flex items-center gap-2">
            <Lock size={15} style={{ color: "var(--acc-fg)" }} aria-hidden="true" />
            <h2 className="text-[15px] font-semibold" style={{ color: "var(--ink-1)" }}>
              {t("historySettings.workspacesTitle")}
            </h2>
          </div>
          <p className="text-[12.5px]" style={{ color: "var(--ink-2)" }}>
            {t("historySettings.workspacesDesc")}
          </p>

          <div className="flex gap-2">
            <input
              type="text"
              value={workspaceInput}
              onChange={(e) => setWorkspaceInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  addWorkspace(workspaceInput);
                }
              }}
              placeholder={t("historySettings.addWorkspacePlaceholder")}
              aria-label={t("historySettings.addWorkspacePlaceholder")}
              className="sw-input flex-1"
            />
            <button
              type="button"
              className="sw-btn"
              onClick={() => addWorkspace(workspaceInput)}
            >
              <Plus size={14} aria-hidden="true" />
              <span>{t("historySettings.addWorkspace")}</span>
            </button>
            {isTauriRuntime() && (
              <button
                type="button"
                className="sw-btn"
                onClick={async () => {
                  const chosen = await pickDirectoryDialog();
                  if (chosen) {
                    addWorkspace(chosen);
                  }
                }}
              >
                <FolderPlus size={14} aria-hidden="true" />
                <span>{t("historySettings.pickFolder")}</span>
              </button>
            )}
          </div>

          <ul className="space-y-1.5">
            {draft.workspace_roots.map((root) => (
              <li
                key={root}
                className="sw-raised flex items-center justify-between gap-2 px-3 py-2"
              >
                <MiddleEllipsisPath path={root} maxChars={54} />
                <button
                  type="button"
                  className="sw-btn sw-btn-ghost sw-btn-xs"
                  aria-label={t("historySettings.removePath", { path: root })}
                  onClick={() =>
                    setDraft((prev) => ({
                      ...prev,
                      workspace_roots: prev.workspace_roots.filter((p) => p !== root),
                    }))
                  }
                >
                  <Trash2 size={13} aria-hidden="true" />
                </button>
              </li>
            ))}
          </ul>

          <div className="border-t pt-3" style={{ borderColor: "var(--line-1)" }}>
            <h3 className="text-[14px] font-semibold" style={{ color: "var(--ink-1)" }}>
              {t("historySettings.whitelistTitle")}
            </h3>
            <p className="mt-1 text-[12px]" style={{ color: "var(--ink-2)" }}>
              {t("historySettings.whitelistDesc")}
            </p>

            <div className="mt-2.5 flex gap-2">
              <input
                type="text"
                value={whitelistInput}
                onChange={(e) => setWhitelistInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    addWhitelist(whitelistInput);
                  }
                }}
                placeholder={t("historySettings.addWhitelistPlaceholder")}
                aria-label={t("historySettings.addWhitelistPlaceholder")}
                className="sw-input flex-1"
              />
              <button
                type="button"
                className="sw-btn"
                onClick={() => addWhitelist(whitelistInput)}
              >
                <Plus size={14} aria-hidden="true" />
                <span>{t("historySettings.addWhitelist")}</span>
              </button>
            </div>

            <ul className="mt-2 space-y-1.5">
              {draft.protected_whitelist.map((path) => (
                <li
                  key={path}
                  className="sw-raised flex items-center justify-between gap-2 px-3 py-2"
                >
                  <MiddleEllipsisPath path={path} maxChars={54} />
                  <button
                    type="button"
                    className="sw-btn sw-btn-ghost sw-btn-xs"
                    aria-label={t("historySettings.removePath", { path })}
                    onClick={() =>
                      setDraft((prev) => ({
                        ...prev,
                        protected_whitelist: prev.protected_whitelist.filter((p) => p !== path),
                      }))
                    }
                  >
                    <Trash2 size={13} aria-hidden="true" />
                  </button>
                </li>
              ))}
            </ul>
          </div>

          <div className="space-y-2.5 border-t pt-3" style={{ borderColor: "var(--line-1)" }}>
            <div className="flex items-center justify-between gap-2">
              <label htmlFor="dormancy-default" className="text-[12.5px] font-medium">
                {t("historySettings.dormancySetting")}
              </label>
              <select
                id="dormancy-default"
                value={draft.dormancy_days}
                onChange={(e) =>
                  setDraft((prev) => ({ ...prev, dormancy_days: Number(e.target.value) }))
                }
                className="sw-input w-auto"
              >
                {[7, 14, 30, 60].map((d) => (
                  <option key={d} value={d}>
                    {t("explorer.dormancyOption", { days: d })}
                  </option>
                ))}
              </select>
            </div>

            <label className="flex cursor-pointer items-center gap-2 text-[12.5px]">
              <input
                type="checkbox"
                checked={draft.include_orphaned_apps}
                onChange={(e) =>
                  setDraft((prev) => ({ ...prev, include_orphaned_apps: e.target.checked }))
                }
                className="h-4 w-4 accent-[var(--acc-bg)]"
              />
              <span>{t("historySettings.includeOrphans")}</span>
            </label>

            <label className="flex cursor-pointer items-center gap-2 text-[12.5px]">
              <input
                type="checkbox"
                checked={draft.include_ai_models}
                onChange={(e) =>
                  setDraft((prev) => ({ ...prev, include_ai_models: e.target.checked }))
                }
                className="h-4 w-4 accent-[var(--acc-bg)]"
              />
              <span>{t("historySettings.includeAi")}</span>
            </label>

            <div className="flex items-center justify-between pt-2">
              <div aria-live="polite" className="text-[12px]" style={{ color: "var(--ok-fg)" }}>
                {savedNotice && t("historySettings.savedToast")}
              </div>
              <button type="button" className="sw-btn sw-btn-primary" onClick={handleSave}>
                <Save size={14} aria-hidden="true" />
                <span>{t("historySettings.saveSettings")}</span>
              </button>
            </div>
          </div>
        </section>

        <section className="sw-panel space-y-3 p-4">
          <div className="flex items-center gap-2">
            <History size={15} style={{ color: "var(--acc-fg)" }} aria-hidden="true" />
            <h2 className="text-[15px] font-semibold" style={{ color: "var(--ink-1)" }}>
              {t("historySettings.historyTitle")}
            </h2>
          </div>

          {history.length === 0 ? (
            <p className="text-[12.5px]" style={{ color: "var(--ink-3)" }}>
              {t("historySettings.emptyHistory")}
            </p>
          ) : (
            <div className="space-y-2.5">
              {history.map((session) => (
                <div key={session.session_id} className="sw-raised space-y-1.5 p-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="text-[13px] font-semibold tabular" style={{ color: "var(--ink-1)" }}>
                      {t("historySettings.sessionFreed", {
                        size: formatBytes(session.freed_bytes, locale),
                        count: session.cleaned_count,
                      })}
                    </span>
                    <div className="flex items-center gap-1.5">
                      <span
                        className={
                          session.mode === "trash"
                            ? "sw-badge sw-badge-ok"
                            : "sw-badge sw-badge-err"
                        }
                      >
                        {session.mode === "trash"
                          ? t("historySettings.modeTrash")
                          : t("historySettings.modePermanent")}
                      </span>
                      <span className="sw-badge sw-badge-neutral">
                        {t(`platforms.${session.platform}`)}
                      </span>
                    </div>
                  </div>
                  <div className="flex items-center justify-between text-[11.5px]" style={{ color: "var(--ink-3)" }}>
                    <span>{formatDateTime(session.timestamp_utc, locale)}</span>
                    {session.skipped_items.length > 0 && (
                      <span style={{ color: "var(--warn-fg)" }}>
                        {t("historySettings.skippedCount", {
                          count: session.skipped_items.length,
                        })}
                      </span>
                    )}
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>

        <section className="sw-panel space-y-3 p-4 xl:col-span-2">
          <div className="flex items-center gap-2">
            <ShieldAlert size={15} style={{ color: "var(--warn-fg)" }} aria-hidden="true" />
            <h2 className="text-[15px] font-semibold" style={{ color: "var(--ink-1)" }}>
              {t("historySettings.excludedTitle")}
            </h2>
          </div>
          <p className="text-[12.5px]" style={{ color: "var(--ink-2)" }}>
            {t("historySettings.excludedDesc")}
          </p>
          <div className="grid grid-cols-1 gap-2.5 md:grid-cols-2 xl:grid-cols-3">
            {(
              [
                "prefetch",
                "installer",
                "rustupToolchains",
                "gameShaders",
                "electronStorage",
              ] as const
            ).map((key) => (
              <div key={key} className="sw-raised space-y-1 p-3">
                <div className="flex items-center justify-between gap-2">
                  <span
                    className="font-mono text-[12px] font-semibold"
                    style={{ color: "var(--ink-1)" }}
                  >
                    {t(`historySettings.excludedItems.${key}.name`)}
                  </span>
                  <span className="sw-badge sw-badge-neutral shrink-0">
                    {t("historySettings.excludedBadge")}
                  </span>
                </div>
                <p className="text-[12px]" style={{ color: "var(--ink-2)" }}>
                  {t(`historySettings.excludedItems.${key}.reason`)}
                </p>
              </div>
            ))}
          </div>
        </section>

        <section className="sw-panel space-y-3 p-4 xl:col-span-2">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div className="space-y-1">
              <div className="flex items-center gap-2">
                <RefreshCw size={15} style={{ color: "var(--acc-fg)" }} aria-hidden="true" />
                <h2 className="text-[15px] font-semibold" style={{ color: "var(--ink-1)" }}>
                  {t("historySettings.updates.title")}
                </h2>
                <span className="sw-badge sw-badge-neutral font-mono tabular">
                  {t("historySettings.updates.currentVersion", {
                    version: updateResult?.currentVersion ?? APP_VERSION,
                  })}
                </span>
              </div>
              <p className="text-[12.5px]" style={{ color: "var(--ink-2)" }}>
                {t("historySettings.updates.subtitle")}
              </p>
            </div>
            <button
              type="button"
              className="sw-btn"
              disabled={checkingUpdates}
              onClick={handleCheckUpdates}
            >
              <RefreshCw
                size={14}
                className={checkingUpdates ? "animate-spin" : undefined}
                aria-hidden="true"
              />
              <span>
                {checkingUpdates
                  ? t("historySettings.updates.checking")
                  : t("historySettings.updates.checkButton")}
              </span>
            </button>
          </div>

          <div aria-live="polite" className="space-y-2">
            {updateResult && (
              <div className="sw-raised flex flex-wrap items-center justify-between gap-3 p-3">
                <div className="space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    {updateResult.status === "up_to_date" && (
                      <span className="sw-badge sw-badge-ok">
                        <CheckCircle2 size={12} aria-hidden="true" />
                        <span>{t("historySettings.updates.upToDate")}</span>
                      </span>
                    )}
                    {updateResult.status === "update_available" && (
                      <span className="sw-badge sw-badge-acc">
                        <ArrowUpCircle size={12} aria-hidden="true" />
                        <span>{t("historySettings.updates.updateAvailable")}</span>
                      </span>
                    )}
                    {updateResult.status === "no_release" && (
                      <span className="sw-badge sw-badge-neutral">
                        <Info size={12} aria-hidden="true" />
                        <span>{t("historySettings.updates.noRelease")}</span>
                      </span>
                    )}
                    {updateResult.status === "error" && (
                      <span className="sw-badge sw-badge-err">
                        <AlertCircle size={12} aria-hidden="true" />
                        <span>{t("historySettings.updates.error")}</span>
                      </span>
                    )}
                    {updateResult.publishedAt && (
                      <span className="text-[11.5px]" style={{ color: "var(--ink-3)" }}>
                        {t("historySettings.updates.publishedAt", {
                          date: formatDateTime(updateResult.publishedAt, locale),
                        })}
                      </span>
                    )}
                  </div>
                  <p className="text-[12.5px]" style={{ color: "var(--ink-2)" }}>
                    {updateResult.status === "up_to_date"
                      ? t("historySettings.updates.upToDateDesc", {
                          version: updateResult.currentVersion,
                        })
                      : updateResult.status === "update_available"
                        ? t("historySettings.updates.updateAvailableDesc", {
                            latest: updateResult.latestVersion ?? "",
                            current: updateResult.currentVersion,
                          })
                        : updateResult.status === "no_release"
                          ? t("historySettings.updates.noReleaseDesc")
                          : updateResult.message}
                  </p>
                </div>

                {updateResult.status === "update_available" && updateResult.releaseUrl && (
                  <button
                    type="button"
                    className="sw-btn sw-btn-soft-acc sw-btn-sm shrink-0"
                    onClick={() => handleOpenRelease(updateResult.releaseUrl!)}
                  >
                    <ExternalLink size={13} aria-hidden="true" />
                    <span>{t("historySettings.updates.openRelease")}</span>
                  </button>
                )}
              </div>
            )}

            {openReleaseError && (
              <p className="text-[12px]" style={{ color: "var(--err-fg)" }}>
                {t("historySettings.updates.openReleaseError", { message: openReleaseError })}
              </p>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}
