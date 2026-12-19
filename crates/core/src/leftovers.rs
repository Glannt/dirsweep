//! Flag AppData folders that match no installed program. Flag only: this module never deletes.

use crate::util::{newest_mtime, plain_path};
use serde::Serialize;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

#[derive(Clone, Debug, Default)]
pub struct InstalledApp {
    pub name: String,
    pub location: Option<PathBuf>,
    pub publisher: Option<String>,
}

/// Programs listed under the HKCU/HKLM (and WOW6432Node) Uninstall keys.
pub fn installed_apps() -> Vec<InstalledApp> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const UNINSTALL_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
    let roots = [
        (HKEY_CURRENT_USER, UNINSTALL),
        (HKEY_LOCAL_MACHINE, UNINSTALL),
        (HKEY_LOCAL_MACHINE, UNINSTALL_32),
    ];
    let mut apps = vec![];
    for (hive, path) in roots {
        let Ok(key) = RegKey::predef(hive).open_subkey_with_flags(path, KEY_READ) else {
            continue;
        };
        for sub in key.enum_keys().flatten() {
            let Ok(k) = key.open_subkey_with_flags(&sub, KEY_READ) else {
                continue;
            };
            let name: String = k.get_value("DisplayName").unwrap_or(sub);
            let location = k
                .get_value::<String, _>("InstallLocation")
                .ok()
                .filter(|s| !s.is_empty())
                .map(PathBuf::from);
            let publisher = k
                .get_value::<String, _>("Publisher")
                .ok()
                .filter(|s| !s.is_empty());
            apps.push(InstalledApp {
                name,
                location,
                publisher,
            });
        }
    }
    apps
}

/// Lowercase letters and digits only: `Antigravity IDE` -> `antigravityide`.
pub fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Windows' own folders and caches the System tab already handles.
const IGNORE: &[&str] = &[
    "microsoft",
    "packages",
    "temp",
    "d3dscache",
    "crashdumps",
    "programs",
    "connecteddevicesplatform",
    "comms",
    "publishers",
    "virtualstore",
    "history",
    "placeholdertilelogofolder",
    "npmcache",
    "npm",
    "pnpm",
    "pnpmcache",
    "pip",
    "uv",
    "yarn",
    "msplaywright",
    "docker",
    "dirsweep",
    "common",
    // Deleting these breaks other software: installer repair/uninstall, WSL distro disks.
    "packagecache",
    "wsl",
];

/// A "duplicate" still in use is a companion folder of a live app, not a leftover.
const DUPLICATE_MIN_IDLE: Duration = Duration::from_secs(30 * 86_400);

#[derive(Clone, Debug)]
pub struct DirInfo {
    pub path: PathBuf,
    pub name: String,
    pub last_active: Option<SystemTime>,
}

/// First-level folders of each of `parents`, with their newest file time (sampled).
pub fn list_dirs(parents: &[PathBuf]) -> Vec<DirInfo> {
    let mut out = vec![];
    for p in parents {
        let Ok(rd) = std::fs::read_dir(p) else {
            continue;
        };
        for e in rd.flatten() {
            if !e.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let path = e.path();
            let own = e.metadata().and_then(|m| m.modified()).ok();
            let last_active = own
                .into_iter()
                .chain(newest_mtime(&path, 5000, &|_| false))
                .max();
            out.push(DirInfo {
                name: e.file_name().to_string_lossy().into_owned(),
                path,
                last_active,
            });
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum LeftoverReason {
    NoMatchingApp,
    LikelyDuplicateOf(PathBuf),
}

#[derive(Clone, Debug, Serialize)]
pub struct Leftover {
    pub path: PathBuf,
    pub idle_secs: Option<u64>,
    pub reason: LeftoverReason,
}

fn matches_app(dir: &DirInfo, norm: &str, apps: &[InstalledApp]) -> bool {
    let dir_plain = plain_path(&dir.path).to_string_lossy().to_lowercase();
    apps.iter().any(|a| {
        let an = normalize(&a.name);
        let name_hit =
            norm.len() >= 3 && an.len() >= 3 && (an.contains(norm) || norm.contains(&an));
        let loc_hit = a.location.as_ref().is_some_and(|l| {
            plain_path(l)
                .to_string_lossy()
                .to_lowercase()
                .starts_with(&dir_plain)
        });
        let pub_hit = a
            .publisher
            .as_deref()
            .map(normalize)
            .is_some_and(|p| norm.len() >= 4 && p.contains(norm));
        name_hit || loc_hit || pub_hit
    })
}

/// Pure decision, so it can be tested without the registry.
pub fn find(
    dirs: &[DirInfo],
    apps: &[InstalledApp],
    now: SystemTime,
    min_idle: Duration,
) -> Vec<Leftover> {
    let idle = |d: &DirInfo| d.last_active.and_then(|t| now.duration_since(t).ok());
    let mut out = vec![];
    for d in dirs {
        let norm = normalize(&d.name);
        if IGNORE.contains(&norm.as_str()) {
            continue;
        }
        if !matches_app(d, &norm, apps) && idle(d).is_some_and(|i| i >= min_idle) {
            out.push(Leftover {
                path: d.path.clone(),
                idle_secs: idle(d).map(|i| i.as_secs()),
                reason: LeftoverReason::NoMatchingApp,
            });
        }
    }
    // Siblings whose names reduce to the same thing, or one a prefix of the other (>= 5 chars).
    for (i, a) in dirs.iter().enumerate() {
        for b in &dirs[i + 1..] {
            if a.path.parent() != b.path.parent() {
                continue;
            }
            let (na, nb) = (normalize(&a.name), normalize(&b.name));
            let (short, long) = if na.len() <= nb.len() {
                (&na, &nb)
            } else {
                (&nb, &na)
            };
            let already = out.iter().any(|l| l.path == b.path);
            let stale = idle(b).is_some_and(|i| i >= DUPLICATE_MIN_IDLE);
            let ignored = IGNORE.contains(&na.as_str()) || IGNORE.contains(&nb.as_str());
            if short.len() >= 5 && long.starts_with(short.as_str()) && stale && !already && !ignored
            {
                out.push(Leftover {
                    path: b.path.clone(),
                    idle_secs: idle(b).map(|i| i.as_secs()),
                    reason: LeftoverReason::LikelyDuplicateOf(a.path.clone()),
                });
            }
        }
    }
    out
}

/// The folders this tab looks at.
pub fn default_parents() -> Vec<PathBuf> {
    let local = crate::util::env_path("LOCALAPPDATA");
    let roaming = crate::util::env_path("APPDATA");
    [local.clone(), roaming, local.map(|l| l.join("Programs"))]
        .into_iter()
        .flatten()
        .collect()
}
