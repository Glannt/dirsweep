//! Small helpers shared by every module.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// `\\?\D:\x` -> `D:\x`, `\\?\UNC\srv\x` -> `\\srv\x`. External programs (git, npm) reject the
/// verbatim prefix that `canonicalize` adds.
pub fn plain_path(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p.to_path_buf()
    }
}

/// A `Command` that never flashes a console window when started from the GUI.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut c = Command::new(program);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

pub fn fmt_bytes(b: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{b} B")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}

pub fn fmt_age(d: Duration) -> String {
    let s = d.as_secs();
    match s {
        0..3600 => format!("{}m", s / 60),
        3600..86_400 => format!("{}h", s / 3600),
        _ => format!("{}d", s / 86_400),
    }
}

/// `2026-12-14T10:00:00Z` without a date crate.
pub fn utc_stamp(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // civil_from_days, Howard Hinnant
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Newest mtime of any file under `dir`, skipping directories `skip_dir` rejects and symlinks.
/// Stops after `cap` files.
/// shortcut: sampling `cap` files, enough to tell "this week" from "last year"; walk all if exactness matters.
pub fn newest_mtime(dir: &Path, cap: usize, skip_dir: &dyn Fn(&str) -> bool) -> Option<SystemTime> {
    let mut newest: Option<SystemTime> = None;
    let mut seen = 0usize;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                if !skip_dir(&e.file_name().to_string_lossy()) {
                    stack.push(e.path());
                }
                continue;
            }
            if let Ok(t) = e.metadata().and_then(|m| m.modified()) {
                newest = Some(newest.map_or(t, |n| n.max(t)));
            }
            seen += 1;
            if seen >= cap {
                return newest;
            }
        }
    }
    newest
}

pub fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_strips_verbatim() {
        assert_eq!(plain_path(Path::new(r"\\?\D:\a")), PathBuf::from(r"D:\a"));
        assert_eq!(
            plain_path(Path::new(r"\\?\UNC\srv\s")),
            PathBuf::from(r"\\srv\s")
        );
        assert_eq!(plain_path(Path::new(r"D:\a")), PathBuf::from(r"D:\a"));
    }

    #[test]
    fn formats() {
        assert_eq!(fmt_bytes(512), "512 B");
        assert_eq!(fmt_bytes(6 * 1024 * 1024), "6.0 MiB");
        assert_eq!(fmt_age(Duration::from_secs(3 * 86_400)), "3d");
        assert_eq!(fmt_age(Duration::from_secs(7200)), "2h");
        assert_eq!(
            utc_stamp(UNIX_EPOCH + Duration::from_secs(1_781_431_200)),
            "2026-06-14T10:00:00Z"
        );
    }
}
