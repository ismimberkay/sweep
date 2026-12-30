import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import i18n from "../i18n";
import { App } from "../App";
import { TopBar } from "../components/TopBar";
import { DryRunModal } from "../components/DryRunModal";
import { OverviewView } from "../views/OverviewView";
import { ExplorerView } from "../views/ExplorerView";
import { AiAndStoresView } from "../views/AiAndStoresView";
import { HistorySettingsView } from "../views/HistorySettingsView";
import { searchItemOnWeb } from "../lib/tauri";
import type {
  AppConfig,
  CleanReceipt,
  DryRunReport,
  ScanItem,
  ScanSummary,
  SystemOverview,
} from "../types/sweep";

const SAMPLE_OVERVIEW: SystemOverview = {
  platform: "windows",
  os_name: "Windows",
  os_version: "11 Pro",
  arch: "x86_64",
  hostname: "QA-HOST",
  cpu_brand: "Ryzen 5 5600",
  total_memory_bytes: 34_359_738_368,
  disks: [
    {
      mount_point: "C:\\",
      name: "System",
      total_bytes: 1_000_000_000_000,
      available_bytes: 400_000_000_000,
      used_bytes: 600_000_000_000,
      file_system: "NTFS",
    },
  ],
  lifetime_reclaimed_bytes: 2_147_483_648,
  active_rules_count: 22,
  platform_rules: [
    { platform: "windows", rule_count: 8, highlights: ["%TEMP%", "D3DSCache"] },
    { platform: "macos", rule_count: 7, highlights: ["~/Library/Caches", "DerivedData"] },
    { platform: "linux", rule_count: 6, highlights: ["~/.cache/thumbnails", "Mesa"] },
  ],
};

const SAMPLE_ITEMS: ScanItem[] = [
  {
    id: "temp-1",
    name: "Windows Temp",
    path: "C:\\Users\\qa\\AppData\\Local\\Temp",
    category: "system_temp",
    risk_tier: "safe",
    size_bytes: 1_048_576,
    file_count: 10,
    modified_days_ago: 12,
    git_status: "not_repo",
    platform: "windows",
    default_selected: true,
    reason: "OS temp folder",
    rule_id: "win.temp",
  },
  {
    id: "dev-dormant",
    name: "old-cli / target",
    path: "C:\\dev-local\\old-cli\\target",
    category: "dev_artifact",
    risk_tier: "safe",
    size_bytes: 4_194_304,
    file_count: 220,
    modified_days_ago: 45,
    git_status: "dormant_clean",
    platform: "windows",
    default_selected: true,
    reason: "Dormant for 45d",
    rule_id: "dev.rust.target",
  },
  {
    id: "dev-dirty",
    name: "wip-app / node_modules",
    path: "C:\\dev-local\\wip-app\\node_modules",
    category: "dev_artifact",
    risk_tier: "review_recommended",
    size_bytes: 2_097_152,
    file_count: 180,
    modified_days_ago: 2,
    git_status: "dirty_git",
    platform: "windows",
    default_selected: false,
    reason: "Uncommitted Git edits",
    rule_id: "dev.node.modules",
  },
  {
    id: "store-cargo",
    name: "Cargo Registry Cache",
    path: "C:\\Users\\qa\\.cargo\\registry\\cache",
    category: "package_store",
    risk_tier: "safe",
    size_bytes: 3_145_728,
    file_count: 50,
    modified_days_ago: 18,
    git_status: "not_repo",
    platform: "windows",
    default_selected: true,
    reason: "Cached crate archives",
    rule_id: "store.cargo.registry",
  },
  {
    id: "ai-hf",
    name: "Hugging Face · Qwen/Qwen2.5-7B",
    path: "C:\\Users\\qa\\.cache\\huggingface\\hub\\models--Qwen--Qwen2.5-7B",
    category: "ai_model",
    risk_tier: "large_asset",
    size_bytes: 10_737_418_240,
    file_count: 8,
    modified_days_ago: 30,
    git_status: "not_repo",
    platform: "windows",
    default_selected: false,
    reason: "Local model weights",
    rule_id: "ai.huggingface.model",
  },
];

