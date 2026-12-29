import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import type {
  AppConfig,
  AppLocale,
  AppView,
  CleanCategory,
  CleanMode,
  CleanReceipt,
  DryRunReport,
  ScanProfile,
  ScanProgressEvent,
  ScanSummary,
  SystemOverview,
  ThemeMode,
} from "./types/sweep";
import {
  cancelScan,
  executeCleanBatch,
  getHistory,
  getHostPlatform,
  getSettings,
  getSystemOverview,
  previewDryRun,
  revealInFileManager,
  searchItemOnWeb,
  startScan,
  updateSettings,
} from "./lib/tauri";
import { TopBar } from "./components/TopBar";
import { DryRunModal } from "./components/DryRunModal";
import { GuideModal } from "./components/GuideModal";
import {
  InteractiveTutorial,
  TUTORIAL_STORAGE_KEY,
} from "./components/InteractiveTutorial";
import { OverviewView } from "./views/OverviewView";
import { ExplorerView } from "./views/ExplorerView";
import { AiAndStoresView } from "./views/AiAndStoresView";
import { HistorySettingsView } from "./views/HistorySettingsView";

const THEME_STORAGE_KEY = "sweep.theme";
const LOCALE_STORAGE_KEY = "sweep.locale";

function readInitialTheme(): ThemeMode {
  try {
    const stored = window.localStorage.getItem(THEME_STORAGE_KEY);
    if (stored === "light" || stored === "dark") {
      return stored;
    }
  } catch {
    // Ignore storage access errors in restricted webviews.
  }
  return "dark";
}

function readInitialLocale(): AppLocale {
  try {
    const stored = window.localStorage.getItem(LOCALE_STORAGE_KEY);
    if (stored === "en" || stored === "tr") {
      return stored;
    }
  } catch {
    // Ignore storage access errors in restricted webviews.
  }
  return "en";
}

function readInitialTutorialOpen(): boolean {
  try {
    return window.localStorage.getItem(TUTORIAL_STORAGE_KEY) !== "1";
  } catch {
    return false;
  }
}

