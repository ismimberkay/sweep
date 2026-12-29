use crate::models::{
    AppConfig, CleanMode, CleanReceipt, CleanedItemRecord, DryRunReport, Platform, RiskTier,
    ScanItem, SkippedItem, SweepError,
};
use crate::safety::{is_protected_path, is_symlink_or_junction, measure_path};
use chrono::Utc;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use uuid::Uuid;

pub fn build_dry_run(
    items: &[ScanItem],
    selected_ids: &[String],
    mode: CleanMode,
    config: &AppConfig,
) -> DryRunReport {
    let selected: HashSet<&str> = selected_ids.iter().map(String::as_str).collect();
    let mut eligible = Vec::new();
    let mut blocked_skipped = Vec::new();
    let mut total_bytes: u64 = 0;

    for item in items {
        if !selected.contains(item.id.as_str()) {
            continue;
        }
        if item.risk_tier == RiskTier::Blocked
            || is_protected_path(&item.path, &config.protected_whitelist)
        {
            blocked_skipped.push(SkippedItem {
                path: item.path.clone(),
                reason: "Blocked by Sweep safety policy or user whitelist".to_string(),
            });
            continue;
        }
        if is_symlink_or_junction(&item.path) {
            blocked_skipped.push(SkippedItem {
                path: item.path.clone(),
                reason: "Symlink or junction target skipped for safety".to_string(),
            });
            continue;
        }
        total_bytes = total_bytes.saturating_add(item.size_bytes);
        eligible.push(item.clone());
    }

    DryRunReport {
        total_bytes,
        item_count: eligible.len(),
        mode,
        items: eligible,
        blocked_skipped,
    }
}

fn is_container_root_item(item: &ScanItem) -> bool {
    matches!(
        item.rule_id.as_str(),
        "win.temp" | "win.windows_temp" | "win.inetcache" | "win.shader.nv_cache_programdata"
    ) && item.path.is_dir()
}

fn delete_single_path(path: &Path, mode: CleanMode) -> Result<(), String> {
    match mode {
        CleanMode::Trash => trash::delete(path).map_err(|e| e.to_string()),
        CleanMode::Permanent => {
            if path.is_dir() {
                fs::remove_dir_all(path).map_err(|e| e.to_string())
            } else {
                fs::remove_file(path).map_err(|e| e.to_string())
            }
        }
    }
}

pub fn execute_clean(
    items: &[ScanItem],
    selected_ids: &[String],
    mode: CleanMode,
    confirm_token: Option<&str>,
    config: &AppConfig,
    journal_path: &Path,
) -> Result<CleanReceipt, SweepError> {
    if mode == CleanMode::Permanent {
        let valid = matches!(confirm_token, Some("DELETE") | Some("SİL"));
        if !valid {
            return Err(SweepError::ConfirmationRequired);
        }
    }

    let dry_run = build_dry_run(items, selected_ids, mode, config);
    let mut skipped_items = dry_run.blocked_skipped;
    let mut cleaned_records = Vec::new();
    let mut freed_bytes: u64 = 0;

    for item in &dry_run.items {
        if !item.path.exists() {
            skipped_items.push(SkippedItem {
                path: item.path.clone(),
                reason: "Path no longer exists".to_string(),
            });
            continue;
        }
        if is_protected_path(&item.path, &config.protected_whitelist)
            || is_symlink_or_junction(&item.path)
        {
            skipped_items.push(SkippedItem {
                path: item.path.clone(),
                reason: "Blocked by safety guard during execution".to_string(),
            });
            continue;
        }

        if is_container_root_item(item) {
            let entries = match fs::read_dir(&item.path) {
                Ok(entries) => entries,
                Err(err) => {
                    skipped_items.push(SkippedItem {
                        path: item.path.clone(),
                        reason: format!("Skipped (unreadable container): {err}"),
                    });
                    continue;
                }
            };

            let cancel = AtomicBool::new(false);
            let mut item_freed_bytes: u64 = 0;
            let mut cleaned_children: usize = 0;

            for entry in entries.flatten() {
                let child_path = entry.path();
                if is_protected_path(&child_path, &config.protected_whitelist)
                    || is_symlink_or_junction(&child_path)
                {
                    skipped_items.push(SkippedItem {
                        path: child_path,
                        reason: "Blocked by safety guard during execution".to_string(),
                    });
                    continue;
                }

                let child_bytes = measure_path(&child_path, &cancel)
                    .map(|m| m.size_bytes)
                    .unwrap_or(0);

                match delete_single_path(&child_path, mode) {
                    Ok(()) => {
                        item_freed_bytes = item_freed_bytes.saturating_add(child_bytes);
                        cleaned_children += 1;
                    }
                    Err(err) => {
                        skipped_items.push(SkippedItem {
                            path: child_path,
                            reason: format!("Skipped (locked or in use): {err}"),
                        });
                    }
                }
            }

            if cleaned_children > 0 {
                freed_bytes = freed_bytes.saturating_add(item_freed_bytes);
                cleaned_records.push(CleanedItemRecord {
                    id: item.id.clone(),
                    name: item.name.clone(),
                    path: item.path.clone(),
                    category: item.category,
                    size_bytes: item_freed_bytes,
                });
            }
            continue;
        }

        match delete_single_path(&item.path, mode) {
            Ok(()) => {
                freed_bytes = freed_bytes.saturating_add(item.size_bytes);
                cleaned_records.push(CleanedItemRecord {
                    id: item.id.clone(),
                    name: item.name.clone(),
                    path: item.path.clone(),
                    category: item.category,
                    size_bytes: item.size_bytes,
                });
            }
            Err(err) => {
                skipped_items.push(SkippedItem {
                    path: item.path.clone(),
                    reason: format!("Skipped (locked or in use): {err}"),
                });
            }
        }
    }

    let receipt = CleanReceipt {
        session_id: Uuid::new_v4().to_string(),
        timestamp_utc: Utc::now().to_rfc3339(),
        platform: Platform::current(),
        mode,
        freed_bytes,
        cleaned_count: cleaned_records.len(),
        skipped_items,
        items: cleaned_records,
    };

    append_receipt(journal_path, &receipt)?;
    Ok(receipt)
}

fn append_receipt(journal_path: &Path, receipt: &CleanReceipt) -> Result<(), SweepError> {
    if let Some(parent) = journal_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut history = load_history(journal_path);
    history.insert(0, receipt.clone());
    if history.len() > 200 {
        history.truncate(200);
    }
    let json = serde_json::to_string_pretty(&history)?;
    fs::write(journal_path, json)?;
    Ok(())
}

pub fn load_history(journal_path: &Path) -> Vec<CleanReceipt> {
    let Ok(raw) = fs::read_to_string(journal_path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<CleanReceipt>>(&raw).unwrap_or_default()
}

pub fn lifetime_reclaimed_bytes(journal_path: &Path) -> u64 {
    load_history(journal_path)
        .into_iter()
        .fold(0u64, |acc, r| acc.saturating_add(r.freed_bytes))
}
