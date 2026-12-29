use clap::error::ErrorKind;
use clap::{Parser, Subcommand, ValueEnum};
use serde::Serialize;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use sweep_core::cleaner::{build_dry_run, execute_clean, load_history};
use sweep_core::models::{
    AppConfig, CleanMode, RiskTier, ScanItem, ScanProfile, ScanSummary, SweepError,
};
use sweep_core::platforms::all_platform_rule_info;
use sweep_core::{
    default_journal_path, default_settings_path, load_settings, run_scan_for_drives,
    run_workspace_scan_for_drives,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum CliProfile {
    Quick,
    Deep,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliMaxRisk {
    Safe,
    Review,
    Large,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliMode {
    Trash,
    Permanent,
}

#[derive(Debug, Parser)]
#[command(
    name = "sweep-cli",
    version,
    about = "Cross-platform system, developer, and AI cache cleaner CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Scan system, developer, and AI caches
    Scan {
        #[arg(long)]
        drive: Vec<String>,
        #[arg(long)]
        workspace: Vec<PathBuf>,
        #[arg(long, default_value_t = 14)]
        dormant_days: u64,
        #[arg(long, value_enum, default_value_t = CliProfile::Deep)]
        profile: CliProfile,
        #[arg(long)]
        workspace_only: bool,
        #[arg(long)]
        json: bool,
    },
    /// Preview eligible cleanup items without deleting anything
    DryRun {
        #[arg(long)]
        drive: Vec<String>,
        #[arg(long)]
        workspace: Vec<PathBuf>,
        #[arg(long, default_value_t = 14)]
        dormant_days: u64,
        #[arg(long, value_enum, default_value_t = CliProfile::Deep)]
        profile: CliProfile,
        #[arg(long)]
        workspace_only: bool,
        #[arg(long, value_enum, default_value_t = CliMaxRisk::Safe)]
        max_risk: CliMaxRisk,
        #[arg(long, value_enum, default_value_t = CliMode::Trash)]
        mode: CliMode,
        #[arg(long)]
        json: bool,
    },
    /// Execute cleanup (defaults to OS Trash)
    Clean {
        #[arg(long)]
        drive: Vec<String>,
        #[arg(long)]
        workspace: Vec<PathBuf>,
        #[arg(long, default_value_t = 14)]
        dormant_days: u64,
        #[arg(long, value_enum, default_value_t = CliProfile::Deep)]
        profile: CliProfile,
        #[arg(long)]
        workspace_only: bool,
        #[arg(long, value_enum, default_value_t = CliMaxRisk::Safe)]
        max_risk: CliMaxRisk,
        #[arg(long, conflicts_with = "permanent")]
        trash: bool,
        #[arg(long, conflicts_with = "trash")]
        permanent: bool,
        #[arg(long)]
        confirm: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Show cleanup session audit history
    History {
        #[arg(long)]
        json: bool,
    },
    /// List supported platform rules (Windows, macOS, Linux)
    Platforms {
        #[arg(long)]
        json: bool,
    },
}

#[derive(Serialize)]
struct PlatformsOutput {
    current_platform: sweep_core::models::Platform,
    platforms: Vec<sweep_core::models::PlatformRuleInfo>,
}

#[derive(Serialize)]
struct JsonError<'a> {
    error: &'a str,
    message: String,
}

fn sweep_error_code(err: &SweepError) -> &'static str {
    match err {
        SweepError::ConfirmationRequired => "confirmation_required",
        SweepError::ProtectedPath(_) => "protected_path",
        SweepError::Io(_) => "io_error",
        SweepError::Json(_) => "json_error",
    }
}

fn format_json_error(code: &str, message: impl Into<String>) -> String {
    let payload = JsonError {
        error: code,
        message: message.into(),
    };
    serde_json::to_string_pretty(&payload)
        .unwrap_or_else(|_| format!(r#"{{"error":"{code}","message":"Serialization error"}}"#))
}

fn print_json_error(code: &str, message: impl Into<String>) -> ExitCode {
    println!("{}", format_json_error(code, message));
    ExitCode::FAILURE
}

fn build_config(workspace: Vec<PathBuf>, dormant_days: u64) -> AppConfig {
    let mut cfg = load_settings(&default_settings_path());
    cfg.dormancy_days = dormant_days;
    if !workspace.is_empty() {
        cfg.workspace_roots = workspace;
    }
    cfg
}

fn execute_cli_scan(
    profile: CliProfile,
    workspace_only: bool,
    drives: &[String],
    cfg: &AppConfig,
    cancel: &AtomicBool,
) -> ScanSummary {
    if workspace_only {
        return run_workspace_scan_for_drives(cfg, drives, cancel, |_| {});
    }
    let scan_profile = match profile {
        CliProfile::Quick => ScanProfile::QuickSystem,
        CliProfile::Deep => ScanProfile::DeepWorkspace,
    };
    run_scan_for_drives(scan_profile, cfg, drives, cancel, |_| {})
}

fn filter_eligible_ids(items: &[ScanItem], max_risk: CliMaxRisk) -> Vec<String> {
    items
        .iter()
        .filter(|item| match max_risk {
            CliMaxRisk::Safe => item.default_selected && item.risk_tier == RiskTier::Safe,
            CliMaxRisk::Review => {
                item.risk_tier == RiskTier::Safe || item.risk_tier == RiskTier::ReviewRecommended
            }
            CliMaxRisk::Large => item.risk_tier != RiskTier::Blocked,
        })
        .map(|item| item.id.clone())
        .collect()
}

fn print_json<T: Serialize>(value: &T) -> ExitCode {
    match serde_json::to_string_pretty(value) {
        Ok(s) => {
            println!("{s}");
            ExitCode::SUCCESS
        }
        Err(err) => print_json_error("serialization_error", err.to_string()),
    }
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(parsed) => parsed,
        Err(err) => {
            let wants_json = std::env::args_os().any(|a| a == "--json");
            if wants_json
                && !matches!(
                    err.kind(),
                    ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
                )
            {
                return print_json_error("invalid_arguments", err.to_string().trim().to_string());
            }
            err.exit();
        }
    };
    let cancel = AtomicBool::new(false);

    match cli.command {
        Commands::Scan {
            drive,
            workspace,
            dormant_days,
            profile,
            workspace_only,
            json,
        } => {
            let cfg = build_config(workspace, dormant_days);
            let summary = execute_cli_scan(profile, workspace_only, &drive, &cfg, &cancel);
            if json {
                return print_json(&summary);
            }
            println!(
                "Sweep scan ({}) found {} items ({} bytes)",
                summary.platform.display_name(),
                summary.item_count,
                summary.total_bytes
            );
            ExitCode::SUCCESS
        }
        Commands::DryRun {
            drive,
            workspace,
            dormant_days,
            profile,
            workspace_only,
            max_risk,
            mode,
            json,
        } => {
            let cfg = build_config(workspace, dormant_days);
            let summary = execute_cli_scan(profile, workspace_only, &drive, &cfg, &cancel);
            let selected_ids = filter_eligible_ids(&summary.items, max_risk);
            let clean_mode = match mode {
                CliMode::Trash => CleanMode::Trash,
                CliMode::Permanent => CleanMode::Permanent,
            };
            let report = build_dry_run(&summary.items, &selected_ids, clean_mode, &cfg);
            if json {
                return print_json(&report);
            }
            println!(
                "Dry-Run: {} items, {} bytes ({:?})",
                report.item_count, report.total_bytes, report.mode
            );
            ExitCode::SUCCESS
        }
        Commands::Clean {
            drive,
            workspace,
            dormant_days,
            profile,
            workspace_only,
            max_risk,
            trash,
            permanent,
            confirm,
            json,
        } => {
            let cfg = build_config(workspace, dormant_days);
            let mode = if permanent && !trash {
                CleanMode::Permanent
            } else {
                CleanMode::Trash
            };
            let summary = execute_cli_scan(profile, workspace_only, &drive, &cfg, &cancel);
            let selected_ids = filter_eligible_ids(&summary.items, max_risk);
            let journal = default_journal_path();
            match execute_clean(
                &summary.items,
                &selected_ids,
                mode,
                confirm.as_deref(),
                &cfg,
                &journal,
            ) {
                Ok(receipt) => {
                    if json {
                        return print_json(&receipt);
                    }
                    println!(
                        "Cleaned {} items, freed {} bytes ({:?})",
                        receipt.cleaned_count, receipt.freed_bytes, receipt.mode
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    if json {
                        return print_json_error(sweep_error_code(&err), err.to_string());
                    }
                    eprintln!("Clean failed: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::History { json } => {
            let history = load_history(&default_journal_path());
            if json {
                return print_json(&history);
            }
            println!("Recorded cleanup sessions: {}", history.len());
            ExitCode::SUCCESS
        }
        Commands::Platforms { json } => {
            let payload = PlatformsOutput {
                current_platform: sweep_core::models::Platform::current(),
                platforms: all_platform_rule_info(),
            };
            if json {
                return print_json(&payload);
            }
            for info in payload.platforms {
                println!(
                    "{}: {} rules",
                    info.platform.display_name(),
                    info.rule_count
                );
            }
            ExitCode::SUCCESS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_eligible_ids_respects_risk_tiers() {
        let mk = |id: &str, risk: RiskTier, default_selected: bool| ScanItem {
            id: id.to_string(),
            name: id.to_string(),
            path: PathBuf::from(id),
            category: sweep_core::models::CleanCategory::SystemTemp,
            risk_tier: risk,
            size_bytes: 100,
            file_count: 1,
            modified_days_ago: 20,
            git_status: sweep_core::models::GitStatus::NotRepo,
            platform: sweep_core::models::Platform::Linux,
            default_selected,
            reason: String::new(),
            rule_id: "test".to_string(),
        };
        let items = vec![
            mk("safe-default", RiskTier::Safe, true),
            mk("safe-unselected", RiskTier::Safe, false),
            mk("review", RiskTier::ReviewRecommended, false),
            mk("large", RiskTier::LargeAsset, false),
            mk("blocked", RiskTier::Blocked, false),
        ];

        assert_eq!(
            filter_eligible_ids(&items, CliMaxRisk::Safe),
            vec!["safe-default"]
        );
        assert_eq!(
            filter_eligible_ids(&items, CliMaxRisk::Review),
            vec!["safe-default", "safe-unselected", "review"]
        );
        assert_eq!(
            filter_eligible_ids(&items, CliMaxRisk::Large),
            vec!["safe-default", "safe-unselected", "review", "large"]
        );
    }

    #[test]
    fn cli_flags_enforce_trash_permanent_conflict_and_profile_workspace_only() {
        let conflict = Cli::try_parse_from(["sweep-cli", "clean", "--trash", "--permanent"]);
        assert!(conflict.is_err());

        let dry_run = Cli::try_parse_from([
            "sweep-cli",
            "dry-run",
            "--profile",
            "quick",
            "--workspace-only",
            "--json",
        ])
        .unwrap();
        assert!(matches!(
            dry_run.command,
            Commands::DryRun {
                profile: CliProfile::Quick,
                workspace_only: true,
                json: true,
                ..
            }
        ));

        let clean = Cli::try_parse_from([
            "sweep-cli",
            "clean",
            "--profile",
            "quick",
            "--workspace-only",
            "--permanent",
            "--json",
        ])
        .unwrap();
        assert!(matches!(
            clean.command,
            Commands::Clean {
                profile: CliProfile::Quick,
                workspace_only: true,
                permanent: true,
                json: true,
                ..
            }
        ));
    }

    #[test]
    fn json_error_contract_serializes_code_and_message() {
        let err = SweepError::ConfirmationRequired;
        let json_str = format_json_error(sweep_error_code(&err), err.to_string());
        let parsed: serde_json::Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(parsed["error"], "confirmation_required");
        assert!(parsed["message"].as_str().unwrap().contains("DELETE"));
    }

    #[test]
    fn execute_cli_scan_workspace_only_respects_drive_filter() {
        let dir =
            std::env::temp_dir().join(format!("sweep-cli-ws-drive-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let proj = dir.join("demo");
        std::fs::create_dir_all(proj.join("target/debug")).unwrap();
        std::fs::write(proj.join("Cargo.toml"), b"[package]\nname = \"demo\"\n").unwrap();
        std::fs::write(proj.join("target/debug/demo.rlib"), vec![0u8; 2048]).unwrap();

        let cfg = AppConfig {
            dormancy_days: 14,
            workspace_roots: vec![dir.clone()],
            protected_whitelist: vec![],
            include_orphaned_apps: false,
            include_ai_models: false,
            scan_profile: ScanProfile::DeepWorkspace,
        };
        let cancel = AtomicBool::new(false);

        let unfiltered = execute_cli_scan(CliProfile::Deep, true, &[], &cfg, &cancel);
        let mismatch =
            execute_cli_scan(CliProfile::Deep, true, &[r"Z:\".to_string()], &cfg, &cancel);
        let _ = std::fs::remove_dir_all(&dir);

        assert!(unfiltered.items.iter().any(|i| i.name.contains("demo")));
        assert!(mismatch.items.is_empty());
    }
}
