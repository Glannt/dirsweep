//! Delete candidates: Recycle Bin by default, guard re-checked per item, every result logged.

use crate::Candidate;
use crate::safety::PathGuard;
use crate::util::{fmt_bytes, plain_path, utc_stamp};
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DeleteMode {
    #[default]
    Trash,
    Permanent,
}

#[derive(Clone, Debug, Default)]
pub struct DeleteOptions {
    /// 0 = rayon default.
    pub jobs: usize,
    pub mode: DeleteMode,
    /// `None` = no log file.
    pub log_path: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub enum DeleteEvent {
    Deleted { path: PathBuf, freed: u64 },
    Failed { path: PathBuf, error: String },
}

#[derive(Debug, Default)]
pub struct DeleteSummary {
    pub deleted: Vec<PathBuf>,
    pub failures: Vec<(PathBuf, String)>,
    pub bytes_freed: u64,
    pub log_path: Option<PathBuf>,
}

/// `%LOCALAPPDATA%\dirsweep\deleted-<timestamp>.log`
pub fn default_log_path(now: SystemTime) -> Option<PathBuf> {
    let stamp = utc_stamp(now).replace([':', '-'], "");
    crate::util::env_path("LOCALAPPDATA")
        .map(|d| d.join("dirsweep").join(format!("deleted-{stamp}.log")))
}

/// Drops candidates nested in another candidate, keeping the outer one.
pub fn dedup_nested(cands: &[Candidate]) -> Vec<&Candidate> {
    let mut sorted: Vec<&Candidate> = cands.iter().collect();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    let mut kept: Vec<&Candidate> = vec![];
    for c in sorted {
        if !kept.last().is_some_and(|k| c.path.starts_with(&k.path)) {
            kept.push(c);
        }
    }
    kept
}

fn clear_readonly(dir: &Path) {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(e.path());
            } else if let Ok(md) = e.metadata() {
                let mut p = md.permissions();
                if p.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    p.set_readonly(false);
                    let _ = std::fs::set_permissions(e.path(), p);
                }
            }
        }
    }
}

fn remove_permanent(path: &Path) -> Result<(), String> {
    let mut last = String::new();
    for attempt in 0..4 {
        if attempt == 3 {
            clear_readonly(path);
        }
        match std::fs::remove_dir_all(path) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    Err(last)
}

fn remove_trash(path: &Path, bytes: u64) -> Result<(), String> {
    // trash 5.4 only recycles: an item too large for the Recycle Bin fails and stays in place.
    // Say why up front instead of a vague shell error.
    if let Some(cap) = recycle_capacity(path).filter(|&cap| bytes > cap) {
        return Err(format!(
            "larger than the Recycle Bin of this drive ({} > {}): use permanent delete",
            fmt_bytes(bytes),
            fmt_bytes(cap)
        ));
    }
    trash::delete(plain_path(path)).map_err(|e| e.to_string())
}

/// Max Recycle Bin size of the drive holding `path`, from the per-volume Explorer setting.
/// `None` when it cannot be read; cached per drive (spawns `mountvol` once).
pub fn recycle_capacity(path: &Path) -> Option<u64> {
    static CACHE: Mutex<Option<HashMap<String, Option<u64>>>> = Mutex::new(None);
    let plain = plain_path(path).display().to_string();
    let drive = plain
        .get(..2)
        .filter(|d| d.ends_with(':'))?
        .to_ascii_uppercase();
    let mut cache = CACHE.lock().unwrap();
    *cache
        .get_or_insert_with(HashMap::new)
        .entry(drive.clone())
        .or_insert_with(|| read_capacity(&drive))
}

fn read_capacity(drive: &str) -> Option<u64> {
    let out = crate::util::command("mountvol")
        .arg(format!("{drive}\\"))
        .arg("/L")
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let guid = text.split('{').nth(1)?.split('}').next()?;
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(format!(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{{{guid}}}"
        ))
        .ok()?;
    let mb: u32 = key.get_value("MaxCapacity").ok()?;
    Some(u64::from(mb) * 1024 * 1024)
}

/// Candidates that the Recycle Bin of their drive cannot hold (by on-disk size).
pub fn too_big_for_trash<'a>(cands: impl IntoIterator<Item = &'a Candidate>) -> Vec<&'a Candidate> {
    cands
        .into_iter()
        .filter(|c| recycle_capacity(&c.path).is_some_and(|cap| c.bytes > cap))
        .collect()
}

pub fn delete_all(
    cands: &[Candidate],
    opts: &DeleteOptions,
    cancel: &AtomicBool,
    on: &(dyn Fn(DeleteEvent) + Sync),
) -> DeleteSummary {
    let log = opts.log_path.as_ref().and_then(|p| {
        std::fs::create_dir_all(p.parent()?).ok()?;
        File::options()
            .create(true)
            .append(true)
            .open(p)
            .ok()
            .map(Mutex::new)
    });
    let mut guards: HashMap<PathBuf, Result<PathGuard, String>> = HashMap::new();
    for c in cands {
        guards
            .entry(c.root.clone())
            .or_insert_with(|| PathGuard::new(&c.root).map_err(|e| e.to_string()));
    }
    let mode_name = match opts.mode {
        DeleteMode::Trash => "trash",
        DeleteMode::Permanent => "permanent",
    };
    let deleted = Mutex::new(vec![]);
    let failures = Mutex::new(vec![]);
    let run = || {
        dedup_nested(cands).par_iter().for_each(|c| {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let result = guards[&c.root]
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|g| g.check_for_delete(&c.path))
                .and_then(|p| match opts.mode {
                    DeleteMode::Trash => remove_trash(&p, c.bytes),
                    DeleteMode::Permanent => remove_permanent(&p),
                });
            match result {
                Ok(()) => {
                    if let Some(f) = &log {
                        let line = format!(
                            "{}\t{}\t{}\t{}\n",
                            utc_stamp(SystemTime::now()),
                            mode_name,
                            fmt_bytes(c.freed),
                            plain_path(&c.path).display()
                        );
                        let _ = f.lock().unwrap().write_all(line.as_bytes());
                    }
                    on(DeleteEvent::Deleted {
                        path: c.path.clone(),
                        freed: c.freed,
                    });
                    deleted.lock().unwrap().push((c.path.clone(), c.freed));
                }
                Err(error) => {
                    if let Some(f) = &log {
                        let line = format!(
                            "{}\tFAILED-{}\t{}\t{}\t{}\n",
                            utc_stamp(SystemTime::now()),
                            mode_name,
                            fmt_bytes(c.freed),
                            plain_path(&c.path).display(),
                            error.replace(['\n', '\r'], " ")
                        );
                        let _ = f.lock().unwrap().write_all(line.as_bytes());
                    }
                    on(DeleteEvent::Failed {
                        path: c.path.clone(),
                        error: error.clone(),
                    });
                    failures.lock().unwrap().push((c.path.clone(), error));
                }
            }
        })
    };
    match rayon::ThreadPoolBuilder::new()
        .num_threads(opts.jobs)
        .build()
    {
        Ok(pool) => pool.install(run),
        Err(_) => run(),
    }
    let deleted = deleted.into_inner().unwrap();
    DeleteSummary {
        bytes_freed: deleted.iter().map(|(_, b)| b).sum(),
        deleted: deleted.into_iter().map(|(p, _)| p).collect(),
        failures: failures.into_inner().unwrap(),
        log_path: log.and(opts.log_path.clone()),
    }
}
