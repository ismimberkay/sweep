use crate::git_guard::inspect_project;
use crate::models::{AppConfig, CleanCategory, GitStatus, Platform, RiskTier, ScanItem};
use crate::platforms::PlatformRoots;
use crate::safety::{
    is_cloud_synced_path, is_protected_path, is_symlink_or_junction, measure_path,
};
use rayon::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
struct ArtifactCandidate {
    path: PathBuf,
    project_root: PathBuf,
    project_name: String,
    artifact_name: String,
    rule_id: &'static str,
    kind_label: &'static str,
}

fn has_sibling_extension(dir: &Path, exts: &[&str]) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            let lower = ext.to_lowercase();
            if exts.iter().any(|target| *target == lower) {
                return true;
            }
        }
    }
    false
}

struct ClassifiedArtifact {
    rule_id: &'static str,
    kind_label: &'static str,
    project_root: PathBuf,
    artifact_name: String,
}

fn classify_artifact(dir_name: &str, parent: &Path) -> Option<ClassifiedArtifact> {
    let make = |rule_id: &'static str, kind_label: &'static str| ClassifiedArtifact {
        rule_id,
        kind_label,
        project_root: parent.to_path_buf(),
        artifact_name: dir_name.to_string(),
    };

    // Nested Angular cache: <project>/.angular/cache
    if dir_name == "cache" && parent.file_name().and_then(|n| n.to_str()) == Some(".angular") {
        if let Some(project_root) = parent.parent() {
            if project_root.join("package.json").is_file() {
                return Some(ClassifiedArtifact {
                    rule_id: "dev.node.angular",
                    kind_label: "Angular .angular/cache/",
                    project_root: project_root.to_path_buf(),
                    artifact_name: ".angular/cache".to_string(),
                });
            }
        }
        return None;
    }

    if dir_name.starts_with("cmake-build-") && parent.join("CMakeLists.txt").is_file() {
        return Some(make("dev.cpp.cmake_build", "CMake cmake-build-* output"));
    }

    let has_pkg_json = parent.join("package.json").is_file();
    let has_cargo = parent.join("Cargo.toml").is_file();
    let has_gradle =
        parent.join("build.gradle").is_file() || parent.join("build.gradle.kts").is_file();
    let has_maven = parent.join("pom.xml").is_file();
    let has_pubspec = parent.join("pubspec.yaml").is_file();
    let has_cmake = parent.join("CMakeLists.txt").is_file();

    match dir_name {
        "target" if has_cargo => Some(make("dev.rust.target", "Rust Cargo target/")),
        "target" if has_maven => Some(make("dev.java.maven_target", "Maven target/ output")),
        "node_modules" if has_pkg_json => Some(make("dev.node.modules", "Node.js node_modules/")),
        ".next" if has_pkg_json => Some(make("dev.node.next", "Next.js .next/ build cache")),
        ".nuxt" if has_pkg_json => Some(make("dev.node.nuxt", "Nuxt .nuxt/ build cache")),
        ".svelte-kit" if has_pkg_json => Some(make(
            "dev.node.sveltekit",
            "SvelteKit .svelte-kit/ build cache",
        )),
        ".astro" if has_pkg_json => Some(make("dev.node.astro", "Astro .astro/ cache")),
        ".vite" if has_pkg_json => Some(make("dev.node.vite", "Vite .vite/ cache")),
        ".parcel-cache" if has_pkg_json => Some(make("dev.node.parcel", "Parcel .parcel-cache/")),
        "storybook-static" if has_pkg_json => Some(make(
            "dev.node.storybook",
            "Storybook storybook-static/ output",
        )),
        "coverage" if has_pkg_json => Some(make("dev.node.coverage", "Test coverage/ report")),
        "out" if has_pkg_json => Some(make("dev.node.out", "Web build out/ output")),
        "dist" if has_pkg_json || has_cargo => Some(make("dev.build.dist", "Build output dist/")),
        ".turbo" if has_pkg_json || parent.join("turbo.json").is_file() => {
            Some(make("dev.node.turbo", "Turborepo .turbo/ cache"))
        }
        ".venv" | "venv" => Some(make("dev.python.venv", "Python virtual environment")),
        "__pycache__" => Some(make("dev.python.pycache", "Python __pycache__/")),
        ".pytest_cache" => Some(make("dev.python.pytest", "Pytest .pytest_cache/")),
        ".mypy_cache" => Some(make("dev.python.mypy", "Mypy .mypy_cache/")),
        ".ruff_cache" => Some(make("dev.python.ruff", "Ruff .ruff_cache/")),
        ".tox" => Some(make("dev.python.tox", "Tox .tox/ test environments")),
        ".nox" => Some(make("dev.python.nox", "Nox .nox/ test environments")),
        "htmlcov" => Some(make(
            "dev.python.htmlcov",
            "Python htmlcov/ coverage report",
        )),
        ".gradle" => Some(make("dev.java.gradle", "Gradle .gradle/ cache")),
        "build" if has_gradle => Some(make("dev.java.gradle_build", "Gradle build/ output")),
        "build" if has_pubspec => Some(make("dev.flutter.build", "Flutter/Dart build/ output")),
        ".dart_tool" if has_pubspec => {
            Some(make("dev.dart.tool", "Dart/Flutter .dart_tool/ cache"))
        }
        "CMakeFiles" if has_cmake => Some(make(
            "dev.cpp.cmake_files",
            "CMake CMakeFiles/ intermediates",
        )),
        "bin" if has_sibling_extension(parent, &["csproj", "fsproj", "vbproj"]) => {
            Some(make("dev.dotnet.bin", ".NET bin/ output"))
        }
        "obj" if has_sibling_extension(parent, &["csproj", "fsproj", "vbproj"]) => {
            Some(make("dev.dotnet.obj", ".NET obj/ intermediates"))
        }
        _ => None,
    }
}