const SAMPLE_SUMMARY: ScanSummary = {
  scan_id: "scan-1",
  platform: "windows",
  profile: "deep_workspace",
  total_bytes: SAMPLE_ITEMS.reduce((a, b) => a + b.size_bytes, 0),
  selected_bytes: 8_388_608,
  item_count: SAMPLE_ITEMS.length,
  category_totals: {
    system_temp: 1_048_576,
    dev_artifact: 6_291_456,
    package_store: 3_145_728,
    ai_model: 10_737_418_240,
  },
  items: SAMPLE_ITEMS,
  duration_ms: 42,
  cancelled: false,
};

beforeEach(async () => {
  window.localStorage.clear();
  window.localStorage.setItem("sweep.tutorialSeen.v2", "1");
  await i18n.changeLanguage("en");
});

describe("OverviewView", () => {
  it("renders host-OS-only Active System Scan Scope (no macOS/Linux clutter) and scan breakdown", () => {
    const onStartScan = vi.fn();
    const onCancelScan = vi.fn();
    const onOpenExplorer = vi.fn();

    const { rerender } = render(
      <OverviewView
        overview={SAMPLE_OVERVIEW}
        scanSummary={null}
        scanning={false}
        scanProgress={null}
        locale="en"
        onStartScan={onStartScan}
        onCancelScan={onCancelScan}
        onOpenExplorer={onOpenExplorer}
      />,
    );

    expect(screen.getByText("Active System Scan Scope")).toBeInTheDocument();
    expect(screen.getByText("C:\\")).toBeInTheDocument();
    expect(screen.getByText("22 active rules")).toBeInTheDocument();
    expect(screen.getByText("%TEMP%")).toBeInTheDocument();

    // Foreign OS rules must NEVER be shown
    expect(screen.queryByText("~/Library/Caches")).not.toBeInTheDocument();
    expect(screen.queryByText("~/.cache/thumbnails")).not.toBeInTheDocument();
    expect(screen.queryByText(/Cross-Platform/i)).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Quick System Sweep/i }));
    expect(onStartScan).toHaveBeenCalledWith("quick_system");

    fireEvent.click(screen.getByRole("button", { name: /Deep Workspace Sweep/i }));
    expect(onStartScan).toHaveBeenCalledWith("deep_workspace");

    rerender(
      <OverviewView
        overview={SAMPLE_OVERVIEW}
        scanSummary={SAMPLE_SUMMARY}
        scanning={true}
        scanProgress={{
          phase: "dev_workspaces",
          scanned_paths: 12,
          found_items: 5,
          found_bytes: 1_048_576,
          current_target: "Developer artifacts",
        }}
        locale="en"
        onStartScan={onStartScan}
        onCancelScan={onCancelScan}
        onOpenExplorer={onOpenExplorer}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: /Stop Sweep/i }));
    expect(onCancelScan).toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: /Inspect in Explorer/i }));
    expect(onOpenExplorer).toHaveBeenCalled();
  });

  it("supports clickable Category Allocation Ribbon chips and localized scan phases in TR", async () => {
    await i18n.changeLanguage("tr");
    const onInspectCategory = vi.fn();

    render(
      <OverviewView
        overview={SAMPLE_OVERVIEW}
        scanSummary={SAMPLE_SUMMARY}
        scanning={true}
        scanProgress={{
          phase: "dev_workspaces",
          scanned_paths: 12,
          found_items: 5,
          found_bytes: 1_048_576,
          current_target: "Developer artifacts",
        }}
        locale="tr"
        onStartScan={vi.fn()}
        onCancelScan={vi.fn()}
        onOpenExplorer={vi.fn()}
        onInspectCategory={onInspectCategory}
      />,
    );

    expect(screen.getByText(/Taranıyor \(geliştirici çalışma alanları\)…/)).toBeInTheDocument();
    const chip = screen.getByRole("button", {
      name: /Gezgini Geliştirici Çıktıları kategorisine göre filtrele/i,
    });
    fireEvent.click(chip);
    expect(onInspectCategory).toHaveBeenCalledWith("dev_artifact");
  });
});

