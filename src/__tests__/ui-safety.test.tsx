import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { TriStateCheckbox } from "../components/TriStateCheckbox";
import { Modal } from "../components/Modal";
import { DryRunModal } from "../components/DryRunModal";
import { ExplorerView } from "../views/ExplorerView";
import { HistorySettingsView } from "../views/HistorySettingsView";
import { App } from "../App";
import * as tauriLib from "../lib/tauri";
import type { AppConfig, CleanMode, DryRunReport, ScanItem } from "../types/sweep";

const SAMPLE_ITEMS: ScanItem[] = [
  {
    id: "safe-temp",
    name: "Windows Temp",
    path: "C:\\Users\\test\\AppData\\Local\\Temp",
    category: "system_temp",
    risk_tier: "safe",
    size_bytes: 1_048_576,
    file_count: 12,
    modified_days_ago: 20,
    git_status: "not_repo",
    platform: "windows",
    default_selected: true,
    reason: "OS temporary working directory",
    rule_id: "win.temp",
  },
  {
    id: "active-rust",
    name: "sweep / target",
    path: "C:\\dev-local\\sweep\\target",
    category: "dev_artifact",
    risk_tier: "review_recommended",
    size_bytes: 2_097_152,
    file_count: 540,
    modified_days_ago: 1,
    git_status: "active",
    platform: "windows",
    default_selected: false,
    reason: "Active project modified 1d ago",
    rule_id: "dev.rust.target",
  },
];