pub fn discover_workspace_artifacts(
    config: &AppConfig,
    platform: Platform,
    cancel: &AtomicBool,
) -> Vec<ScanItem> {
    let mut candidates = Vec::<ArtifactCandidate>::new();

    for root in &config.workspace_roots {
        if cancel.load(Ordering::Relaxed)
            || !root.is_dir()
            || is_symlink_or_junction(root)
            || is_protected_path(root, &config.protected_whitelist)
            || is_cloud_synced_path(root)
        {
            continue;
        }

        let mut it = WalkDir::new(root)
            .follow_links(false)
            .max_depth(6)
            .into_iter();
        while let Some(entry_res) = it.next() {
            if cancel.load(Ordering::Relaxed) {
                return Vec::new();
            }
            let Ok(entry) = entry_res else {
                continue;
            };
            let path = entry.path();
            if entry.path_is_symlink() || is_symlink_or_junction(path) {
                if entry.file_type().is_dir() {
                    it.skip_current_dir();
                }
                continue;
            }
            if !entry.file_type().is_dir() {
                continue;
            }

            let dir_name = entry.file_name().to_string_lossy().to_string();
            if dir_name == ".git" || is_cloud_synced_path(path) {
                it.skip_current_dir();
                continue;
            }

            if is_protected_path(path, &config.protected_whitelist) {
                it.skip_current_dir();
                continue;
            }

            if let Some(parent) = path.parent() {
                if let Some(classified) = classify_artifact(&dir_name, parent) {
                    let project_name = classified
                        .project_root
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "workspace".to_string());
                    candidates.push(ArtifactCandidate {
                        path: path.to_path_buf(),
                        project_root: classified.project_root,
                        project_name,
                        artifact_name: classified.artifact_name,
                        rule_id: classified.rule_id,
                        kind_label: classified.kind_label,
                    });
                    it.skip_current_dir();
                }
            }
        }
    }

    candidates
        .into_par_iter()
        .filter_map(|cand| {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let metrics = measure_path(&cand.path, cancel)?;
            if metrics.size_bytes == 0 && metrics.file_count == 0 {
                return None;
            }

            let (git_status, project_days_ago) =
                inspect_project(&cand.project_root, config.dormancy_days);
            let effective_days = project_days_ago.min(metrics.modified_days_ago);

            let (risk_tier, default_selected, reason) = match git_status {
                GitStatus::DirtyGit => (
                    RiskTier::ReviewRecommended,
                    false,
                    format!(
                        "{} · Git working tree has uncommitted changes (unchecked for safety)",
                        cand.kind_label
                    ),
                ),
                GitStatus::Active => (
                    RiskTier::ReviewRecommended,
                    false,
                    format!(
                        "{} · Active project modified {}d ago (< {}d threshold)",
                        cand.kind_label, effective_days, config.dormancy_days
                    ),
                ),
                GitStatus::NotRepo if effective_days < config.dormancy_days => (
                    RiskTier::ReviewRecommended,
                    false,
                    format!(
                        "{} · Modified {}d ago (< {}d threshold)",
                        cand.kind_label, effective_days, config.dormancy_days
                    ),
                ),
                GitStatus::DormantClean | GitStatus::NotRepo => (
                    RiskTier::Safe,
                    true,
                    format!(
                        "{} · Dormant for {}d (safe to rebuild)",
                        cand.kind_label, effective_days
                    ),
                ),
            };

            let id = format!(
                "{}-{}",
                cand.rule_id,
                uuid::Uuid::new_v5(
                    &uuid::Uuid::NAMESPACE_URL,
                    cand.path.to_string_lossy().as_bytes()
                )
            );

            Some(ScanItem {
                id,
                name: format!("{} / {}", cand.project_name, cand.artifact_name),
                path: cand.path,
                category: CleanCategory::DevArtifact,
                risk_tier,
                size_bytes: metrics.size_bytes,
                file_count: metrics.file_count,
                modified_days_ago: effective_days,
                git_status,
                platform,
                default_selected,
                reason,
                rule_id: cand.rule_id.to_string(),
            })
        })
        .collect()
}

fn parse_toml_string_value(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('\'') {
        let end = rest.find('\'')?;
        return Some(rest[..end].to_string());
    }
    if let Some(rest) = trimmed.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = rest.chars();
        while let Some(ch) = chars.next() {
            match ch {
                '\\' => match chars.next()? {
                    '\\' => out.push('\\'),
                    '"' => out.push('"'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => {
                        out.push('\\');
                        out.push(other);
                    }
                },
                '"' => return Some(out),
                other => out.push(other),
            }
        }
    }
    None
}

/// Parses `build.target-dir` from a Cargo `config.toml` / `config` file.
pub fn parse_cargo_config_target_dir(content: &str) -> Option<String> {
    let mut section = String::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && !line.starts_with("[[") {
            if let Some(end) = line.find(']') {
                section = line[1..end].trim().to_ascii_lowercase();
            }
            continue;
        }
        let Some((lhs, rhs)) = line.split_once('=') else {
            continue;
        };
        let key = lhs.trim().trim_matches('"').trim_matches('\'');
        let is_target_dir = (section == "build" && key == "target-dir")
            || (section.is_empty() && key == "build.target-dir");
        if is_target_dir {
            if let Some(val) = parse_toml_string_value(rhs) {
                if !val.trim().is_empty() {
                    return Some(val);
                }
            }
        }
    }
    None
}