describe("ExplorerView", () => {
  it("supports search filtering, Ctrl+F focus, risk/dormancy pills, TriState toggle, and Search on Web action", () => {
    const onSetCategorySelected = vi.fn();
    const onDormancyDaysChange = vi.fn();
    const onOpenDryRun = vi.fn();
    const onRevealPath = vi.fn();
    const onSearchWeb = vi.fn();

    render(
      <ExplorerView
        items={SAMPLE_ITEMS}
        selectedIds={new Set(["temp-1", "dev-dormant"])}
        dormancyDays={14}
        locale="en"
        onToggleItem={vi.fn()}
        onSetCategorySelected={onSetCategorySelected}
        onSelectSafeOnly={vi.fn()}
        onClearSelection={vi.fn()}
        onDormancyDaysChange={onDormancyDaysChange}
        onRevealPath={onRevealPath}
        onSearchWeb={onSearchWeb}
        onOpenDryRun={onOpenDryRun}
        onRunDeepScan={vi.fn()}
      />,
    );

    const searchInput = screen.getByPlaceholderText(/Filter by name, path, or rule/i);
    fireEvent.keyDown(window, { key: "f", ctrlKey: true });
    expect(document.activeElement).toBe(searchInput);

    // Search filter narrows rows
    fireEvent.change(searchInput, { target: { value: "wip-app" } });
    expect(screen.getByText("wip-app / node_modules")).toBeInTheDocument();
    expect(screen.queryByText("Windows Temp")).not.toBeInTheDocument();

    // Clear search and test Risk filter pills
    fireEvent.change(searchInput, { target: { value: "" } });
    const riskGroup = screen.getByRole("group", { name: "All Risks" });
    fireEvent.click(within(riskGroup).getByRole("button", { name: "Large Asset" }));
    expect(screen.getByText("Hugging Face · Qwen/Qwen2.5-7B")).toBeInTheDocument();
    expect(screen.queryByText("Windows Temp")).not.toBeInTheDocument();

    // Reset risk filter to All Risks
    fireEvent.click(within(riskGroup).getByRole("button", { name: "All Risks" }));

    // Dormancy pill callback & age filtering
    const dormancyGroup = screen.getByRole("group", { name: "Dormancy" });
    fireEvent.click(within(dormancyGroup).getByRole("button", { name: "30d" }));
    expect(onDormancyDaysChange).toHaveBeenCalledWith(30);
    expect(screen.getByText("old-cli / target")).toBeInTheDocument();
    expect(screen.getByText("Hugging Face · Qwen/Qwen2.5-7B")).toBeInTheDocument();
    expect(screen.queryByText("Windows Temp")).not.toBeInTheDocument();
    expect(screen.queryByText("wip-app / node_modules")).not.toBeInTheDocument();

    // Reset dormancy filter back to All
    fireEvent.click(within(dormancyGroup).getByRole("button", { name: "All" }));
    expect(screen.getByText("Windows Temp")).toBeInTheDocument();

    // Size sorting defaults to descending (largest first) and toggles to ascending
    const getRowOrder = () =>
      screen
        .getAllByRole("row")
        .slice(1)
        .map((row) => row.textContent ?? "");
    expect(getRowOrder()[0]).toContain("Hugging Face · Qwen/Qwen2.5-7B");
    fireEvent.click(screen.getByRole("button", { name: /Sort by size \(smallest first\)/i }));
    expect(getRowOrder()[0]).toContain("Windows Temp");
    fireEvent.click(screen.getByRole("button", { name: /Sort by size \(largest first\)/i }));
    expect(getRowOrder()[0]).toContain("Hugging Face · Qwen/Qwen2.5-7B");

    // Reveal Folder & Search on Web pair on Windows Temp row
    fireEvent.click(screen.getByRole("button", { name: "Reveal folder: Windows Temp" }));
    expect(onRevealPath).toHaveBeenCalledWith("C:\\Users\\qa\\AppData\\Local\\Temp");

    fireEvent.click(
      screen.getByRole("button", { name: "Search on web: What is Windows Temp?" }),
    );
    expect(onSearchWeb).toHaveBeenCalledWith("Windows Temp");

    // Dev Artifacts category TriStateCheckbox is indeterminate (1 of 2 selected)
    const devCatCheckbox = screen.getByRole("checkbox", { name: "Dev Artifacts" }) as HTMLInputElement;
    expect(devCatCheckbox.indeterminate).toBe(true);
    fireEvent.click(devCatCheckbox);
    expect(onSetCategorySelected).toHaveBeenCalledWith("dev_artifact", true);

    fireEvent.click(screen.getByRole("button", { name: /Review & Clean/i }));
    expect(onOpenDryRun).toHaveBeenCalled();
  });

  it("shows empty state and Deep Workspace Sweep button when items list is empty", () => {
    const onRunDeepScan = vi.fn();
    render(
      <ExplorerView
        items={[]}
        selectedIds={new Set()}
        dormancyDays={14}
        locale="en"
        onToggleItem={vi.fn()}
        onSetCategorySelected={vi.fn()}
        onSelectSafeOnly={vi.fn()}
        onClearSelection={vi.fn()}
        onDormancyDaysChange={vi.fn()}
        onRevealPath={vi.fn()}
        onSearchWeb={vi.fn()}
        onOpenDryRun={vi.fn()}
        onRunDeepScan={onRunDeepScan}
      />,
    );

    expect(screen.getByText("No matching items")).toBeInTheDocument();
    const dryRunBtn = screen.getByRole("button", { name: /Review & Clean/i });
    expect(dryRunBtn).toBeDisabled();

    fireEvent.click(screen.getByRole("button", { name: /Deep Workspace Sweep/i }));
    expect(onRunDeepScan).toHaveBeenCalled();
  });

  it("skips Ctrl+F focus steal when a modal dialog is open and announces live status", () => {
    render(
      <div>
        <div role="dialog" aria-modal="true" tabIndex={-1}>
          Modal Open
        </div>
        <ExplorerView
          items={SAMPLE_ITEMS}
          selectedIds={new Set(["temp-1"])}
          dormancyDays={14}
          locale="en"
          onToggleItem={vi.fn()}
          onSetCategorySelected={vi.fn()}
          onSelectSafeOnly={vi.fn()}
          onClearSelection={vi.fn()}
          onDormancyDaysChange={vi.fn()}
          onRevealPath={vi.fn()}
          onSearchWeb={vi.fn()}
          onOpenDryRun={vi.fn()}
          onRunDeepScan={vi.fn()}
        />
      </div>,
    );

    const searchInput = screen.getByPlaceholderText(/Filter by name, path, or rule/i);
    fireEvent.keyDown(window, { key: "f", ctrlKey: true });
    expect(document.activeElement).not.toBe(searchInput);

    expect(screen.getByText(/5 of 5 items shown · 1 selected/i)).toBeInTheDocument();
  });
});