export function App() {
  const { t, i18n } = useTranslation();

  const [view, setView] = useState<AppView>("overview");
  const [explorerCategory, setExplorerCategory] = useState<CleanCategory | "all">("all");
  const [theme, setTheme] = useState<ThemeMode>(readInitialTheme);
  const [locale, setLocale] = useState<AppLocale>(readInitialLocale);

  const [overview, setOverview] = useState<SystemOverview | null>(null);
  const [config, setConfig] = useState<AppConfig>({
    dormancy_days: 14,
    workspace_roots: [],
    protected_whitelist: [],
    include_orphaned_apps: true,
    include_ai_models: true,
    scan_profile: "deep_workspace",
  });
  const [history, setHistory] = useState<CleanReceipt[]>([]);

  const [scanSummary, setScanSummary] = useState<ScanSummary | null>(null);
  const [selectedDrives, setSelectedDrives] = useState<string[]>([]);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [scanning, setScanning] = useState(false);
  const [scanProgress, setScanProgress] = useState<ScanProgressEvent | null>(null);

  const [dryRunOpen, setDryRunOpen] = useState(false);
  const [cleanMode, setCleanMode] = useState<CleanMode>("trash");
  const [dryRunReport, setDryRunReport] = useState<DryRunReport | null>(null);
  const [cleanReceipt, setCleanReceipt] = useState<CleanReceipt | null>(null);
  const [executingClean, setExecutingClean] = useState(false);
  const [cleanError, setCleanError] = useState<string | null>(null);
  const [appError, setAppError] = useState<string | null>(null);
  const [guideOpen, setGuideOpen] = useState(false);
  const [tutorialOpen, setTutorialOpen] = useState<boolean>(readInitialTutorialOpen);
  const [tutorialShowLangGate, setTutorialShowLangGate] = useState<boolean>(readInitialTutorialOpen);
  const [tutorialStep, setTutorialStep] = useState(0);

  const toErrorMessage = (err: unknown) =>
    err instanceof Error ? err.message : String(err);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, theme);
    } catch {
      // Ignore storage access errors in restricted webviews.
    }
  }, [theme]);

  useEffect(() => {
    document.documentElement.lang = locale;
    if (i18n.language !== locale) {
      void i18n.changeLanguage(locale);
    }
    try {
      window.localStorage.setItem(LOCALE_STORAGE_KEY, locale);
    } catch {
      // Ignore storage access errors in restricted webviews.
    }
  }, [locale, i18n]);

  const handleLocaleChange = (next: AppLocale) => {
    setLocale(next);
    void i18n.changeLanguage(next);
  };

  const loadInitialState = useCallback(async () => {
    try {
      const [ov, cfg, hist] = await Promise.all([
        getSystemOverview(),
        getSettings(),
        getHistory(),
      ]);
      setOverview(ov);
      setConfig(cfg);
      setHistory(hist);
    } catch (err) {
      setAppError(toErrorMessage(err));
    }
  }, []);

  useEffect(() => {
    void loadInitialState();
  }, [loadInitialState]);

  const runScanProfile = async (
    profile: ScanProfile,
    overrideConfig?: AppConfig,
    overrideDrives?: string[],
  ) => {
    const activeCfg = overrideConfig ?? config;
    const activeDrives = overrideDrives ?? selectedDrives;
    setScanning(true);
    setScanProgress(null);
    setAppError(null);
    try {
      const summary = await startScan(
        profile,
        activeCfg,
        (evt) => {
          setScanProgress(evt);
        },
        activeDrives,
      );
      setScanSummary(summary);
      const defaults = new Set<string>();
      for (const item of summary.items) {
        if (item.default_selected) {
          defaults.add(item.id);
        }
      }
      setSelectedIds(defaults);
    } catch (err) {
      setAppError(toErrorMessage(err));
    } finally {
      setScanning(false);
    }
  };

  const handleSelectAllDisks = () => {
    setSelectedDrives([]);
  };

  const handleToggleDrive = (mountPoint: string) => {
    setSelectedDrives((prev) =>
      prev.includes(mountPoint)
        ? prev.filter((d) => d !== mountPoint)
        : [...prev, mountPoint],
    );
  };

  const handleScanDisk = (mountPoint: string) => {
    const next = [mountPoint];
    setSelectedDrives(next);
    void runScanProfile("deep_workspace", undefined, next);
  };

  const handleDismissTutorial = () => {
    setTutorialOpen(false);
    try {
      window.localStorage.setItem(TUTORIAL_STORAGE_KEY, "1");
    } catch {
      // Ignore storage access errors in restricted webviews.
    }
  };

  const handleTutorialStepChange = (nextStep: number) => {
    setTutorialStep(nextStep);
    if (nextStep === 1) {
      setView("overview");
    } else if (nextStep >= 2) {
      setExplorerCategory("all");
      setView("explorer");
      if (!scanSummary && !scanning) {
        void runScanProfile("deep_workspace", undefined, selectedDrives);
      }
    }
  };

  const handleStartTour = () => {
    setTutorialShowLangGate(false);
    setTutorialStep(0);
    setTutorialOpen(true);
  };

  const handleCancelScan = async () => {
    try {
      await cancelScan();
    } catch (err) {
      setAppError(toErrorMessage(err));
    }
  };

  const handleToggleItem = (id: string) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  };

  const handleSetCategorySelected = (category: CleanCategory | "all", select: boolean) => {
    if (!scanSummary) {
      return;
    }
    setSelectedIds((prev) => {
      const next = new Set(prev);
      for (const item of scanSummary.items) {
        if (category === "all" || item.category === category) {
          if (select) {
            next.add(item.id);
          } else {
            next.delete(item.id);
          }
        }
      }
      return next;
    });
  };

  const handleSelectSafeOnly = () => {
    if (!scanSummary) {
      return;
    }
    const safe = new Set<string>();
    for (const item of scanSummary.items) {
      if (item.default_selected && item.risk_tier === "safe") {
        safe.add(item.id);
      }
    }
    setSelectedIds(safe);
  };

  const handleDormancyDaysChange = async (days: number) => {
    try {
      setAppError(null);
      const updated = await updateSettings({ ...config, dormancy_days: days });
      setConfig(updated);
      if (scanSummary) {
        await runScanProfile(scanSummary.profile, updated);
      }
    } catch (err) {
      setAppError(toErrorMessage(err));
    }
  };

  const handleOpenDryRun = async () => {
    if (!scanSummary) {
      return;
    }
    setCleanReceipt(null);
    setCleanError(null);
    setCleanMode("trash");
    try {
      const report = await previewDryRun(
        scanSummary.items,
        Array.from(selectedIds),
        "trash",
        config,
      );
      setDryRunReport(report);
      setDryRunOpen(true);
    } catch (err) {
      setAppError(toErrorMessage(err));
    }
  };

  const handleDryRunModeChange = async (nextMode: CleanMode) => {
    setCleanMode(nextMode);
    setCleanError(null);
    if (!scanSummary) {
      return;
    }
    try {
      const report = await previewDryRun(
        scanSummary.items,
        Array.from(selectedIds),
        nextMode,
        config,
      );
      setDryRunReport(report);
    } catch (err) {
      setCleanError(toErrorMessage(err));
    }
  };

  const handleRevealPath = async (path: string) => {
    try {
      setAppError(null);
      await revealInFileManager(path);
    } catch (err) {
      setAppError(toErrorMessage(err));
    }
  };

  const handleSearchWeb = async (itemName: string) => {
    try {
      setAppError(null);
      await searchItemOnWeb(itemName, locale);
    } catch (err) {
      setAppError(toErrorMessage(err));
    }
  };

  const handleExecuteClean = async (confirmToken?: string) => {
    if (!scanSummary) {
      return;
    }
    setExecutingClean(true);
    setCleanError(null);
    try {
      const receipt = await executeCleanBatch(
        scanSummary.items,
        Array.from(selectedIds),
        cleanMode,
        confirmToken,
        config,
      );
      setCleanReceipt(receipt);
      const cleanedIds = new Set(receipt.items.map((i) => i.id));
      const remaining = scanSummary.items.filter((i) => !cleanedIds.has(i.id));
      const categoryTotals: ScanSummary["category_totals"] = {};
      let totalBytes = 0;
      for (const item of remaining) {
        totalBytes += item.size_bytes;
        categoryTotals[item.category] = (categoryTotals[item.category] ?? 0) + item.size_bytes;
      }
      setScanSummary({
        ...scanSummary,
        items: remaining,
        item_count: remaining.length,
        total_bytes: totalBytes,
        category_totals: categoryTotals,
      });
      setSelectedIds((prev) => {
        const next = new Set(prev);
        for (const id of cleanedIds) {
          next.delete(id);
        }
        return next;
      });
      await loadInitialState();
    } catch (err) {
      setCleanError(err instanceof Error ? err.message : String(err));
    } finally {
      setExecutingClean(false);
    }
  };

  const handleSaveConfig = async (next: AppConfig) => {
    try {
      setAppError(null);
      const saved = await updateSettings(next);
      setConfig(saved);
    } catch (err) {
      setAppError(toErrorMessage(err));
      throw err;
    }
  };

  const activeItems = scanSummary?.items ?? [];
  const activePlatform = overview?.platform ?? getHostPlatform();

  return (
    <div
      className="flex h-full min-h-[100dvh] flex-col overflow-hidden"
      style={{ backgroundColor: "var(--bg-app)" }}
    >
      <a
        href="#main-content"
        className="sr-only focus:not-sr-only focus:fixed focus:left-3 focus:top-3 focus:z-[60] focus:rounded-[7px] focus:px-3 focus:py-2 focus:text-[12.5px] focus:font-semibold"
        style={{
          backgroundColor: "var(--acc-bg)",
          color: "var(--acc-on-bg)",
        }}
      >
        {t("app.skipToContent")}
      </a>

      <TopBar
        overview={overview}
        view={view}
        discoveredCount={activeItems.length}
        theme={theme}
        locale={locale}
        onViewChange={setView}
        onThemeToggle={() => setTheme((prev) => (prev === "dark" ? "light" : "dark"))}
        onLocaleChange={handleLocaleChange}
        onOpenGuide={() => setGuideOpen(true)}
        onStartTour={handleStartTour}
      />

      {appError && (
        <div
          role="alert"
          className="flex shrink-0 items-center justify-between gap-3 border-b px-4 py-2 text-[12.5px]"
          style={{
            backgroundColor: "var(--err-soft)",
            borderColor: "var(--err-border)",
            color: "var(--err-fg)",
          }}
        >
          <span className="min-w-0 truncate">{t("app.errorBanner", { message: appError })}</span>
          <button
            type="button"
            className="sw-btn sw-btn-ghost sw-btn-xs shrink-0"
            onClick={() => setAppError(null)}
            aria-label={t("app.dismissError")}
          >
            <X size={14} aria-hidden="true" />
          </button>
        </div>
      )}

      <main id="main-content" tabIndex={-1} className="min-h-0 flex-1 overflow-hidden">
        {view === "overview" && (
          <OverviewView
            overview={overview}
            scanSummary={scanSummary}
            scanning={scanning}
            scanProgress={scanProgress}
            locale={locale}
            selectedDrives={selectedDrives}
            onSelectAllDisks={handleSelectAllDisks}
            onToggleDrive={handleToggleDrive}
            onScanDisk={handleScanDisk}
            onStartScan={(profile) => void runScanProfile(profile)}
            onCancelScan={() => void handleCancelScan()}
            onOpenExplorer={() => {
              setExplorerCategory("all");
              setView("explorer");
            }}
            onInspectCategory={(category) => {
              setExplorerCategory(category);
              setView("explorer");
            }}
          />
        )}

        {view === "explorer" && (
          <ExplorerView
            items={activeItems}
            selectedIds={selectedIds}
            dormancyDays={config.dormancy_days}
            locale={locale}
            activeCategory={explorerCategory}
            onCategoryChange={setExplorerCategory}
            onToggleItem={handleToggleItem}
            onSetCategorySelected={handleSetCategorySelected}
            onSelectSafeOnly={handleSelectSafeOnly}
            onClearSelection={() => setSelectedIds(new Set())}
            onDormancyDaysChange={(d) => void handleDormancyDaysChange(d)}
            onRevealPath={(path) => void handleRevealPath(path)}
            onSearchWeb={(name) => void handleSearchWeb(name)}
            onOpenDryRun={() => void handleOpenDryRun()}
            onRunDeepScan={() => void runScanProfile("deep_workspace")}
          />
        )}

        {view === "ai_stores" && (
          <AiAndStoresView
            items={activeItems}
            selectedIds={selectedIds}
            dormancyDays={config.dormancy_days}
            locale={locale}
            onToggleItem={handleToggleItem}
            onRevealPath={(path) => void handleRevealPath(path)}
            onSearchWeb={(name) => void handleSearchWeb(name)}
            onOpenDryRun={() => void handleOpenDryRun()}
          />
        )}

        {view === "history_settings" && (
          <HistorySettingsView
            history={history}
            config={config}
            locale={locale}
            onSaveConfig={handleSaveConfig}
          />
        )}
      </main>

      <DryRunModal
        open={dryRunOpen}
        onClose={() => setDryRunOpen(false)}
        platform={activePlatform}
        locale={locale}
        mode={cleanMode}
        onModeChange={(m) => void handleDryRunModeChange(m)}
        report={dryRunReport}
        receipt={cleanReceipt}
        executing={executingClean}
        errorMessage={cleanError}
        onExecute={(token) => void handleExecuteClean(token)}
      />

      <GuideModal open={guideOpen} onClose={() => setGuideOpen(false)} />

      <InteractiveTutorial
        open={tutorialOpen}
        showLanguageGate={tutorialShowLangGate}
        locale={locale}
        onLocaleChange={(next) => void handleLocaleChange(next)}
        step={tutorialStep}
        dormancyDays={config.dormancy_days}
        onStepChange={handleTutorialStepChange}
        onDismiss={() => {
          setTutorialShowLangGate(false);
          handleDismissTutorial();
        }}
      />
    </div>
  );
}