fn resolve_cargo_target_path(raw: &str, home_dir: &Path) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        home_dir.join(rest)
    } else {
        let p = PathBuf::from(raw);
        if p.is_absolute() {
            p
        } else {
            home_dir.join(p)
        }
    }
}

pub fn discover_shared_cargo_target_in(
    cargo_home: &Path,
    home_dir: &Path,
    env_target_dir: Option<PathBuf>,
    config: &AppConfig,
    platform: Platform,
    cancel: &AtomicBool,
) -> Vec<ScanItem> {
    if cancel.load(Ordering::Relaxed) {
        return Vec::new();
    }

    let mut candidates = Vec::<PathBuf>::new();
    if let Some(env_dir) = env_target_dir {
        if !env_dir.as_os_str().is_empty() {
            candidates.push(env_dir);
        }
    }

    for cfg_name in ["config.toml", "config"] {
        let cfg_path = cargo_home.join(cfg_name);
        if let Ok(content) = fs::read_to_string(&cfg_path) {
            if let Some(raw_dir) = parse_cargo_config_target_dir(&content) {
                candidates.push(resolve_cargo_target_path(&raw_dir, home_dir));
                break;
            }
        }
    }

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for path in candidates {
        if cancel.load(Ordering::Relaxed) || !seen.insert(path.clone()) {
            continue;
        }
        if !path.is_dir()
            || is_symlink_or_junction(&path)
            || is_protected_path(&path, &config.protected_whitelist)
            || is_cloud_synced_path(&path)
        {
            continue;
        }
        let Some(metrics) = measure_path(&path, cancel) else {
            continue;
        };
        if metrics.size_bytes == 0 && metrics.file_count == 0 {
            continue;
        }
        let id = format!(
            "dev.rust.shared_target-{}",
            uuid::Uuid::new_v5(
                &uuid::Uuid::NAMESPACE_URL,
                path.to_string_lossy().as_bytes()
            )
        );
        out.push(ScanItem {
            id,
            name: "Shared Cargo Target Directory".to_string(),
            path,
            category: CleanCategory::DevArtifact,
            risk_tier: RiskTier::ReviewRecommended,
            size_bytes: metrics.size_bytes,
            file_count: metrics.file_count,
            modified_days_ago: metrics.modified_days_ago,
            git_status: GitStatus::NotRepo,
            platform,
            default_selected: false,
            reason: "Shared Rust build target directory from CARGO_TARGET_DIR or Cargo config (review before removing)".to_string(),
            rule_id: "dev.rust.shared_target".to_string(),
        });
    }

    out
}

pub fn discover_shared_cargo_target(
    roots: &PlatformRoots,
    config: &AppConfig,
    cancel: &AtomicBool,
) -> Vec<ScanItem> {
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| roots.home_dir.join(".cargo"));
    let env_target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    discover_shared_cargo_target_in(
        &cargo_home,
        &roots.home_dir,
        env_target_dir,
        config,
        roots.platform,
        cancel,
    )
}

