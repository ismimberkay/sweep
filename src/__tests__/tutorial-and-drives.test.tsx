import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import i18n from "../i18n";
import { App } from "../App";
import { TUTORIAL_STORAGE_KEY } from "../components/InteractiveTutorial";
import { startScan } from "../lib/tauri";
import { mockGetSettings } from "../lib/mockBackend";

describe("Per-Disk Target Selection & Interactive Tutorial", () => {
  beforeEach(async () => {
    window.localStorage.clear();
    await i18n.changeLanguage("en");
  });

  it("auto-launches language picker first when tutorialSeen key is absent, then starts tutorial in chosen language and dismisses with Skip Tour", async () => {
    window.localStorage.removeItem(TUTORIAL_STORAGE_KEY);
    render(<App />);

    await screen.findByRole("dialog", {
      name: /Choose Your Language · Dilinizi Seçin/i,
    });
    fireEvent.click(screen.getByRole("button", { name: /English/i }));
    expect(screen.queryByText(/Choose Your Language/i)).not.toBeInTheDocument();

    const dialog = await screen.findByRole("dialog");
    expect(dialog).toHaveTextContent("Meet Sweep — Zero-Risk Local Telemetry");
    expect(dialog).toHaveTextContent("Step 1 of 5");

    fireEvent.click(screen.getByRole("button", { name: "Skip Tour" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(window.localStorage.getItem(TUTORIAL_STORAGE_KEY)).toBe("1");
  });

  it("navigates all 5 steps after choosing English, auto-switches Pulse -> Storage Explorer, auto-loads scan items, and dismisses on Escape", async () => {
    window.localStorage.removeItem(TUTORIAL_STORAGE_KEY);
    render(<App />);

    await screen.findByRole("dialog", { name: /Choose Your Language · Dilinizi Seçin/i });
    fireEvent.click(screen.getByRole("button", { name: /English/i }));
    await screen.findByText("Meet Sweep — Zero-Risk Local Telemetry");

    // Step 1 -> Step 2 (Disk selector on Pulse)
    fireEvent.click(screen.getByRole("button", { name: /^Next$/i }));
    expect(screen.getByText("Select Target Disk & Scan Mode")).toBeInTheDocument();
    expect(document.querySelector('[data-tour="disk-selector"]')).not.toBeNull();

    // Step 2 -> Step 3 (Auto-switches to Explorer & runs preview scan)
    fireEvent.click(screen.getByRole("button", { name: /^Next$/i }));
    expect(
      screen.getByText("Storage Explorer & Git/Risk Safety Guards"),
    ).toBeInTheDocument();
    await waitFor(() =>
      expect(screen.getByRole("heading", { name: "Storage Explorer" })).toBeInTheDocument(),
    );
    await waitFor(() =>
      expect(document.querySelector('[data-tour="row-actions"]')).not.toBeNull(),
    );

    // Step 3 -> Step 4 (Row actions: Reveal + Search)
    fireEvent.keyDown(window, { key: "ArrowRight" });
    expect(screen.getByText("Open Folder & 1-Click Web Search")).toBeInTheDocument();
    expect(document.querySelector('[data-tour="row-actions"]')).not.toBeNull();

    // Step 4 -> Step 5 (Clean Dock)
    fireEvent.click(screen.getByRole("button", { name: /^Next$/i }));
    expect(
      screen.getByText("Dry-Run Preview & OS Recycle Bin Shield"),
    ).toBeInTheDocument();
    expect(document.querySelector('[data-tour="clean-dock"]')).not.toBeNull();
    expect(screen.getByRole("button", { name: /Start Cleaning/i })).toBeInTheDocument();

    // Back via ArrowLeft to Step 4
    fireEvent.keyDown(window, { key: "ArrowLeft" });
    expect(screen.getByText("Open Folder & 1-Click Web Search")).toBeInTheDocument();

    // Dismiss via Escape and persist flag
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(window.localStorage.getItem(TUTORIAL_STORAGE_KEY)).toBe("1");

    // Replay anytime from TopBar Tour button
    fireEvent.click(screen.getByRole("button", { name: /Launch interactive product tour/i }));
    expect(await screen.findByText("Meet Sweep — Zero-Risk Local Telemetry")).toBeInTheDocument();
  });

  it("switches to Turkish immediately when Türkçe is selected in the language picker and supports Turu Geç", async () => {
    window.localStorage.removeItem(TUTORIAL_STORAGE_KEY);
    render(<App />);

    await screen.findByRole("dialog", { name: /Choose Your Language · Dilinizi Seçin/i });
    fireEvent.click(screen.getByRole("button", { name: /Türkçe/i }));

    expect(
      await screen.findByText("Sweep ile Tanışın — Sıfır Riskli Yerel Temizlik"),
    ).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Turu Geç" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(window.localStorage.getItem(TUTORIAL_STORAGE_KEY)).toBe("1");
  });

  it("handles ArrowRight immediately on Step 1 after picking a language, renders neutral language cards, and restores focus to replay trigger on Escape", async () => {
    window.localStorage.removeItem(TUTORIAL_STORAGE_KEY);
    render(<App />);

    await screen.findByRole("dialog", { name: /Choose Your Language · Dilinizi Seçin/i });
    const trCard = screen.getByRole("button", { name: /Türkçe/i });
    const enCard = screen.getByRole("button", { name: /English/i });
    expect(trCard.style.backgroundColor).toBe("var(--bg-raised)");
    expect(enCard.style.backgroundColor).toBe("var(--bg-raised)");
    expect(trCard.style.borderColor).toBe("var(--line-2)");
    expect(enCard.style.borderColor).toBe("var(--line-2)");

    fireEvent.click(enCard);
    await screen.findByText("Meet Sweep — Zero-Risk Local Telemetry");

    // ArrowRight must work immediately on Step 1 right after Language Gate -> Step 1
    fireEvent.keyDown(window, { key: "ArrowRight" });
    expect(screen.getByText("Select Target Disk & Scan Mode")).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    // Replay from the Tour button and verify focus restores back to it on Escape
    const replayBtn = screen.getByRole("button", { name: /Launch interactive product tour/i });
    replayBtn.focus();
    expect(document.activeElement).toBe(replayBtn);

    fireEvent.click(replayBtn);
    await screen.findByText("Meet Sweep — Zero-Risk Local Telemetry");

    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(document.activeElement).toBe(replayBtn);
  });

  it("filters startScan strictly by targetDrives (E:\\ only vs C:\\ only vs All Disks)", async () => {
    const cfg = mockGetSettings();

    const eOnly = await startScan("deep_workspace", cfg, undefined, ["E:\\"]);
    expect(eOnly.items.length).toBeGreaterThan(0);
    expect(eOnly.items.every((item) => item.path.toUpperCase().startsWith("E:\\"))).toBe(true);

    const cOnly = await startScan("deep_workspace", cfg, undefined, ["C:\\"]);
    expect(cOnly.items.length).toBeGreaterThan(0);
    expect(cOnly.items.every((item) => item.path.toUpperCase().startsWith("C:\\"))).toBe(true);

    const allDisks = await startScan("deep_workspace", cfg, undefined, []);
    expect(allDisks.items.some((i) => i.path.toUpperCase().startsWith("C:\\"))).toBe(true);
    expect(allDisks.items.some((i) => i.path.toUpperCase().startsWith("D:\\"))).toBe(true);
    expect(allDisks.items.some((i) => i.path.toUpperCase().startsWith("E:\\"))).toBe(true);
  });

  it("allows selecting E:\\ pill or 1-click Scan Disk in Pulse and scans only E:\\ items", async () => {
    window.localStorage.setItem(TUTORIAL_STORAGE_KEY, "1");
    render(<App />);

    await waitFor(() => expect(screen.getByText("E:\\")).toBeInTheDocument());

    // Select E:\ pill in Target Scope bar
    const ePill = screen.getByRole("button", { name: /E:\\ · .* free/i });
    fireEvent.click(ePill);
    expect(ePill).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByText("Scope: E:\\")).toBeInTheDocument();

    // Run Deep Workspace Sweep (E:\)
    fireEvent.click(screen.getByRole("button", { name: /Deep Workspace Sweep \(E:\\\)/i }));
    await waitFor(() => expect(screen.getByText(/Inspect in Explorer/i)).toBeInTheDocument());

    // Open Explorer and verify ONLY E:\ items are present
    fireEvent.click(screen.getByRole("button", { name: /Inspect in Explorer/i }));
    expect(screen.getByText("voxel-engine / target")).toBeInTheDocument();
    expect(screen.queryByText("Windows Temp (LocalAppData\\Temp)")).not.toBeInTheDocument();
    expect(screen.queryByText("legacy-telemetry / target")).not.toBeInTheDocument();

    // Return to Pulse and test 1-click Scan Disk on C:\
    fireEvent.click(screen.getByRole("button", { name: /Pulse/i }));
    const scanCBtn = await screen.findByRole("button", { name: "Deep sweep C:\\ only" });
    fireEvent.click(scanCBtn);

    await waitFor(() => expect(screen.getByText("Scope: C:\\")).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: /Inspect in Explorer/i }));
    expect(screen.getByText("legacy-telemetry / target")).toBeInTheDocument();
    expect(screen.queryByText("voxel-engine / target")).not.toBeInTheDocument();
  });

  it("passes targetDrives to Tauri invoke('start_scan') when __TAURI_INTERNALS__ is present", async () => {
    const invokeMock = vi.fn().mockResolvedValue({
      scan_id: "tauri-1",
      platform: "windows",
      profile: "deep_workspace",
      total_bytes: 0,
      selected_bytes: 0,
      item_count: 0,
      category_totals: {},
      items: [],
      duration_ms: 10,
      cancelled: false,
    });
    vi.doMock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));
    const prev = (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
    (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ = {};
    try {
      vi.resetModules();
      const { startScan: tauriStartScan } = await import("../lib/tauri");
      const cfg = mockGetSettings();
      await tauriStartScan("deep_workspace", cfg, undefined, ["E:\\"]);
      expect(invokeMock).toHaveBeenCalledWith("start_scan", {
        profile: "deep_workspace",
        config: cfg,
        targetDrives: ["E:\\"],
      });

      await tauriStartScan("quick_system", cfg, undefined, []);
      expect(invokeMock).toHaveBeenCalledWith("start_scan", {
        profile: "quick_system",
        config: cfg,
        targetDrives: null,
      });
    } finally {
      (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ = prev;
      vi.doUnmock("@tauri-apps/api/core");
      vi.resetModules();
    }
  });
});