describe("AiAndStoresView", () => {
  it("displays AI model weights, Package Stores, and triggers Search on Web in EN and TR", async () => {
    const onToggleItem = vi.fn();
    const onOpenDryRun = vi.fn();
    const onSearchWeb = vi.fn();

    const { rerender } = render(
      <AiAndStoresView
        items={SAMPLE_ITEMS}
        selectedIds={new Set(["store-cargo"])}
        locale="en"
        onToggleItem={onToggleItem}
        onRevealPath={vi.fn()}
        onSearchWeb={onSearchWeb}
        onOpenDryRun={onOpenDryRun}
      />,
    );

    expect(screen.getByText("Hugging Face · Qwen/Qwen2.5-7B")).toBeInTheDocument();
    expect(screen.getByText("Cargo Registry Cache")).toBeInTheDocument();

    const hfToggle = screen.getByRole("checkbox", {
      name: /Toggle selection for Hugging Face/i,
    }) as HTMLInputElement;
    expect(hfToggle.checked).toBe(false);
    fireEvent.click(hfToggle);
    expect(onToggleItem).toHaveBeenCalledWith("ai-hf");

    fireEvent.click(
      screen.getByRole("button", {
        name: "Search on web: What is Cargo Registry Cache?",
      }),
    );
    expect(onSearchWeb).toHaveBeenCalledWith("Cargo Registry Cache");

    fireEvent.click(screen.getByRole("button", { name: /Review & Clean/i }));
    expect(onOpenDryRun).toHaveBeenCalled();

    // Verify Turkish localized aria-label on Search on Web button
    await act(async () => {
      await i18n.changeLanguage("tr");
    });
    rerender(
      <AiAndStoresView
        items={SAMPLE_ITEMS}
        selectedIds={new Set(["store-cargo"])}
        locale="tr"
        onToggleItem={onToggleItem}
        onRevealPath={vi.fn()}
        onSearchWeb={onSearchWeb}
        onOpenDryRun={onOpenDryRun}
      />,
    );

    expect(
      screen.getByRole("button", {
        name: "İnternette araştır: Cargo Registry Cache nedir?",
      }),
    ).toBeInTheDocument();
    expect(screen.getByText(/8 dosya/)).toBeInTheDocument();

    // Global sticky dock reflects non-AI items selected globally too (e.g. temp-1)
    rerender(
      <AiAndStoresView
        items={SAMPLE_ITEMS}
        selectedIds={new Set(["temp-1"])}
        locale="tr"
        onToggleItem={onToggleItem}
        onRevealPath={vi.fn()}
        onSearchWeb={onSearchWeb}
        onOpenDryRun={onOpenDryRun}
      />,
    );
    expect(screen.getByText(/1 öğe seçili/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /İncele ve Temizle/i })).toBeEnabled();
  });
});