pub fn discover_package_stores(
    roots: &PlatformRoots,
    config: &AppConfig,
    cancel: &AtomicBool,
) -> Vec<ScanItem> {
    let mut store_targets: Vec<(String, PathBuf, &'static str, RiskTier, bool, &'static str)> =
        Vec::new();

    // 1. Rust ecosystem (CARGO_HOME & RUSTUP_HOME — never touching rustup/toolchains)
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| roots.home_dir.join(".cargo"));
    store_targets.push((
        "Cargo Registry Cache".to_string(),
        cargo_home.join("registry").join("cache"),
        "store.cargo.registry",
        RiskTier::Safe,
        true,
        "Cached .crate archives in CARGO_HOME (re-downloaded on demand)",
    ));
    store_targets.push((
        "Cargo Registry Sources".to_string(),
        cargo_home.join("registry").join("src"),
        "store.cargo.registry_src",
        RiskTier::Safe,
        true,
        "Unpacked crate sources in CARGO_HOME (re-extracted automatically by Cargo)",
    ));
    store_targets.push((
        "Cargo Git Checkouts".to_string(),
        cargo_home.join("git").join("checkouts"),
        "store.cargo.git_checkouts",
        RiskTier::Safe,
        true,
        "Checked-out Cargo Git dependency working copies (re-fetched on demand)",
    ));
    store_targets.push((
        "Cargo Git Databases".to_string(),
        cargo_home.join("git").join("db"),
        "store.cargo.git_db",
        RiskTier::Safe,
        true,
        "Bare Git dependency databases in CARGO_HOME (re-fetched on demand)",
    ));

    let rustup_home = std::env::var_os("RUSTUP_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| roots.home_dir.join(".rustup"));
    store_targets.push((
        "Rustup Downloads Cache".to_string(),
        rustup_home.join("downloads"),
        "store.rustup.downloads",
        RiskTier::Safe,
        true,
        "Rustup toolchain download remnants (installed toolchains are untouched)",
    ));
    store_targets.push((
        "Rustup Temp Files".to_string(),
        rustup_home.join("tmp"),
        "store.rustup.tmp",
        RiskTier::Safe,
        true,
        "Temporary Rustup extraction files (installed toolchains are untouched)",
    ));

    // 2. Cross-OS home-relative package caches (JS/TS, Python, Java, .NET, Go, Dart, Ruby, PHP)
    store_targets.push((
        "npm Global Cache".to_string(),
        roots.home_dir.join(".npm").join("_cacache"),
        "store.npm.dotnpm",
        RiskTier::Safe,
        true,
        "npm global _cacache store",
    ));
    store_targets.push((
        "Yarn Berry Cache".to_string(),
        roots.home_dir.join(".yarn").join("berry").join("cache"),
        "store.yarn.cache",
        RiskTier::Safe,
        true,
        "Yarn package cache (re-downloaded on demand)",
    ));
    store_targets.push((
        "Bun Package Cache".to_string(),
        roots.home_dir.join(".bun").join("install").join("cache"),
        "store.bun.cache",
        RiskTier::Safe,
        true,
        "Bun global package install cache",
    ));
    store_targets.push((
        "pnpm Store (~/.local/share)".to_string(),
        roots
            .home_dir
            .join(".local")
            .join("share")
            .join("pnpm")
            .join("store"),
        "store.pnpm.unix",
        RiskTier::ReviewRecommended,
        false,
        "pnpm content-addressable store — review before pruning",
    ));
    if let Some(deno_dir) = std::env::var_os("DENO_DIR").filter(|v| !v.is_empty()) {
        store_targets.push((
            "Deno Cache (DENO_DIR)".to_string(),
            PathBuf::from(deno_dir),
            "store.deno.cache",
            RiskTier::Safe,
            true,
            "Deno downloaded modules & compile cache",
        ));
    }

    // Python global caches (Conda/Mamba, pre-commit)
    for (label, rel) in [
        ("Conda Package Cache (.conda)", ".conda/pkgs"),
        ("Miniconda Package Cache", "miniconda3/pkgs"),
        ("Anaconda Package Cache", "anaconda3/pkgs"),
        ("Miniforge Package Cache", "miniforge3/pkgs"),
        ("Mambaforge Package Cache", "mambaforge/pkgs"),
    ] {
        store_targets.push((
            label.to_string(),
            roots.home_dir.join(rel),
            "store.conda.pkgs",
            RiskTier::Safe,
            true,
            "Conda/Mamba downloaded package archives",
        ));
    }
    store_targets.push((
        "pre-commit Global Cache".to_string(),
        roots.home_dir.join(".cache").join("pre-commit"),
        "store.precommit.cache",
        RiskTier::Safe,
        true,
        "pre-commit cached hook environments",
    ));

    // Java / Android global Gradle & Maven
    store_targets.push((
        "Gradle Global Caches".to_string(),
        roots.home_dir.join(".gradle").join("caches"),
        "store.gradle.caches",
        RiskTier::Safe,
        true,
        "Global Gradle dependency & transform caches",
    ));
    store_targets.push((
        "Gradle Daemon Logs".to_string(),
        roots.home_dir.join(".gradle").join("daemon"),
        "store.gradle.daemon",
        RiskTier::Safe,
        true,
        "Global Gradle daemon logs & registry metadata",
    ));
    store_targets.push((
        "Maven Local Repository (~/.m2)".to_string(),
        roots.home_dir.join(".m2").join("repository"),
        "store.maven.repo",
        RiskTier::ReviewRecommended,
        false,
        "Maven downloaded JAR & POM repository — review before pruning",
    ));

    // .NET NuGet global packages
    store_targets.push((
        "NuGet Global Packages".to_string(),
        roots.home_dir.join(".nuget").join("packages"),
        "store.nuget.packages",
        RiskTier::ReviewRecommended,
        false,
        "NuGet global package store — review before pruning",
    ));

    // Go module download cache
    let gopath = std::env::var_os("GOPATH")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| roots.home_dir.join("go"));
    store_targets.push((
        "Go Module Download Cache".to_string(),
        gopath
            .join("pkg")
            .join("mod")
            .join("cache")
            .join("download"),
        "store.go.modcache",
        RiskTier::Safe,
        true,
        "Go module zip download cache (re-downloaded on demand)",
    ));

    // Dart / Flutter, Composer, Bundler home paths
    store_targets.push((
        "Dart / Flutter Pub Cache".to_string(),
        roots.home_dir.join(".pub-cache"),
        "store.dart.pub",
        RiskTier::Safe,
        true,
        "Dart & Flutter Pub package cache",
    ));
    store_targets.push((
        "Composer Cache (~/.composer)".to_string(),
        roots.home_dir.join(".composer").join("cache"),
        "store.composer.cache",
        RiskTier::Safe,
        true,
        "PHP Composer downloaded package cache",
    ));
    store_targets.push((
        "Bundler Cache (~/.bundle)".to_string(),
        roots.home_dir.join(".bundle").join("cache"),
        "store.bundler.cache",
        RiskTier::Safe,
        true,
        "Ruby Bundler gem cache",
    ));

    // 3. Windows LocalAppData / RoamingAppData caches
    if let Some(ref local) = roots.local_app_data {
        store_targets.push((
            "npm Cache (_cacache)".to_string(),
            local.join("npm-cache"),
            "store.npm.cache",
            RiskTier::Safe,
            true,
            "npm global HTTP & tarball cache",
        ));
        store_targets.push((
            "pnpm Content Store".to_string(),
            local.join("pnpm").join("store"),
            "store.pnpm.store",
            RiskTier::ReviewRecommended,
            false,
            "pnpm hard-linked package store — review before pruning",
        ));
        store_targets.push((
            "Yarn Cache".to_string(),
            local.join("Yarn").join("Cache"),
            "store.yarn.cache",
            RiskTier::Safe,
            true,
            "Yarn package cache (re-downloaded on demand)",
        ));
        store_targets.push((
            "Deno Cache".to_string(),
            local.join("deno"),
            "store.deno.cache",
            RiskTier::Safe,
            true,
            "Deno downloaded modules & compile cache",
        ));
        store_targets.push((
            "node-gyp Cache".to_string(),
            local.join("node-gyp").join("Cache"),
            "store.node_gyp.cache",
            RiskTier::Safe,
            true,
            "node-gyp cached Node headers for native addons",
        ));
        store_targets.push((
            "Electron Download Cache".to_string(),
            local.join("electron").join("Cache"),
            "store.electron.cache",
            RiskTier::Safe,
            true,
            "Electron prebuilt binary download cache",
        ));
        store_targets.push((
            "electron-builder Cache".to_string(),
            local.join("electron-builder").join("Cache"),
            "store.electron_builder.cache",
            RiskTier::Safe,
            true,
            "electron-builder packaging tool & binary cache",
        ));
        store_targets.push((
            "Tauri Download Cache".to_string(),
            local.join("tauri"),
            "store.tauri.cache",
            RiskTier::Safe,
            true,
            "Tauri bundler tool & sidecar download cache",
        ));
        store_targets.push((
            "Playwright Browsers (ms-playwright)".to_string(),
            local.join("ms-playwright"),
            "store.playwright.browsers",
            RiskTier::LargeAsset,
            false,
            "Playwright downloaded browser binaries (LargeAsset — review before removing)",
        ));
        store_targets.push((
            "Cypress Binary Cache".to_string(),
            local.join("Cypress").join("Cache"),
            "store.cypress.cache",
            RiskTier::LargeAsset,
            false,
            "Cypress downloaded test runner binaries (LargeAsset — review before removing)",
        ));
        store_targets.push((
            "pip Download Cache".to_string(),
            local.join("pip").join("cache"),
            "store.pip.cache",
            RiskTier::Safe,
            true,
            "Python pip wheel & HTTP cache",
        ));
        store_targets.push((
            "uv Package Cache".to_string(),
            local.join("uv").join("cache"),
            "store.uv.cache",
            RiskTier::Safe,
            true,
            "uv fast Python package & wheel cache",
        ));
        store_targets.push((
            "Poetry Cache".to_string(),
            local.join("pypoetry").join("Cache"),
            "store.poetry.cache",
            RiskTier::Safe,
            true,
            "Python Poetry dependency & artifact cache",
        ));
        store_targets.push((
            "Conda LocalAppData Packages".to_string(),
            local.join("conda").join("conda").join("pkgs"),
            "store.conda.pkgs",
            RiskTier::Safe,
            true,
            "Conda/Mamba downloaded package archives",
        ));
        store_targets.push((
            "Mamba Package Cache".to_string(),
            local.join("mamba").join("pkgs"),
            "store.conda.pkgs",
            RiskTier::Safe,
            true,
            "Conda/Mamba downloaded package archives",
        ));
        store_targets.push((
            "pre-commit Cache".to_string(),
            local.join("pre-commit"),
            "store.precommit.cache",
            RiskTier::Safe,
            true,
            "pre-commit cached hook environments",
        ));
        store_targets.push((
            "Ruff Global Cache".to_string(),
            local.join("ruff").join("cache"),
            "store.ruff.cache",
            RiskTier::Safe,
            true,
            "Ruff Python linter global cache",
        ));
        store_targets.push((
            "NuGet v3 HTTP Cache".to_string(),
            local.join("NuGet").join("v3-cache"),
            "store.nuget.v3cache",
            RiskTier::Safe,
            true,
            "NuGet v3 HTTP metadata cache",
        ));
        store_targets.push((
            "Go Build Cache (go-build)".to_string(),
            local.join("go-build"),
            "store.go.build",
            RiskTier::Safe,
            true,
            "Go compiler build cache (rebuilt automatically)",
        ));
        store_targets.push((
            "Dart / Flutter Pub Cache".to_string(),
            local.join("Pub").join("Cache"),
            "store.dart.pub",
            RiskTier::Safe,
            true,
            "Dart & Flutter Pub package cache",
        ));
        store_targets.push((
            "Composer Cache".to_string(),
            local.join("Composer"),
            "store.composer.cache",
            RiskTier::Safe,
            true,
            "PHP Composer downloaded package cache",
        ));
    }

    if let Some(ref roaming) = roots.roaming_app_data {
        store_targets.push((
            "npm Cache (Roaming)".to_string(),
            roaming.join("npm-cache"),
            "store.npm.roaming",
            RiskTier::Safe,
            true,
            "npm global package cache",
        ));
    }

    // 4. macOS ~/Library/Caches & Linux $XDG_CACHE_HOME (~/.cache)
    let unix_cache = roots
        .xdg_cache_home
        .clone()
        .or_else(|| roots.library_dir.as_ref().map(|l| l.join("Caches")));

    if let Some(ref ucache) = unix_cache {
        store_targets.push((
            "uv Cache".to_string(),
            ucache.join("uv"),
            "store.uv.unix",
            RiskTier::Safe,
            true,
            "uv Python resolver & wheel cache",
        ));
        store_targets.push((
            "Yarn Cache".to_string(),
            ucache.join(if roots.platform == Platform::Macos {
                "Yarn"
            } else {
                "yarn"
            }),
            "store.yarn.cache",
            RiskTier::Safe,
            true,
            "Yarn package cache (re-downloaded on demand)",
        ));
        store_targets.push((
            "Deno Cache".to_string(),
            ucache.join("deno"),
            "store.deno.cache",
            RiskTier::Safe,
            true,
            "Deno downloaded modules & compile cache",
        ));
        store_targets.push((
            "node-gyp Cache".to_string(),
            ucache.join("node-gyp"),
            "store.node_gyp.cache",
            RiskTier::Safe,
            true,
            "node-gyp cached Node headers for native addons",
        ));
        store_targets.push((
            "Electron Download Cache".to_string(),
            ucache.join("electron"),
            "store.electron.cache",
            RiskTier::Safe,
            true,
            "Electron prebuilt binary download cache",
        ));
        store_targets.push((
            "electron-builder Cache".to_string(),
            ucache.join("electron-builder"),
            "store.electron_builder.cache",
            RiskTier::Safe,
            true,
            "electron-builder packaging tool & binary cache",
        ));
        store_targets.push((
            "Tauri Download Cache".to_string(),
            ucache.join("tauri"),
            "store.tauri.cache",
            RiskTier::Safe,
            true,
            "Tauri bundler tool & sidecar download cache",
        ));
        store_targets.push((
            "Playwright Browsers (ms-playwright)".to_string(),
            ucache.join("ms-playwright"),
            "store.playwright.browsers",
            RiskTier::LargeAsset,
            false,
            "Playwright downloaded browser binaries (LargeAsset — review before removing)",
        ));
        store_targets.push((
            "Cypress Binary Cache".to_string(),
            ucache.join("Cypress"),
            "store.cypress.cache",
            RiskTier::LargeAsset,
            false,
            "Cypress downloaded test runner binaries (LargeAsset — review before removing)",
        ));
        store_targets.push((
            "Poetry Cache".to_string(),
            ucache.join("pypoetry"),
            "store.poetry.cache",
            RiskTier::Safe,
            true,
            "Python Poetry dependency & artifact cache",
        ));
        store_targets.push((
            "pre-commit Cache".to_string(),
            ucache.join("pre-commit"),
            "store.precommit.cache",
            RiskTier::Safe,
            true,
            "pre-commit cached hook environments",
        ));
        store_targets.push((
            "Ruff Global Cache".to_string(),
            ucache.join("ruff"),
            "store.ruff.cache",
            RiskTier::Safe,
            true,
            "Ruff Python linter global cache",
        ));
        store_targets.push((
            "NuGet v3 HTTP Cache".to_string(),
            ucache.join("NuGet").join("v3-cache"),
            "store.nuget.v3cache",
            RiskTier::Safe,
            true,
            "NuGet v3 HTTP metadata cache",
        ));
        store_targets.push((
            "Go Build Cache (go-build)".to_string(),
            ucache.join("go-build"),
            "store.go.build",
            RiskTier::Safe,
            true,
            "Go compiler build cache (rebuilt automatically)",
        ));
        store_targets.push((
            "Composer Cache".to_string(),
            ucache.join("composer"),
            "store.composer.cache",
            RiskTier::Safe,
            true,
            "PHP Composer downloaded package cache",
        ));
    }

    if let Some(ref local_share) = roots.local_share_dir {
        store_targets.push((
            "NuGet v3 HTTP Cache".to_string(),
            local_share.join("NuGet").join("v3-cache"),
            "store.nuget.v3cache",
            RiskTier::Safe,
            true,
            "NuGet v3 HTTP metadata cache",
        ));
    }

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (name, path, rule_id, risk, default_selected, reason) in store_targets {
        if cancel.load(Ordering::Relaxed) || !seen.insert(path.clone()) {
            continue;
        }
        if !path.exists()
            || is_symlink_or_junction(&path)
            || is_protected_path(&path, &config.protected_whitelist)
            || is_cloud_synced_path(&path)
        {
            continue;
        }
        let Some(metrics) = measure_path(&path, cancel) else {
            continue;
        };
        if metrics.size_bytes == 0 && metrics.file_count == 0 {
            continue;
        }
        let id = format!(
            "{}-{}",
            rule_id,
            uuid::Uuid::new_v5(
                &uuid::Uuid::NAMESPACE_URL,
                path.to_string_lossy().as_bytes()
            )
        );
        out.push(ScanItem {
            id,
            name,
            path,
            category: CleanCategory::PackageStore,
            risk_tier: risk,
            size_bytes: metrics.size_bytes,
            file_count: metrics.file_count,
            modified_days_ago: metrics.modified_days_ago,
            git_status: GitStatus::NotRepo,
            platform: roots.platform,
            default_selected,
            reason: reason.to_string(),
            rule_id: rule_id.to_string(),
        });
    }
    out
}

