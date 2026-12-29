# Sweep — Complete Engineering & Architecture Specification

## 1. Product Identity
- **Name:** `Sweep`
- **Version:** `1.0.0`
- **Identifier:** `app.sweep.cleaner`
- **Author:** Berkay Manci (`ismimberkay`)
- **Target Platforms:** Cross-platform (**Windows 10/11, macOS 13.3+, and Linux x64/arm64**) desktop app + companion `--json` CLI (`sweep-cli`)
- **Stack:** Multi-crate **Rust Workspace (`sweep-core`, `sweep-cli`, `src-tauri`) + Tauri v2 + React 19 + TypeScript (`strict: true`) + Vite + Tailwind CSS v4**
- **Core Purpose:** Local-only cross-platform system, developer, and AI cache cleaner that discovers OS temp/shader/crash/browser caches, dormant project build artifacts (`target`, `node_modules`, `.venv`, `.next`, `.gradle`, `bin/obj`), local AI model caches (Hugging Face, Ollama, LM Studio), and orphaned application folders across Windows, macOS, and Linux—reclaiming disk space safely with Dry-Run previews, Git dirty/clean & dormancy guards, and non-destructive OS Trash (`Recycle Bin` / `macOS Trash` / `XDG Trash`) moves with session manifests.

---

## 2. Workspace Directory Layout
```text
sweep/
├── .github/workflows/ci.yml        # Cross-OS matrix CI (windows-latest, macos-latest, ubuntu-latest; node-version: 22; 40-char SHA pinned actions)
├── ARCHITECTURE.md                 # This specification
├── Cargo.toml                      # Rust workspace root (crates/sweep-core, crates/sweep-cli, src-tauri)
├── LICENSE                         # MIT License
├── README.md                       # House-style documentation
├── index.html
├── package.json                    # React 19, Vite, Tailwind v4, Vitest, Testing Library, Lucide, Fontsource
├── tsconfig.json                   # Strict TypeScript
├── vite.config.ts
├── vitest.config.ts
├── public/
│   └── favicon.svg                 # Clean geometric Sweep vector mark
├── crates/
│   ├── sweep-core/                 # Cross-platform engine (compiles & tests cleanly on Win, macOS, Linux!)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── models.rs           # Platform, CleanCategory, RiskTier, GitStatus, ScanItem, ScanSummary, DryRunReport, CleanReceipt, AppConfig
│   │       ├── safety.rs           # Canonical protected-path blocklist (Win/macOS/Linux roots, .ssh, keychains, browser credentials, .git), symlink/junction guard (`follow_links(false)`), cloud-junction detector (OneDrive/GDrive/iCloud)
│   │       ├── git_guard.rs        # Fast `.git` detector: checks working-tree dormancy (mtime) and dirty index/untracked hints without shelling out slowly if avoidable (or bounded fast check)
│   │       ├── platforms/
│   │       │   ├── mod.rs          # `PlatformRoots` abstraction (auto-detects host OS at runtime, AND allows injecting mock Win/macOS/Linux roots in unit tests!)
│   │       │   ├── windows.rs      # %TEMP%, WER, D3DSCache/DXCache/GLCache, Chromium/WebView2 caches (strictly cache subdirs only!), CrashDumps, orphaned AppData candidates
│   │       │   ├── macos.rs        # ~/Library/Caches (safe app caches), ~/Library/Logs & DiagnosticReports, Xcode DerivedData/CoreSimulator, Homebrew/CocoaPods/SwiftPM caches, .DS_Store, orphaned Application Support candidates
│   │       │   └── linux.rs        # $XDG_CACHE_HOME / ~/.cache (thumbnails, Mesa/Vulkan shaders, browser caches), Flatpak ~/.var/app/*/cache, coredumps, pip/yay/paru caches
│   │       ├── dev_ai.rs           # Multi-threaded workspace & global store scanner: Rust `target/`, Node `node_modules/`, `.next/`, `dist/`, Python `.venv/`/`__pycache__`, .NET `bin/`+`obj/` (paired with `.csproj`), `.gradle/`, npm/pnpm/cargo/pip/uv caches, Hugging Face / Ollama / LM Studio model inspector
│   │       └── cleaner.rs          # Dry-Run calculator, non-destructive `trash` mover (Windows Recycle Bin / macOS Trash / Linux XDG Trash), optional permanent delete (requires explicit confirmation token), and `sessions.json` audit journal
│   └── sweep-cli/                  # Cross-platform console CLI (`sweep-cli`)
│       ├── Cargo.toml
│       └── src/
│           └── main.rs             # `scan --json`, `dry-run --json`, `clean --trash [--permanent --confirm DELETE] --json`, `history --json`, `platforms --json`
├── src-tauri/                      # Tauri v2 Desktop Shell
│   ├── Cargo.toml
│   ├── build.rs
│   ├── tauri.conf.json             # 1280x840 (min 960x640), strict CSP, cross-OS bundle config (NSIS, DMG, AppImage/Deb)
│   ├── capabilities/default.json
│   ├── icons/                      # Valid multi-size PNGs, icon.ico, icon.icns
│   └── src/
│       ├── main.rs
│       ├── lib.rs                  # Managed state, cancellation flag (`AtomicBool`), typed IPC commands
│       └── commands.rs             # `get_system_overview`, `start_scan`, `cancel_scan`, `preview_dry_run`, `execute_clean_batch`, `get_history`, `get_settings`, `update_settings`, `reveal_in_file_manager`
└── src/                            # React 19 + OKLCH UI (TR / EN)
    ├── main.tsx
    ├── App.tsx
    ├── styles/
    │   └── index.css               # Reclaim-inspired OKLCH design tokens (Dark/Light, Warm Stone/Neutral Carbon, 4 WCAG AA accents: steel, teal, indigo, terracotta)
    ├── types/
    │   └── sweep.ts
    ├── i18n/
    │   ├── en.json
    │   ├── tr.json                 # 100% recursive key parity with en.json!
    │   └── index.tsx
    ├── lib/
    │   ├── tauri.ts                # Runtime `isTauriRuntime()` wrapper with browser simulation fallback
    │   ├── mockBackend.ts          # Realistic interactive Windows/macOS/Linux switchable simulation for browser preview & UI testing
    │   └── format.ts               # Localized byte formatting (`14.8 GB`), relative age (`42d ago`), percentage helpers
    ├── components/
    │   ├── TopBar.tsx              # OS badge, lifetime reclaimed pill, TR/EN switch, Appearance popover, Guide modal trigger
    │   ├── AppearancePopover.tsx
    │   ├── MiddleEllipsisPath.tsx  # Smart path truncation keeping drive/root and leaf folder readable
    │   ├── TriStateCheckbox.tsx    # Accessible checkbox (`checked`, `indeterminate`, `unchecked`)
    │   ├── Modal.tsx               # Accessible focus-trapped dialog
    │   └── DryRunModal.tsx         # Pre-flight table showing exact items, Trash vs Permanent mode, `"DELETE"`/`"SİL"` gate for permanent mode, and execution progress
    ├── views/
    │   ├── OverviewView.tsx        # Disk usage gauge, Quick System Scan vs Deep Workspace Scan cards, OS rule coverage card (Windows / macOS / Linux), category breakdown bar
    │   ├── ExplorerView.tsx        # Category sidebar + main filterable item table (search `Ctrl+F`, Risk tier pills, Dormancy filter `>= 7/14/30/60d`, Git active/dormant badges, Reveal folder)
    │   ├── AiAndStoresView.tsx     # Dedicated inspector for Hugging Face, Ollama, LM Studio weights and Cargo/pnpm/npm/pip global caches
    │   └── HistorySettingsView.tsx # Past cleanup session receipts + Protected Whitelist manager + Custom Workspace Roots picker
    └── __tests__/
        ├── setup.ts
        ├── i18n.test.ts            # Enforces 100% en.json / tr.json key & placeholder parity
        └── ui-safety.test.tsx      # Tests TriState selection, Active-Git default uncheck safety, Dry-Run modal & Permanent Delete confirmation guard
```

