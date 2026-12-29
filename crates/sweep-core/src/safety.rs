use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use walkdir::WalkDir;

#[derive(Debug, Clone, Copy)]
pub struct PathMetrics {
    pub size_bytes: u64,
    pub file_count: u64,
    pub modified_days_ago: u64,
}

const SENSITIVE_DIR_NAMES: &[&str] = &[
    ".ssh",
    ".gnupg",
    ".aws",
    ".kube",
    "keychains",
    "dpapi",
    "credentials",
    ".git",
    "local storage",
    "indexeddb",
    "session storage",
    "extension state",
    "sync data",
    "network",
];

const SENSITIVE_FILE_NAMES: &[&str] = &[
    "cookies",
    "cookies.sqlite",
    "login data",
    "login data for account",
    "web data",
    "history",
    "bookmarks",
    "bookmarks.bak",
    "key4.db",
    "logins.json",
    "places.sqlite",
    "cert9.db",
    "formhistory.sqlite",
    "id_rsa",
    "id_ed25519",
];

const CRITICAL_ROOT_PATHS: &[&str] = &[
    "/",
    "/system",
    "/library",
    "/library/keychains",
    "/applications",
    "/usr",
    "/bin",
    "/sbin",
    "/etc",
    "/var",
    "/boot",
    "/dev",
    "/proc",
    "/sys",
    "/home",
    "/users",
    "c:/",
    "c:/windows",
    "c:/program files",
    "c:/program files (x86)",
    "c:/programdata",
    "c:/users",
];

#[derive(Debug, Clone)]
struct NormalizedPath {
    drive: Option<String>,
    rooted: bool,
    segments: Vec<String>,
    posix_lower: String,
}

fn lexically_normalize(path: &Path) -> NormalizedPath {
    let raw = path.to_string_lossy().replace('\\', "/");
    let bytes = raw.as_bytes();
    let (drive, rest) = if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        (
            Some(format!("{}:", (bytes[0] as char).to_ascii_lowercase())),
            &raw[2..],
        )
    } else {
        (None, raw.as_str())
    };

    let rooted = rest.starts_with('/');
    let mut segments: Vec<String> = Vec::new();
    for part in rest.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            if let Some(last) = segments.last() {
                if last != ".." {
                    segments.pop();
                    continue;
                }
            }
            if !rooted && drive.is_none() {
                segments.push("..".to_string());
            }
        } else {
            segments.push(part.to_lowercase());
        }
    }

    let posix_lower = match (&drive, rooted) {
        (Some(d), true) => {
            if segments.is_empty() {
                format!("{d}/")
            } else {
                format!("{d}/{}", segments.join("/"))
            }
        }
        (Some(d), false) => {
            if segments.is_empty() {
                d.clone()
            } else {
                format!("{d}/{}", segments.join("/"))
            }
        }
        (None, true) => {
            if segments.is_empty() {
                "/".to_string()
            } else {
                format!("/{}", segments.join("/"))
            }
        }
        (None, false) => segments.join("/"),
    };

    NormalizedPath {
        drive,
        rooted,
        segments,
        posix_lower,
    }
}

fn is_home_root(norm: &NormalizedPath) -> bool {
    if norm.rooted && norm.segments.len() == 2 && !norm.segments[1].is_empty() {
        let first = norm.segments[0].as_str();
        if (norm.drive.is_some() && first == "users")
            || (norm.drive.is_none() && (first == "users" || first == "home"))
        {
            return true;
        }
    }
    if let Some(home) = dirs::home_dir() {
        if norm.posix_lower == lexically_normalize(&home).posix_lower {
            return true;
        }
    }
    false
}

/// Returns true when the path touches a hard-protected OS root, user home root,
/// security/keychain store, browser credential/history/cookie/Network artifact,
/// `.git` folder, or user-configured whitelist.
pub fn is_protected_path(path: &Path, whitelist: &[PathBuf]) -> bool {
    let norm = lexically_normalize(path);

    // Protect filesystem & drive roots like /, C:\, D:\
    if (norm.rooted || norm.drive.is_some()) && norm.segments.is_empty() {
        return true;
    }

    if CRITICAL_ROOT_PATHS
        .iter()
        .any(|root| norm.posix_lower == *root)
    {
        return true;
    }

    if is_home_root(&norm) {
        return true;
    }

    // Check user whitelist (both inside a whitelisted dir AND an ancestor of a whitelisted dir)
    for protected in whitelist {
        let p_norm = lexically_normalize(protected);
        let p_str = p_norm.posix_lower.as_str();
        let n_str = norm.posix_lower.as_str();
        let n_prefix = if n_str.ends_with('/') {
            n_str.to_string()
        } else {
            format!("{n_str}/")
        };
        let p_prefix = if p_str.ends_with('/') {
            p_str.to_string()
        } else {
            format!("{p_str}/")
        };
        if n_str == p_str || n_str.starts_with(&p_prefix) || p_str.starts_with(&n_prefix) {
            return true;
        }
    }

    // Check sensitive components after lexical resolution of `.` and `..`
    for comp in &norm.segments {
        if SENSITIVE_DIR_NAMES.contains(&comp.as_str())
            || SENSITIVE_FILE_NAMES.contains(&comp.as_str())
        {
            return true;
        }
    }

    false
}