describe("searchItemOnWeb browser preview helper", () => {
  it("constructs EN 'What is <name>?' and TR '<name> nedir?' queries", async () => {
    const openSpy = vi.spyOn(window, "open").mockImplementation(() => null);

    const enUrl = await searchItemOnWeb("NVIDIA DirectX Cache", "en");
    expect(enUrl).toBe(
      "https://www.google.com/search?q=What%20is%20NVIDIA%20DirectX%20Cache%3F",
    );
    expect(openSpy).toHaveBeenCalledWith(enUrl, "_blank", "noopener,noreferrer");

    const trUrl = await searchItemOnWeb("NVIDIA DirectX Cache", "tr");
    expect(trUrl).toBe(
      "https://www.google.com/search?q=NVIDIA%20DirectX%20Cache%20nedir%3F",
    );
    expect(openSpy).toHaveBeenCalledWith(trUrl, "_blank", "noopener,noreferrer");

    openSpy.mockRestore();
  });
});

describe("HistorySettingsView", () => {
  it("manages workspace roots, whitelist paths, policy toggles, and displays receipts", async () => {
    const initialConfig: AppConfig = {
      dormancy_days: 14,
      workspace_roots: ["C:\\dev-local"],
      protected_whitelist: ["C:\\dev-local\\vault"],
      include_orphaned_apps: true,
      include_ai_models: true,
      scan_profile: "deep_workspace",
    };
    const receipts: CleanReceipt[] = [
      {
        session_id: "sess-1",
        timestamp_utc: "2026-12-20T18:00:00Z",
        platform: "windows",
        mode: "trash",
        freed_bytes: 1_073_741_824,
        cleaned_count: 3,
        skipped_items: [{ path: "C:\\locked.tmp", reason: "In use" }],
        items: [],
      },
    ];
    const onSaveConfig = vi.fn().mockResolvedValue(undefined);

    render(
      <HistorySettingsView
        history={receipts}
        config={initialConfig}
        locale="en"
        onSaveConfig={onSaveConfig}
      />,
    );

    expect(screen.getByText(/1 skipped/i)).toBeInTheDocument();

    fireEvent.change(screen.getByPlaceholderText(/Add workspace directory path/i), {
      target: { value: "D:\\projects" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Add Root/i }));
    expect(screen.getByText("D:\\projects")).toBeInTheDocument();

    fireEvent.change(screen.getByPlaceholderText(/Add protected path/i), {
      target: { value: "C:\\keep-me" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Protect Path/i }));
    expect(screen.getByText("C:\\keep-me")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Remove C:\\dev-local\\vault" }));
    expect(screen.queryByText("C:\\dev-local\\vault")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Save Policy/i }));
    await waitFor(() => expect(onSaveConfig).toHaveBeenCalledTimes(1));
    expect(onSaveConfig).toHaveBeenCalledWith(
      expect.objectContaining({
        workspace_roots: ["C:\\dev-local", "D:\\projects"],
        protected_whitelist: ["C:\\keep-me"],
      }),
    );
  });
});