---

## 3. Exact Crates & Dependencies
Workspace `Cargo.toml`:
- `serde = { version = "1", features = ["derive"] }`
- `serde_json = "1"`
- `chrono = { version = "0.4", features = ["serde"] }`
- `clap = { version = "4", features = ["derive"] }`
- `walkdir = "2"`
- `trash = "5"` (Native Windows Recycle Bin, macOS Trash, Linux FreeDesktop XDG Trash!)
- `sysinfo = "0.33"` (Cross-platform Windows/macOS/Linux disk space, OS name/version, CPU/arch summary!)
- `dirs = "6"` (Cross-platform home, cache, config, data_local dirs across Windows, macOS, Linux!)
- `uuid = { version = "1", features = ["v4", "serde"] }`
- `thiserror = "2"`
- `rayon = "1.10"` (Fast parallel directory size computation!)
- `tempfile = "3"` (Dev-dependency for deterministic cross-OS tests)

---

## 4. Mandatory Safety Invariants
1. **Zero Data-Loss Defaults:**
   - Default cleanup action is **ALWAYS** `CleanMode::Trash` (`trash::delete_all` / per-item `trash::delete` with individual error isolation so one locked file never crashes the batch—locked files are recorded in `skipped_items`!).
   - Browser rules ONLY target cache subdirectories (`Cache`, `Code Cache`, `GPUCache`, `DawnCache`, `ShaderCache`). Cookies, Passwords, History, Bookmarks, Extension settings, and `Local Storage` / `IndexedDB` are **strictly blocklisted** in `safety.rs` and verified by unit tests!
   - Projects modified within `dormancy_days` (default `14` days) or containing dirty `.git` state are **unchecked by default** in both CLI and UI.
   - AI model weights (`Hugging Face`, `Ollama`, `LM Studio`) carry `RiskTier::LargeAsset` and are **unchecked by default**.
   - Symlinks and NTFS junctions (such as a local folder linked to cloud storage) are NEVER traversed (`walkdir::WalkDir::new(...).follow_links(false)`) and junction roots are skipped unless explicitly added by the user.