/// Detects symlinks and Windows NTFS junctions/reparse points without resolving them.
pub fn is_symlink_or_junction(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    false
}

/// Detects cloud-synced storage folders (OneDrive, Google Drive, iCloud, Dropbox).
pub fn is_cloud_synced_path(path: &Path) -> bool {
    let lower = path.to_string_lossy().to_lowercase().replace('\\', "/");
    let markers = [
        "/onedrive",
        "/google drive",
        "/my drive",
        "g:/my drive",
        "/mobile documents/",
        "com~apple~clouddocs",
        "/dropbox",
    ];
    markers.iter().any(|m| lower.contains(m))
}

pub fn days_ago_from_system_time(mtime: SystemTime, now_secs: u64) -> u64 {
    let Ok(dur) = mtime.duration_since(UNIX_EPOCH) else {
        return 0;
    };
    let mtime_secs = dur.as_secs();
    now_secs.saturating_sub(mtime_secs) / 86_400
}

pub fn current_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Measures size, file count, and most recent modification age of a file or directory.
/// Never follows symlinks or NTFS junctions.
pub fn measure_path(path: &Path, cancel: &AtomicBool) -> Option<PathMetrics> {
    if cancel.load(Ordering::Relaxed) || !path.exists() || is_symlink_or_junction(path) {
        return None;
    }

    let now_secs = current_epoch_secs();
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.is_file() {
        let modified_days_ago = meta
            .modified()
            .map(|m| days_ago_from_system_time(m, now_secs))
            .unwrap_or(0);
        return Some(PathMetrics {
            size_bytes: meta.len(),
            file_count: 1,
            modified_days_ago,
        });
    }

    let mut total_bytes: u64 = 0;
    let mut file_count: u64 = 0;
    let mut newest_mtime_secs: u64 = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut it = WalkDir::new(path).follow_links(false).into_iter();
    while let Some(entry_res) = it.next() {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let Ok(entry) = entry_res else {
            continue;
        };
        if entry.path_is_symlink() || is_symlink_or_junction(entry.path()) {
            if entry.file_type().is_dir() {
                it.skip_current_dir();
            }
            continue;
        }
        if let Ok(em) = entry.metadata() {
            if let Ok(modified) = em.modified() {
                if let Ok(dur) = modified.duration_since(UNIX_EPOCH) {
                    if dur.as_secs() > newest_mtime_secs {
                        newest_mtime_secs = dur.as_secs();
                    }
                }
            }
            if em.is_file() {
                total_bytes = total_bytes.saturating_add(em.len());
                file_count = file_count.saturating_add(1);
            }
        }
    }

    let modified_days_ago = if newest_mtime_secs > 0 {
        now_secs.saturating_sub(newest_mtime_secs) / 86_400
    } else {
        0
    };

    Some(PathMetrics {
        size_bytes: total_bytes,
        file_count,
        modified_days_ago,
    })
}

/// Returns true if `target_drives` is empty (All Disks) or if `path` resides on one of the selected drives/mounts.
pub fn path_matches_target_drives(path: &Path, target_drives: &[String]) -> bool {
    let active_targets: Vec<&str> = target_drives
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if active_targets.is_empty() {
        return true;
    }

    let path_norm = lexically_normalize(path);
    for raw_target in active_targets {
        let target_norm = lexically_normalize(Path::new(raw_target));
        if target_norm.drive.is_some() && target_norm.segments.is_empty() {
            if path_norm.drive == target_norm.drive {
                return true;
            }
            continue;
        }

        if target_norm.posix_lower == "/" {
            let p = path_norm.posix_lower.as_str();
            if path_norm.drive.is_none()
                && !p.starts_with("/volumes/")
                && !p.starts_with("/mnt/")
                && !p.starts_with("/media/")
            {
                return true;
            }
            continue;
        }

        let base = target_norm.posix_lower.trim_end_matches('/');
        if !base.is_empty()
            && (path_norm.posix_lower == base
                || path_norm.posix_lower.starts_with(&format!("{base}/")))
        {
            return true;
        }
    }

    false
}