describe("TopBar command deck", () => {
  it("renders segmented nav without any Windows | macOS | Linux switcher and toggles theme & locale", () => {
    const onLocaleChange = vi.fn();
    const onThemeToggle = vi.fn();
    const onViewChange = vi.fn();

    render(
      <TopBar
        overview={SAMPLE_OVERVIEW}
        view="overview"
        discoveredCount={5}
        theme="dark"
        locale="en"
        onViewChange={onViewChange}
        onThemeToggle={onThemeToggle}
        onLocaleChange={onLocaleChange}
        onOpenGuide={vi.fn()}
      />,
    );

    // Must NOT have a cross-platform OS switcher
    expect(screen.queryByRole("group", { name: /Preview OS/i })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "macOS" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Linux" })).not.toBeInTheDocument();

    // Language switch
    fireEvent.click(screen.getByRole("button", { name: /Language: EN/i }));
    expect(onLocaleChange).toHaveBeenCalledWith("tr");

    // 1-click Dark/Light theme toggle
    fireEvent.click(screen.getByRole("button", { name: "Switch to light theme" }));
    expect(onThemeToggle).toHaveBeenCalledTimes(1);

    // Segmented nav pill click
    fireEvent.click(screen.getByRole("button", { name: /Storage Explorer/i }));
    expect(onViewChange).toHaveBeenCalledWith("explorer");
  });
});

describe("DryRunModal localization & Turkish SİL gate", () => {
  it("requires SİL in Turkish locale and renders blocked item notices", async () => {
    await i18n.changeLanguage("tr");
    const report: DryRunReport = {
      total_bytes: 1_048_576,
      item_count: 1,
      mode: "permanent",
      items: [SAMPLE_ITEMS[0]],
      blocked_skipped: [{ path: "C:\\Windows\\System32\\x", reason: "Protected" }],
    };
    const onExecute = vi.fn();

    render(
      <DryRunModal
        open={true}
        onClose={vi.fn()}
        platform="windows"
        locale="tr"
        mode="permanent"
        onModeChange={vi.fn()}
        report={report}
        receipt={null}
        executing={false}
        errorMessage={null}
        onExecute={onExecute}
      />,
    );

    expect(screen.getByText(/1 korunan yol güvenlik koruması/i)).toBeInTheDocument();
    expect(screen.getByText(/Geri Dönüşüm Kutusu İçine Taşı/i)).toBeInTheDocument();
    const execBtn = screen.getByRole("button", { name: /1 MB Kalıcı Sil/i });
    expect(execBtn).toBeDisabled();

    fireEvent.change(screen.getByPlaceholderText("SİL yazın…"), {
      target: { value: "SİL" },
    });
    expect(execBtn).toBeEnabled();
    fireEvent.click(execBtn);
    expect(onExecute).toHaveBeenCalledWith("SİL");
  });
});

describe("App end-to-end interactive flow (mock backend)", () => {
  it("loads Pulse overview, switches TR/EN, runs Deep Sweep, navigates Explorer, and executes Trash cleanup", async () => {
    render(<App />);

    await waitFor(() =>
      expect(screen.getByText("Active System Scan Scope")).toBeInTheDocument(),
    );

    // Toggle TR and back to EN, verifying document.documentElement.lang + localStorage
    fireEvent.click(screen.getByRole("button", { name: /Language: EN/i }));
    expect(screen.getByText("Aktif Sistem Tarama Kapsamı")).toBeInTheDocument();
    expect(document.documentElement.lang).toBe("tr");
    expect(window.localStorage.getItem("sweep.locale")).toBe("tr");

    fireEvent.click(screen.getByRole("button", { name: /Dil: TR/i }));
    expect(screen.getByText("Active System Scan Scope")).toBeInTheDocument();
    expect(document.documentElement.lang).toBe("en");
    expect(window.localStorage.getItem("sweep.locale")).toBe("en");

    // Toggle theme and verify localStorage persistence
    fireEvent.click(screen.getByRole("button", { name: "Switch to light theme" }));
    expect(document.documentElement.dataset.theme).toBe("light");
    expect(window.localStorage.getItem("sweep.theme")).toBe("light");

    // Run Deep Workspace Sweep
    fireEvent.click(screen.getByRole("button", { name: /Deep Workspace Sweep/i }));
    await waitFor(() => expect(screen.getByText(/Inspect in Explorer/i)).toBeInTheDocument());

    // Click ribbon chip to navigate directly to Explorer pre-filtered to Dev Artifacts
    fireEvent.click(
      screen.getByRole("button", { name: /Filter Explorer by Dev Artifacts/i }),
    );
    expect(screen.getByRole("heading", { name: "Storage Explorer" })).toBeInTheDocument();
    expect(screen.getByText("legacy-telemetry / target")).toBeInTheDocument();
    expect(screen.queryByText("Windows Temp (LocalAppData\\Temp)")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Review & Clean/i }));
    const dialog = await screen.findByRole("dialog", { name: /Dry-Run Cleanup Preview/i });
    fireEvent.click(within(dialog).getByRole("button", { name: /Move .* to Trash/i }));

    await waitFor(() => expect(screen.getByText("Cleanup Complete")).toBeInTheDocument());
  });
});