2. **`--json` CLI Contract (`sweep-cli`):**
   - `sweep-cli scan [--workspace <PATH>] [--dormant-days 14] --json` -> outputs single valid JSON object to `stdout`, empty `stderr`, exit `0`.
   - `sweep-cli dry-run [--max-risk safe] --json` -> outputs `DryRunReport` JSON without deleting anything.
   - `sweep-cli clean --trash [--max-risk safe] --json` -> moves eligible items to OS Trash and writes receipt to `sessions.json`.

---

## 5. UI Design Rules (House Style + `frontend-design-pro`)
- Use OKLCH CSS tokens in `src/styles/index.css` (Dark & Light modes, Warm Stone & Neutral Carbon surfaces, 4 WCAG AA accents: `steel`, `teal`, `indigo`, `terracotta`). No raw hex colors on surfaces, no purple-pink AI gradients, no `React.FC`, no `min-h-screen` (use `h-full` desktop shell or `min-h-[100dvh]`), no numeric `&&`, use `…` character.
- Full keyboard accessibility (`Tab`, `Escape` focus restoration on modals/popovers, `Ctrl+F` search focus), `prefers-reduced-motion` support, and 100% `TR` / `EN` parity.

---

## 6. Verification Gates
1. `npx tsc --noEmit` -> 0 errors
2. `npm test` (`vitest run`) -> all frontend, safety guard, and i18n parity tests pass
3. `npx vite build` -> clean `dist/` bundle
4. `cargo test --workspace` -> unit & integration tests verifying **Windows, macOS, AND Linux** discovery rules (via `PlatformRoots` temp trees), hard blocklists, symlink/junction non-traversal, Git dormancy classification, Dry-Run byte accuracy, and Trash/Permanent guards all pass
5. `cargo clippy --workspace --all-targets -- -D warnings` -> 0 warnings
6. `cargo build --release --workspace` -> produces real runnable `sweep.exe` and `sweep-cli.exe` binaries
