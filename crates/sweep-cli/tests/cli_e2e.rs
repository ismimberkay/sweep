use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct TempCliWorkspace {
    root: PathBuf,
}

impl TempCliWorkspace {
    fn new(label: &str) -> Self {
        let unique = format!(
            "sweep-cli-e2e-{}-{}-{}",
            label,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let root = std::env::temp_dir().join(unique);
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for TempCliWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_sweep-cli")
}

#[test]
fn cli_platforms_json_returns_valid_schema_with_empty_stderr() {
    let output = Command::new(cli_bin())
        .args(["platforms", "--json"])
        .output()
        .expect("failed to run sweep-cli platforms");

    assert_eq!(output.status.code(), Some(0));
    assert!(
        output.stderr.is_empty(),
        "expected empty stderr, got: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("invalid JSON on stdout");
    assert!(json.get("current_platform").is_some());
    let platforms = json
        .get("platforms")
        .and_then(|v| v.as_array())
        .expect("platforms array missing");
    assert_eq!(platforms.len(), 3);
    for entry in platforms {
        assert!(entry.get("platform").and_then(|v| v.as_str()).is_some());
        assert!(entry.get("rule_count").and_then(|v| v.as_u64()).is_some());
        assert!(entry.get("highlights").and_then(|v| v.as_array()).is_some());
    }
}

#[test]
fn cli_scan_workspace_json_returns_valid_scan_summary() {
    let ws = TempCliWorkspace::new("scan");
    let proj = ws.path().join("sample-crate");
    fs::create_dir_all(proj.join("target/debug")).unwrap();
    fs::write(proj.join("Cargo.toml"), "[package]\nname = \"sample\"\n").unwrap();
    fs::write(proj.join("target/debug/sample.bin"), vec![b'z'; 2048]).unwrap();

    let output = Command::new(cli_bin())
        .args([
            "scan",
            "--workspace",
            &ws.path().to_string_lossy(),
            "--dormant-days",
            "0",
            "--profile",
            "deep",
            "--workspace-only",
            "--json",
        ])
        .output()
        .expect("failed to run sweep-cli scan");

    assert_eq!(output.status.code(), Some(0));
    assert!(
        output.stderr.is_empty(),
        "expected empty stderr, got: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("invalid JSON on stdout");
    assert!(json.get("scan_id").and_then(|v| v.as_str()).is_some());
    assert!(json.get("platform").and_then(|v| v.as_str()).is_some());
    assert_eq!(
        json.get("profile").and_then(|v| v.as_str()),
        Some("deep_workspace")
    );
    assert!(json.get("total_bytes").and_then(|v| v.as_u64()).is_some());
    assert!(json
        .get("selected_bytes")
        .and_then(|v| v.as_u64())
        .is_some());
    assert!(json.get("item_count").and_then(|v| v.as_u64()).is_some());
    assert_eq!(json.get("cancelled").and_then(|v| v.as_bool()), Some(false));

    let items = json
        .get("items")
        .and_then(|v| v.as_array())
        .expect("items array missing");
    assert!(
        items.iter().any(|item| {
            item.get("path")
                .and_then(|p| p.as_str())
                .map(|p| p.contains("sample-crate"))
                .unwrap_or(false)
        }),
        "expected temp workspace sample-crate target in scan output"
    );
}

#[test]
fn cli_dry_run_workspace_json_previews_without_deleting() {
    let ws = TempCliWorkspace::new("dryrun");
    let proj = ws.path().join("node-app");
    let nm_file = proj.join("node_modules/pkg/index.js");
    fs::create_dir_all(nm_file.parent().unwrap()).unwrap();
    fs::write(proj.join("package.json"), "{}").unwrap();
    fs::write(&nm_file, vec![b'n'; 1024]).unwrap();

    let output = Command::new(cli_bin())
        .args([
            "dry-run",
            "--workspace",
            &ws.path().to_string_lossy(),
            "--dormant-days",
            "0",
            "--workspace-only",
            "--max-risk",
            "safe",
            "--mode",
            "trash",
            "--json",
        ])
        .output()
        .expect("failed to run sweep-cli dry-run");

    assert_eq!(output.status.code(), Some(0));
    assert!(
        output.stderr.is_empty(),
        "expected empty stderr, got: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("invalid JSON on stdout");
    assert!(json.get("total_bytes").and_then(|v| v.as_u64()).is_some());
    assert!(json.get("item_count").and_then(|v| v.as_u64()).is_some());
    assert_eq!(json.get("mode").and_then(|v| v.as_str()), Some("trash"));
    assert!(json.get("items").and_then(|v| v.as_array()).is_some());
    assert!(json
        .get("blocked_skipped")
        .and_then(|v| v.as_array())
        .is_some());

    // Dry-run must NEVER delete anything
    assert!(nm_file.exists());
}

#[test]
fn cli_history_json_returns_valid_array_with_empty_stderr() {
    let output = Command::new(cli_bin())
        .args(["history", "--json"])
        .output()
        .expect("failed to run sweep-cli history");

    assert_eq!(output.status.code(), Some(0));
    assert!(
        output.stderr.is_empty(),
        "expected empty stderr, got: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("invalid JSON on stdout");
    assert!(json.is_array(), "expected JSON array from history --json");
}

#[test]
fn cli_clean_json_error_contract_writes_stdout_with_empty_stderr() {
    let ws = TempCliWorkspace::new("clean-err");
    let proj = ws.path().join("rust-app");
    fs::create_dir_all(proj.join("target/debug")).unwrap();
    fs::write(proj.join("Cargo.toml"), "[package]\nname = \"errtest\"\n").unwrap();
    fs::write(proj.join("target/debug/bin.o"), vec![b'b'; 512]).unwrap();

    // Missing --confirm DELETE for --permanent must emit JSON error on stdout with empty stderr
    let output = Command::new(cli_bin())
        .args([
            "clean",
            "--workspace",
            &ws.path().to_string_lossy(),
            "--dormant-days",
            "0",
            "--workspace-only",
            "--permanent",
            "--json",
        ])
        .output()
        .expect("failed to run sweep-cli clean");

    assert_ne!(output.status.code(), Some(0));
    assert!(
        output.stderr.is_empty(),
        "expected empty stderr on --json error, got: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("invalid JSON error on stdout");
    assert_eq!(json["error"], "confirmation_required");
    assert!(json["message"].as_str().is_some());

    // Conflicting --trash and --permanent with --json must also emit JSON error with empty stderr
    let conflict = Command::new(cli_bin())
        .args([
            "clean",
            "--workspace-only",
            "--trash",
            "--permanent",
            "--json",
        ])
        .output()
        .expect("failed to run sweep-cli clean conflict");

    assert_ne!(conflict.status.code(), Some(0));
    assert!(conflict.stderr.is_empty());
    let conflict_json: serde_json::Value =
        serde_json::from_slice(&conflict.stdout).expect("invalid JSON error on stdout");
    assert_eq!(conflict_json["error"], "invalid_arguments");
}