describe("Sweep UI safety guards", () => {
  it("renders TriStateCheckbox mixed/indeterminate state accurately", () => {
    const onChange = vi.fn();
    render(
      <TriStateCheckbox
        state="indeterminate"
        ariaLabel="Select category"
        onChange={onChange}
      />,
    );
    const checkbox = screen.getByRole("checkbox", { name: "Select category" }) as HTMLInputElement;
    expect(checkbox.indeterminate).toBe(true);
    expect(checkbox.getAttribute("aria-checked")).toBe("mixed");
  });

  it("keeps Active Git items unchecked by default in ExplorerView", () => {
    render(
      <ExplorerView
        items={SAMPLE_ITEMS}
        selectedIds={new Set(["safe-temp"])}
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
      />,
    );

    const tempBox = screen.getByRole("checkbox", { name: "Windows Temp" }) as HTMLInputElement;
    const activeBox = screen.getByRole("checkbox", { name: "sweep / target" }) as HTMLInputElement;
    expect(tempBox.checked).toBe(true);
    expect(activeBox.checked).toBe(false);
  });

  it("gates Permanent Delete behind explicit DELETE token in DryRunModal", () => {
    const report: DryRunReport = {
      total_bytes: 1_048_576,
      item_count: 1,
      mode: "permanent",
      items: [SAMPLE_ITEMS[0]],
      blocked_skipped: [],
    };
    const onExecute = vi.fn();

    render(
      <DryRunModal
        open={true}
        onClose={vi.fn()}
        platform="windows"
        locale="en"
        mode="permanent"
        onModeChange={vi.fn()}
        report={report}
        receipt={null}
        executing={false}
        errorMessage={null}
        onExecute={onExecute}
      />,
    );

    const execButton = screen.getByRole("button", { name: /Permanently Delete/i });
    expect(execButton).toBeDisabled();

    const tokenInput = screen.getByPlaceholderText("Type DELETE…");
    fireEvent.change(tokenInput, { target: { value: "WRONG" } });
    expect(execButton).toBeDisabled();

    fireEvent.change(tokenInput, { target: { value: "DELETE" } });
    expect(execButton).toBeEnabled();

    fireEvent.click(execButton);
    expect(onExecute).toHaveBeenCalledWith("DELETE");
  });

  it("preserves focus inside DryRunModal when toggling Trash <-> Permanent", () => {
    const report: DryRunReport = {
      total_bytes: 1_048_576,
      item_count: 1,
      mode: "trash",
      items: [SAMPLE_ITEMS[0]],
      blocked_skipped: [],
    };

    function StatefulWrapper() {
      const [mode, setMode] = useState<CleanMode>("trash");
      return (
        <DryRunModal
          open={true}
          onClose={() => {}}
          platform="windows"
          locale="en"
          mode={mode}
          onModeChange={setMode}
          report={{ ...report, mode }}
          receipt={null}
          executing={false}
          errorMessage={null}
          onExecute={vi.fn()}
        />
      );
    }

    render(<StatefulWrapper />);
    const permBtn = screen.getByRole("button", { name: /Permanent Delete/i });
    permBtn.focus();
    fireEvent.click(permBtn);
    expect(document.activeElement).toBe(permBtn);

    const tokenInput = screen.getByPlaceholderText("Type DELETE…");
    tokenInput.focus();
    expect(document.activeElement).toBe(tokenInput);

    const trashBtn = screen.getByRole("button", { name: /Move to Recycle Bin/i });
    trashBtn.focus();
    fireEvent.click(trashBtn);
    expect(document.activeElement).toBe(trashBtn);
  });

  it("syncs HistorySettingsView draft on config change, handles Enter key, and cleans timer on unmount", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const initialConfig: AppConfig = {
        dormancy_days: 14,
        workspace_roots: ["C:\\dev\\one"],
        protected_whitelist: [],
        include_orphaned_apps: true,
        include_ai_models: true,
        scan_profile: "deep_workspace",
      };
      const onSaveConfig = vi.fn().mockResolvedValue(undefined);

      const { rerender, unmount } = render(
        <HistorySettingsView
          history={[]}
          config={initialConfig}
          locale="en"
          onSaveConfig={onSaveConfig}
        />,
      );

      const updatedConfig: AppConfig = {
        ...initialConfig,
        workspace_roots: ["C:\\dev\\two"],
      };
      rerender(
        <HistorySettingsView
          history={[]}
          config={updatedConfig}
          locale="en"
          onSaveConfig={onSaveConfig}
        />,
      );
      expect(screen.getByText(/two/)).toBeInTheDocument();

      const wsInput = screen.getByPlaceholderText("Add workspace directory path…");
      fireEvent.change(wsInput, { target: { value: "C:\\dev\\three" } });
      fireEvent.keyDown(wsInput, { key: "Enter" });
      expect(screen.getByText(/three/)).toBeInTheDocument();

      const wlInput = screen.getByPlaceholderText("Add protected path…");
      fireEvent.change(wlInput, { target: { value: "C:\\keep\\safe" } });
      fireEvent.keyDown(wlInput, { key: "Enter" });
      expect(screen.getByText(/safe/)).toBeInTheDocument();

      const clearTimeoutSpy = vi.spyOn(window, "clearTimeout");
      fireEvent.click(screen.getByRole("button", { name: /Save Policy/i }));
      await screen.findByText("Safety policy saved");
      unmount();
      expect(clearTimeoutSpy).toHaveBeenCalled();
      clearTimeoutSpy.mockRestore();
    } finally {
      vi.useRealTimers();
    }
  });

  it("provides >=24px hit area on TriStateCheckbox and mobile category filter in ExplorerView", () => {
    const { container } = render(
      <ExplorerView
        items={SAMPLE_ITEMS}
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
        onRunDeepScan={vi.fn()}
      />,
    );

    const label = container.querySelector("label.min-h-7.min-w-7");
    expect(label).not.toBeNull();

    const mobileCatSelect = screen.getByRole("combobox", { name: "Category" });
    fireEvent.change(mobileCatSelect, { target: { value: "dev_artifact" } });
    expect(screen.getByText("sweep / target")).toBeInTheDocument();
    expect(screen.queryByText("Windows Temp")).not.toBeInTheDocument();
  });

  it("renders skip-to-content link and dismissible role=alert error banner on IPC failure", async () => {
    const spy = vi
      .spyOn(tauriLib, "getSystemOverview")
      .mockRejectedValueOnce(new Error("IPC bridge unreachable"));

    render(<App />);
    const skipLink = screen.getByRole("link", { name: /Skip to main content/i });
    expect(skipLink).toHaveAttribute("href", "#main-content");
    expect(document.getElementById("main-content")).not.toBeNull();

    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent("IPC bridge unreachable");
    });

    fireEvent.click(screen.getByRole("button", { name: /Dismiss error/i }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    spy.mockRestore();
  });

  it("returns focus to #main-content when Modal trigger becomes disabled or unmounted", () => {
    function TriggerRemovalCase() {
      const [open, setOpen] = useState(false);
      const [showTrigger, setShowTrigger] = useState(true);
      return (
        <div>
          <main id="main-content" tabIndex={-1}>
            Main
          </main>
          {showTrigger && (
            <button
              type="button"
              onClick={() => {
                setOpen(true);
                setShowTrigger(false);
              }}
            >
              Open Modal
            </button>
          )}
          <Modal open={open} onClose={() => setOpen(false)} title="Test" closeLabel="Close">
            <p>Body</p>
          </Modal>
        </div>
      );
    }

    render(<TriggerRemovalCase />);
    const trigger = screen.getByRole("button", { name: "Open Modal" });
    trigger.focus();
    fireEvent.click(trigger);

    fireEvent.keyDown(window, { key: "Escape" });
    expect(document.activeElement).toBe(document.getElementById("main-content"));
  });

  it("resets confirmInput in DryRunModal when switching permanent -> trash -> permanent while open", () => {
    const report: DryRunReport = {
      total_bytes: 1_048_576,
      item_count: 1,
      mode: "permanent",
      items: [SAMPLE_ITEMS[0]],
      blocked_skipped: [],
    };

    function ModeToggleWrapper() {
      const [mode, setMode] = useState<CleanMode>("permanent");
      return (
        <DryRunModal
          open={true}
          onClose={() => {}}
          platform="windows"
          locale="en"
          mode={mode}
          onModeChange={setMode}
          report={{ ...report, mode }}
          receipt={null}
          executing={false}
          errorMessage={null}
          onExecute={vi.fn()}
        />
      );
    }

    render(<ModeToggleWrapper />);

    const tokenInput = screen.getByPlaceholderText("Type DELETE…") as HTMLInputElement;
    fireEvent.change(tokenInput, { target: { value: "DELETE" } });
    expect(screen.getByRole("button", { name: /Permanently Delete/i })).toBeEnabled();

    // Switch permanent -> trash -> permanent
    fireEvent.click(screen.getByRole("button", { name: /Move to Recycle Bin/i }));
    fireEvent.click(screen.getByRole("button", { name: /Permanent Delete/i }));

    const resetInput = screen.getByPlaceholderText("Type DELETE…") as HTMLInputElement;
    expect(resetInput.value).toBe("");
    expect(screen.getByRole("button", { name: /Permanently Delete/i })).toBeDisabled();
  });
});
