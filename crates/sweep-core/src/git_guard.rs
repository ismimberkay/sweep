use crate::models::GitStatus;
use crate::safety::{current_epoch_secs, days_ago_from_system_time, is_symlink_or_junction};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::UNIX_EPOCH;

const IGNORED_ARTIFACT_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".next",
    "dist",
    ".turbo",
    ".venv",
    "venv",
    "__pycache__",
    ".pytest_cache",
    ".gradle",
    "bin",
    "obj",
];

fn latest_source_mtime_secs(project_root: &Path) -> u64 {
    let mut newest: u64 = 0;

    let mut check_dir = |dir: &Path, depth: usize| {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if is_symlink_or_junction(&path) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if IGNORED_ARTIFACT_DIRS.contains(&name.as_str()) {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if let Ok(dur) = modified.duration_since(UNIX_EPOCH) {
                        if dur.as_secs() > newest {
                            newest = dur.as_secs();
                        }
                    }
                }
                if depth == 0 && meta.is_dir() {
                    if let Ok(sub_entries) = fs::read_dir(&path) {
                        for sub in sub_entries.flatten().take(64) {
                            if let Ok(sub_meta) = sub.metadata() {
                                if let Ok(modified) = sub_meta.modified() {
                                    if let Ok(dur) = modified.duration_since(UNIX_EPOCH) {
                                        if dur.as_secs() > newest {
                                            newest = dur.as_secs();
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    };

    check_dir(project_root, 0);
    newest
}

fn has_git_dirty_markers(git_dir: &Path) -> bool {
    for marker in [
        "index.lock",
        "MERGE_HEAD",
        "REBASE_HEAD",
        "CHERRY_PICK_HEAD",
        "BISECT_LOG",
        "SWEEP_DIRTY",
    ] {
        if git_dir.join(marker).exists() {
            return true;
        }
    }
    false
}

fn check_git_porcelain(project_root: &Path, git_dir: &Path) -> bool {
    // Only invoke `git` when `.git/objects` exists (avoids spawning for synthetic test stubs)
    if !git_dir.join("objects").is_dir() {
        return false;
    }

    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(project_root)
        .args(["status", "--porcelain", "--untracked-files=no"]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }

    let Ok(output) = cmd.output() else {
        return false;
    };

    if !output.status.success() {
        return false;
    }

    !String::from_utf8_lossy(&output.stdout).trim().is_empty()
}

/// Inspects a project root for `.git` state and working-tree dormancy without blocking on huge artifact folders.
pub fn inspect_project(project_root: &Path, dormancy_days: u64) -> (GitStatus, u64) {
    let now_secs = current_epoch_secs();
    let newest_src_secs = latest_source_mtime_secs(project_root);
    let modified_days_ago = if newest_src_secs > 0 {
        now_secs.saturating_sub(newest_src_secs) / 86_400
    } else {
        fs::metadata(project_root)
            .and_then(|m| m.modified())
            .map(|t| days_ago_from_system_time(t, now_secs))
            .unwrap_or(0)
    };

    let git_dir = project_root.join(".git");
    if !git_dir.exists() {
        return (GitStatus::NotRepo, modified_days_ago);
    }

    if has_git_dirty_markers(&git_dir) || check_git_porcelain(project_root, &git_dir) {
        return (GitStatus::DirtyGit, modified_days_ago);
    }

    // Heuristic for synthetic repos without git objects: source files edited after `.git/index`
    if let Ok(index_meta) = fs::metadata(git_dir.join("index")) {
        if let Ok(index_mtime) = index_meta.modified() {
            if let Ok(index_dur) = index_mtime.duration_since(UNIX_EPOCH) {
                if newest_src_secs > index_dur.as_secs().saturating_add(2) {
                    return (GitStatus::DirtyGit, modified_days_ago);
                }
            }
        }
    }

    if modified_days_ago < dormancy_days {
        (GitStatus::Active, modified_days_ago)
    } else {
        (GitStatus::DormantClean, modified_days_ago)
    }
}
