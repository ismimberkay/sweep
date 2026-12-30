# Sweep

[![CI](https://github.com/ismimberkay/sweep/actions/workflows/ci.yml/badge.svg)](https://github.com/ismimberkay/sweep/actions/workflows/ci.yml)
[![Stack](https://img.shields.io/badge/Rust%20%2B%20TypeScript-Tauri%20v2-EA580C?style=flat-square)](#setup--build)
[![Local-First](https://img.shields.io/badge/Network-Local--First%20%7C%20Zero%20Telemetry-0D9488?style=flat-square)](#data--privacy)
[![Version: v1.0.0](https://img.shields.io/badge/Version-v1.0.0-2563EB?style=flat-square)](https://github.com/ismimberkay/sweep/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-475569?style=flat-square)](#license)

<p align="center">
  <a href="https://berkaymanci.cloud/"><img src="https://img.shields.io/badge/WEB-berkaymanci.cloud-0F172A?style=for-the-badge&labelColor=1E293B" alt="berkaymanci.cloud" /></a>
  <a href="mailto:contact@berkaymanci.cloud"><img src="https://img.shields.io/badge/MAIL-contact%40berkaymanci.cloud-2563EB?style=for-the-badge&labelColor=1E293B" alt="contact@berkaymanci.cloud" /></a>
</p>

**A cross-platform system, developer, and AI cache cleaner that pairs Dry-Run byte previews with Git dormancy guards and native OS Trash moves—reclaiming disk space without risking credentials or active repositories.**

Built with **Rust**, **Tauri v2**, **React 19**, **TypeScript**, and **Tailwind CSS v4**, Sweep runs natively on **Windows 10/11**, **macOS 13.3+**, and **Linux x64/arm64** alongside a scriptable `sweep-cli` binary. All filesystem scanning, Git status checks, and cleanup receipts work completely offline on-device; network access is used only for optional manual update checks against GitHub Releases (or when you click **Search** on an item).

> **Quick Start:** Download prebuilt binaries from [GitHub Releases](https://github.com/ismimberkay/sweep/releases/latest), or run `npm install` then `npx tauri dev` inside the repository root to launch the desktop app (or `cargo run -p sweep-cli -- scan --workspace-only --json` for a workspace-scoped JSON report).

---

## Quick Navigation

**For Users:** [Why This App?](#why-this-app) · [Features](#features) · [CLI Usage](#cli-usage) · [Data & Privacy](#data--privacy) · [Known Limitations](#known-limitations)

**For Developers:** [Setup & Build](#setup--build) · [Scripts & Tests](#scripts--tests) · [Project Structure](#project-structure) · [License](#license)

---

## Why This App?

* **Non-destructive Trash defaults:** Every cleanup targets the native Windows Recycle Bin, macOS Trash, or Linux FreeDesktop XDG Trash; permanent deletion is disabled until you enter `DELETE` (or `SİL` in Turkish) in the confirmation gate or pass `--permanent --confirm DELETE` to `sweep-cli`.
* **Git and dormancy safeguards:** Workspace scanners check `.git` dirty markers (`MERGE_HEAD`, `index.lock`, `git status --porcelain`) and source file mtimes against a 14-day default dormancy threshold, keeping active or uncommitted projects unchecked even when `node_modules/` or `dist/` is older.
* **Strict credential and traversal isolation:** Browser rules target cache subdirectories only (`Cache`, `Code Cache`, `GPUCache`, `DawnCache`, `ShaderCache`, and Firefox `cache2`), while `Cookies`, `Login Data`, `Network/*`, `.ssh`, keychains, symlinks, NTFS junctions, `..` traversals, home roots, and cloud-synced drives are hard-blocked.

---

## Setup & Build

**Requirements:** Node.js 22+, Rust 1.80+ with Cargo, and on Linux the Tauri v2 WebKitGTK/GTK3 packages (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libsoup-3.0-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, `libjavascriptcoregtk-4.1-dev`). Administrator privileges are not required.

1. Install frontend dependencies:

```bash
npm install
```

2. Run the desktop application in development mode or build native release binaries:

```bash
# Desktop development window (1280x840)
npx tauri dev

# Release binaries (sweep desktop app + sweep-cli)
npx vite build
cargo build --release --workspace
```

3. Build and run the standalone CLI directly:

```bash
# macOS / Linux
cargo run -p sweep-cli -- scan --profile quick --json

# Windows PowerShell
cargo run -p sweep-cli -- scan --workspace C:\dev-local --workspace-only --json
```

If `CARGO_TARGET_DIR` is set in your environment, release binaries are emitted under `$CARGO_TARGET_DIR/release/` (otherwise `target/release/`). Prebuilt Windows release executables can also be placed in `bin/sweep.exe` and `bin/sweep-cli.exe` (gitignored).

---

## Features

| Area | Capability |
| :--- | :--- |
| **Windows Rules** | Discovers `%TEMP%`, `LocalAppData\Temp`, `C:\Windows\Temp`, `INetCache`, and `ProgramData\NVIDIA Corporation\NV_Cache` (cleaning accessible unlocked direct children while preserving container roots), Direct3D/NVIDIA/AMD/Intel shader caches, WER archives/queues, `CrashDumps`, Chrome/Edge/Brave/WebView2/Firefox/Zen/Floorp/LibreWolf/Opera/Opera GX/Vivaldi/Arc cache subdirs, IDE/Electron desktop app cache subdirs (VS Code, Cursor, Windsurf, Discord, Slack, Teams, Notion, Obsidian), Steam `htmlcache`, and orphaned AppData candidates (`>= 30d` old, cross-checked against `Program Files`, `%LOCALAPPDATA%\Programs`, Start Menu, and Uninstall registry keys). |
| **macOS Rules** | Scans `~/Library/Caches` (excluding `com.apple.*`, `CloudKit`, `Keychains`), `~/Library/Logs/DiagnosticReports` and non-overlapping `~/Library/Logs` entries, Xcode `DerivedData`, `CoreSimulator/Caches`, `iOS DeviceSupport`, and `Archives` (`ReviewRecommended`), Firefox/Zen/Floorp/LibreWolf/Opera/Vivaldi/Arc + Electron app caches, Steam `htmlcache`, Homebrew/CocoaPods/SwiftPM caches, workspace `.DS_Store` files (max depth 4), and orphaned `Application Support` folders. |
| **Linux Rules** | Inspects `$XDG_CACHE_HOME` / `~/.cache` (`thumbnails`, `mesa_shader_cache`, `radv_builtin_shaders`, `nvidia/GLCache`), Chrome/Chromium/Brave/Vivaldi/Edge/Firefox/Zen/Floorp/LibreWolf cache subdirs, Electron `~/.config/*/Cache` subdirs, Steam `htmlcache`, Flatpak `~/.var/app/*/cache`, systemd user coredumps, and `pip`/`yay`/`paru` caches. |
| **Dev & AI Scanner** | Multi-threaded workspace walk (max depth 6, auto-discovering local drive-root dev folders such as `C:\dev-local` while skipping symlinks/cloud mounts) for Rust (`target/` + shared `CARGO_TARGET_DIR` / `build.target-dir`), Web/JS (`node_modules/`, `.next/`, `.nuxt/`, `.svelte-kit/`, `.astro/`, `.vite/`, `.parcel-cache/`, `.angular/cache/`, `storybook-static/`, `coverage/`, `out/`, `dist/`, `.turbo/`), Python (`.venv/`/`venv/`/`__pycache__`/`.pytest_cache/`/`.mypy_cache/`/`.ruff_cache/`/`.tox/`/`.nox/`/`htmlcov/`), Java/Kotlin (`.gradle/`, Gradle `build/`, Maven `target/`), C/C++ (`cmake-build-*`, `CMakeFiles/`), Flutter/Dart (`.dart_tool/`, `build/`), and `.NET` `bin/`+`obj/`; inspects Cargo (`registry/cache`, `registry/src`, `git/checkouts`, `git/db`), Rustup (`downloads`, `tmp`), Yarn/Bun/Deno/`node-gyp`/Electron/Tauri/Playwright/Cypress, Poetry/Conda/pre-commit/Ruff, global Gradle/Maven, NuGet, Go, Pub, Composer, and Bundler stores plus Hugging Face, Ollama, and LM Studio weights (`LargeAsset`, never auto-selected). |
| **Desktop UI** | Tauri v2 window (`1280x840`, min `960x640`), host-OS-scoped Pulse/Storage Explorer/AI & Stores/Safety & History views, **Per-Disk Target Scope** (`All Disks` or individual mounted volumes such as `C:\` / `E:\`), auto-launching 5-step **Interactive Spotlight Tutorial** (skippable & replayable), per-item **Reveal Folder** + **Search on Web** (`"What is <name>?"` / `"<name> nedir?"`), and 100% EN/TR localization. |
| **Safety Engine** | Lexical `.` / `..` path resolution, user home root protection (`C:\Users\<user>`, `/Users/<user>`, `/home/<user>`), symlink/NTFS junction non-traversal (`follow_links(false)`), cloud-sync path guard (OneDrive, Google Drive, iCloud, Dropbox), and per-item lock isolation into `skipped_items`. |

---

## CLI Usage

`sweep-cli` supports `scan`, `dry-run`, `clean`, `history`, and `platforms` subcommands with machine-readable `--json` output on `stdout` and empty `stderr`.

```bash
# Quick OS cache scan
sweep-cli scan --profile quick --json

# Scan a specific drive only (e.g. E:\ or C:\)
sweep-cli scan --drive E:\ --profile deep --json

# Fast workspace-only scan (skips OS caches, global stores, and AI models)
sweep-cli scan --workspace /path/to/projects --workspace-only --dormant-days 14 --json

# Preview eligible Safe items without deleting anything
sweep-cli dry-run --workspace /path/to/projects --workspace-only --max-risk safe --mode trash --json

# Move eligible items to OS Trash (default)
sweep-cli clean --workspace /path/to/projects --workspace-only --trash --json

# Permanent deletion requires explicit confirmation token (conflicts with --trash)
sweep-cli clean --workspace /path/to/projects --workspace-only --permanent --confirm DELETE --json
```

When `--json` is passed and an error occurs (such as omitting `--confirm DELETE` for `--permanent` or passing conflicting `--trash` and `--permanent` flags), `sweep-cli` prints a JSON error payload to `stdout`, keeps `stderr` empty, and exits with a non-zero code:

```json
{
  "error": "confirmation_required",
  "message": "Explicit confirmation token ('DELETE' or 'SİL') is required for permanent deletion"
}
```

---

## Data & Privacy

| Source | Data Provided | Cache TTL |
| :--- | :--- | :--- |
| **Local Filesystem (`walkdir`, `std::fs`)** | Directory sizes, file counts, mtime age, and rule matches | Live per scan (not cached across runs) |
| **Git Working Tree (`.git`, `git status`)** | Dirty index/merge markers and tracked edit status | Live per scan |
| **System Telemetry (`sysinfo`)** | Mounted disk usage, OS version, host name, CPU brand, RAM | Refreshed on overview load |
| **Installed App Hints (OS local)** | App names from standard install paths, Start Menu, `.desktop`, and Uninstall registry | Collected per scan |
| **Local Config & Journal (`sweep/`)** | `settings.json` (rules/whitelist) and `sessions.json` (up to 200 cleanup receipts) | Persisted on disk in local app data |
| **GitHub Releases API** (`api.github.com/repos/ismimberkay/sweep/releases/latest`) | Latest release tag and notes only on manual update check in Settings (`8 s` timeout, `512 KB` response cap; release URLs allowlisted to `https://github.com/ismimberkay/sweep/releases/*`) | None (fetched on demand only) |

| Permission | Why it is needed |
| :--- | :--- |
| **Tauri `core:default`, `core:window:default`, `core:event:default`** | Window lifecycle and `sweep://scan-progress` progress event streaming between Rust and React |
| **Tauri `dialog:default`** | Native folder picker for adding custom workspace scan roots in History & Safety settings |
| **Native OS Trash (`trash` crate), File Manager & Web Lookup** | Moving selected items to Recycle Bin / macOS Trash / XDG Trash, revealing folders, and opening user-triggered Google queries (`"What is <name>?"` / `"<name> nedir?"`) in the default browser (`CREATE_NO_WINDOW` on Windows) |

All scanning, Git checks, and cleanup computation work completely offline on the host machine with zero telemetry or background HTTP requests. Sweep contacts `api.github.com` only when you explicitly run a manual update check in Settings, and opens the default browser only when you click **Search** (`Araştır`) on an item.

---

## Scripts & Tests

| Check | Command | Verified Result |
| :--- | :--- | :--- |
| **TypeScript Typecheck** | `npx tsc --noEmit` | 0 errors |
| **Frontend Tests (Vitest)** | `npm test` | 33 passed across 5 files (`i18n`, `anti-slop-a11y`, `ui-safety`, `views-and-flows`, `tutorial-and-drives`) |
| **Frontend Bundle** | `npx vite build` | Clean production `dist/` output |
| **Rust Formatting** | `cargo fmt --all -- --check` | Clean formatting across workspace |
| **Rust Linter** | `cargo clippy --workspace --all-targets -- -D warnings` | 0 warnings |
| **Rust Test Suite** | `cargo test --workspace` | 50 passed (15 `sweep-core` unit, 26 `engine_qa` integration, 4 `sweep-cli` unit, 5 `cli_e2e`) |

---

## Project Structure

<details>
<summary><strong>Directory Tree</strong></summary>

```text
sweep/
├── .github/workflows/ci.yml        # Cross-OS matrix CI (Windows, macOS, Linux; Node 22; SHA-pinned actions)
├── ARCHITECTURE.md                 # Engineering specification and safety invariants
├── Cargo.toml                      # Rust workspace (sweep-core, sweep-cli, src-tauri)
├── LICENSE                         # MIT License
├── package.json                    # React 19, Vite, Tailwind v4, Vitest, Tauri CLI
├── crates/
│   ├── sweep-core/                 # Discovery rules, safety guards, Git dormancy, Trash/Permanent cleaner
│   │   ├── src/
│   │   │   ├── cleaner.rs          # Dry-Run calculator, container-safe %TEMP% cleaner, sessions.json
│   │   │   ├── dev_ai.rs           # Workspace artifacts (.csproj/.fsproj/.vbproj), package stores, AI weights
│   │   │   ├── git_guard.rs        # .git marker & working-tree dormancy inspector
│   │   │   ├── lib.rs              # Scan orchestrator (run_scan, run_workspace_scan) & unit tests
│   │   │   ├── models.rs           # Shared serializable structs, RiskTier, CleanCategory, AppConfig
│   │   │   ├── safety.rs           # Lexical traversal normalization, blocklist, symlink/cloud guards
│   │   │   └── platforms/          # Windows, macOS, Linux rules & PlatformRoots test sandbox
│   │   └── tests/engine_qa.rs      # Cross-platform sandbox integration suite
│   └── sweep-cli/                  # Companion --json CLI binary
│       ├── src/main.rs             # scan, dry-run, clean, history, platforms commands
│       └── tests/cli_e2e.rs        # Subprocess stdout/stderr & JSON contract E2E suite
├── src-tauri/                      # Tauri v2 desktop host & IPC commands
└── src/                            # React 19 + OKLCH frontend, EN/TR i18n, Vitest tests
```

</details>

---

## Known Limitations

* **Locked files on live systems:** Files held open by running browsers, IDEs, or OS services (especially inside `%TEMP%` on Windows) cannot be moved while locked; Sweep isolates them into `skipped_items` rather than terminating processes.
* **Irreversible permanent mode:** Selecting `Permanent Delete` (with `DELETE` / `SİL` confirmation or `--permanent --confirm DELETE`) bypasses the OS Trash and cannot be undone from `sessions.json` receipts.
* **Browser preview fallback:** Running `npm run dev` in a standalone browser without the Tauri shell activates a local simulation backend (`src/lib/mockBackend.ts`) because native filesystem IPC is unavailable outside Tauri.
* **Orphaned AppData heuristics:** Orphaned folder detection matches directory names against installed-application hints (`Program Files`, `%LOCALAPPDATA%\Programs`, Start Menu, Uninstall registry, `/Applications`, `.desktop`) for folders untouched for `>= 30` days and suppresses orphan emission if no installed-app hints are detected.

---

## License

MIT — see [LICENSE](LICENSE).