pub fn discover_ai_models(
    roots: &PlatformRoots,
    config: &AppConfig,
    cancel: &AtomicBool,
) -> Vec<ScanItem> {
    if !config.include_ai_models {
        return Vec::new();
    }

    let mut out = Vec::new();

    // 1. Hugging Face Hub: models--org--name
    let hf_hub = std::env::var_os("HF_HOME")
        .map(|p| PathBuf::from(p).join("hub"))
        .unwrap_or_else(|| {
            roots
                .home_dir
                .join(".cache")
                .join("huggingface")
                .join("hub")
        });
    if hf_hub.is_dir() && !is_symlink_or_junction(&hf_hub) {
        if let Ok(entries) = fs::read_dir(&hf_hub) {
            for entry in entries.flatten() {
                if cancel.load(Ordering::Relaxed) {
                    return out;
                }
                let path = entry.path();
                if !path.is_dir()
                    || is_symlink_or_junction(&path)
                    || is_protected_path(&path, &config.protected_whitelist)
                {
                    continue;
                }
                let raw_name = entry.file_name().to_string_lossy().to_string();
                if !raw_name.starts_with("models--") {
                    continue;
                }
                let display = raw_name.trim_start_matches("models--").replace("--", "/");
                if let Some(metrics) = measure_path(&path, cancel) {
                    if metrics.size_bytes > 0 {
                        let id = format!(
                            "ai.hf-{}",
                            uuid::Uuid::new_v5(
                                &uuid::Uuid::NAMESPACE_URL,
                                path.to_string_lossy().as_bytes()
                            )
                        );
                        out.push(ScanItem {
                            id,
                            name: format!("Hugging Face · {display}"),
                            path,
                            category: CleanCategory::AiModel,
                            risk_tier: RiskTier::LargeAsset,
                            size_bytes: metrics.size_bytes,
                            file_count: metrics.file_count,
                            modified_days_ago: metrics.modified_days_ago,
                            git_status: GitStatus::NotRepo,
                            platform: roots.platform,
                            default_selected: false,
                            reason: "Local Hugging Face model weights (LargeAsset — never auto-selected)".to_string(),
                            rule_id: "ai.huggingface.model".to_string(),
                        });
                    }
                }
            }
        }
    }

    // 2. Ollama Models store
    let ollama_dir = std::env::var_os("OLLAMA_MODELS")
        .map(PathBuf::from)
        .unwrap_or_else(|| roots.home_dir.join(".ollama").join("models"));
    if ollama_dir.is_dir()
        && !is_symlink_or_junction(&ollama_dir)
        && !is_protected_path(&ollama_dir, &config.protected_whitelist)
    {
        if let Some(metrics) = measure_path(&ollama_dir, cancel) {
            if metrics.size_bytes > 0 {
                let id = format!(
                    "ai.ollama-{}",
                    uuid::Uuid::new_v5(
                        &uuid::Uuid::NAMESPACE_URL,
                        ollama_dir.to_string_lossy().as_bytes()
                    )
                );
                out.push(ScanItem {
                    id,
                    name: "Ollama Local Models Store".to_string(),
                    path: ollama_dir,
                    category: CleanCategory::AiModel,
                    risk_tier: RiskTier::LargeAsset,
                    size_bytes: metrics.size_bytes,
                    file_count: metrics.file_count,
                    modified_days_ago: metrics.modified_days_ago,
                    git_status: GitStatus::NotRepo,
                    platform: roots.platform,
                    default_selected: false,
                    reason: "Ollama quantized weights & blobs (LargeAsset — never auto-selected)"
                        .to_string(),
                    rule_id: "ai.ollama.models".to_string(),
                });
            }
        }
    }

    // 3. LM Studio Models
    for lm_root in [
        roots
            .home_dir
            .join(".cache")
            .join("lm-studio")
            .join("models"),
        roots.home_dir.join(".lmstudio").join("models"),
    ] {
        if !lm_root.is_dir() || is_symlink_or_junction(&lm_root) {
            continue;
        }
        if let Ok(publishers) = fs::read_dir(&lm_root) {
            for pub_entry in publishers.flatten() {
                if cancel.load(Ordering::Relaxed) {
                    return out;
                }
                let path = pub_entry.path();
                if !path.is_dir()
                    || is_symlink_or_junction(&path)
                    || is_protected_path(&path, &config.protected_whitelist)
                {
                    continue;
                }
                let pub_name = pub_entry.file_name().to_string_lossy().to_string();
                if let Some(metrics) = measure_path(&path, cancel) {
                    if metrics.size_bytes > 0 {
                        let id = format!(
                            "ai.lmstudio-{}",
                            uuid::Uuid::new_v5(
                                &uuid::Uuid::NAMESPACE_URL,
                                path.to_string_lossy().as_bytes()
                            )
                        );
                        out.push(ScanItem {
                            id,
                            name: format!("LM Studio · {pub_name}"),
                            path,
                            category: CleanCategory::AiModel,
                            risk_tier: RiskTier::LargeAsset,
                            size_bytes: metrics.size_bytes,
                            file_count: metrics.file_count,
                            modified_days_ago: metrics.modified_days_ago,
                            git_status: GitStatus::NotRepo,
                            platform: roots.platform,
                            default_selected: false,
                            reason: "LM Studio local GGUF/MLX weights (LargeAsset — never auto-selected)".to_string(),
                            rule_id: "ai.lmstudio.models".to_string(),
                        });
                    }
                }
            }
        }
    }

    out
}

const SKIPPED_DRIVE_TOP_DIRS: &[&str] = &[
    "$recycle.bin",
    "system volume information",
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "recovery",
    "perflogs",
    "msocache",
    "config.msi",
    "documents and settings",
    "users",
    "home",
    "system",
    "library",
    "applications",
    "usr",
    "var",
    "etc",
    "bin",
    "sbin",
    "proc",
    "sys",
    "dev",
    "boot",
    "volumes",
    "mnt",
    "media",
];

fn normalize_drive_root_path(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if trimmed.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        PathBuf::from(format!("{trimmed}\\"))
    } else {
        PathBuf::from(trimmed)
    }
}

/// Discovers drive-level temp/cache folders (in both Quick & Deep profiles) plus safe top-level
/// developer project trees & AI model stores on explicitly selected drive roots (e.g. `C:\`, `E:\`).
pub fn discover_selected_drive_items(
    target_drives: &[String],
    config: &AppConfig,
    profile: crate::models::ScanProfile,
    platform: Platform,
    cancel: &AtomicBool,
) -> Vec<ScanItem> {
    let mut out = Vec::new();
    let mut dynamic_workspace_roots = Vec::<PathBuf>::new();

    for raw_drive in target_drives {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let trimmed = raw_drive.trim();
        if trimmed.is_empty() {
            continue;
        }
        let drive_root = normalize_drive_root_path(trimmed);
        if !drive_root.is_dir() || is_symlink_or_junction(&drive_root) {
            continue;
        }
        let drive_label = trimmed.trim_end_matches(['\\', '/']);

        // 1. Direct drive-level temp & shader/crash cache directories (Quick & Deep)
        for (sub_name, category, rule_id, desc) in [
            (
                "Temp",
                CleanCategory::SystemTemp,
                "win.temp",
                "Drive temporary working directory (unlocked children cleaned safely)",
            ),
            (
                "tmp",
                CleanCategory::SystemTemp,
                "win.temp",
                "Drive temporary working directory (unlocked children cleaned safely)",
            ),
            (
                ".cache",
                CleanCategory::SystemTemp,
                "drive.dotcache",
                "Drive-level cache folder",
            ),
            (
                "ShaderCache",
                CleanCategory::ShaderCache,
                "drive.shadercache",
                "Drive-level compiled GPU shader cache",
            ),
            (
                "CrashDumps",
                CleanCategory::CrashLogs,
                "drive.crashdumps",
                "Drive-level crash dump folder",
            ),
        ] {
            let candidate = drive_root.join(sub_name);
            if !candidate.is_dir()
                || is_symlink_or_junction(&candidate)
                || is_protected_path(&candidate, &config.protected_whitelist)
                || is_cloud_synced_path(&candidate)
            {
                continue;
            }
            if let Some(metrics) = measure_path(&candidate, cancel) {
                if metrics.size_bytes > 0 {
                    let id = format!(
                        "{}-{}",
                        rule_id,
                        uuid::Uuid::new_v5(
                            &uuid::Uuid::NAMESPACE_URL,
                            candidate.to_string_lossy().as_bytes()
                        )
                    );
                    out.push(ScanItem {
                        id,
                        name: format!("{drive_label} · {sub_name}"),
                        path: candidate,
                        category,
                        risk_tier: RiskTier::Safe,
                        size_bytes: metrics.size_bytes,
                        file_count: metrics.file_count,
                        modified_days_ago: metrics.modified_days_ago,
                        git_status: GitStatus::NotRepo,
                        platform,
                        default_selected: true,
                        reason: desc.to_string(),
                        rule_id: rule_id.to_string(),
                    });
                }
            }
        }

        if profile != crate::models::ScanProfile::DeepWorkspace {
            continue;
        }

        // 2. Drive-hosted AI model directories (e.g. E:\ollama\models, E:\huggingface\hub)
        if config.include_ai_models {
            for (rel_path, label, rule_id) in [
                ("ollama/models", "Ollama Models", "ai.ollama.models"),
                (".ollama/models", "Ollama Models", "ai.ollama.models"),
                (
                    "huggingface/hub",
                    "Hugging Face Hub",
                    "ai.huggingface.model",
                ),
                (
                    ".cache/huggingface/hub",
                    "Hugging Face Hub",
                    "ai.huggingface.model",
                ),
                ("lmstudio/models", "LM Studio Models", "ai.lmstudio.models"),
                (".lmstudio/models", "LM Studio Models", "ai.lmstudio.models"),
            ] {
                let ai_dir = drive_root.join(rel_path);
                if !ai_dir.is_dir()
                    || is_symlink_or_junction(&ai_dir)
                    || is_protected_path(&ai_dir, &config.protected_whitelist)
                {
                    continue;
                }
                if let Some(metrics) = measure_path(&ai_dir, cancel) {
                    if metrics.size_bytes > 0 {
                        let id = format!(
                            "{}-{}",
                            rule_id,
                            uuid::Uuid::new_v5(
                                &uuid::Uuid::NAMESPACE_URL,
                                ai_dir.to_string_lossy().as_bytes()
                            )
                        );
                        out.push(ScanItem {
                            id,
                            name: format!("{drive_label} · {label}"),
                            path: ai_dir,
                            category: CleanCategory::AiModel,
                            risk_tier: RiskTier::LargeAsset,
                            size_bytes: metrics.size_bytes,
                            file_count: metrics.file_count,
                            modified_days_ago: metrics.modified_days_ago,
                            git_status: GitStatus::NotRepo,
                            platform,
                            default_selected: false,
                            reason: "Drive-hosted local AI model weights (LargeAsset — never auto-selected)"
                                .to_string(),
                            rule_id: rule_id.to_string(),
                        });
                    }
                }
            }
        }

        // 3. Enumerate safe non-system top-level directories on the selected drive for dev artifacts
        if let Ok(entries) = fs::read_dir(&drive_root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() || is_symlink_or_junction(&path) || is_cloud_synced_path(&path) {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                let lower = name.to_lowercase();
                if lower.starts_with('$')
                    || lower.starts_with('.')
                    || SKIPPED_DRIVE_TOP_DIRS.contains(&lower.as_str())
                    || matches!(
                        lower.as_str(),
                        "temp" | "tmp" | "shadercache" | "crashdumps"
                    )
                    || is_protected_path(&path, &config.protected_whitelist)
                {
                    continue;
                }
                dynamic_workspace_roots.push(path);
            }
        }
    }

    if !dynamic_workspace_roots.is_empty() && !cancel.load(Ordering::Relaxed) {
        let mut drive_cfg = config.clone();
        drive_cfg.workspace_roots = dynamic_workspace_roots;
        out.extend(discover_workspace_artifacts(&drive_cfg, platform, cancel));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::normalize_drive_root_path;
    use std::path::PathBuf;

    #[test]
    fn normalize_drive_root_path_appends_backslash_to_bare_windows_drives() {
        assert_eq!(normalize_drive_root_path("E:"), PathBuf::from(r"E:\"));
        assert_eq!(normalize_drive_root_path(" c: "), PathBuf::from(r"c:\"));
        assert_eq!(normalize_drive_root_path(r"E:\"), PathBuf::from(r"E:\"));
        assert_eq!(
            normalize_drive_root_path("/mnt/data"),
            PathBuf::from("/mnt/data")
        );
    }
}
