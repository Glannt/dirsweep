//! Disk usage view: how much space each direct child of a folder takes. Read-only.

use crate::size::measure_until;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub is_dir: bool,
    pub bytes: u64,
    pub files: u64,
}

/// Measures every direct child of `dir` and calls `on` once per child as it finishes: files
/// first, then folders in parallel. Symlinks and junctions are skipped: their space belongs
/// to their target. Returns `Ok(false)` when `cancel` stopped it. Entries already sent are
/// complete; the ones still missing were never sent.
/// shortcut: each folder is walked by one thread, so one huge child bounds the time; split
/// its walk across threads if that is too slow.
pub fn children(
    dir: &Path,
    cancel: &AtomicBool,
    on: &(dyn Fn(Entry) + Sync),
) -> std::io::Result<bool> {
    let mut dirs = vec![];
    for e in std::fs::read_dir(dir)?.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            dirs.push(e.path());
        } else if let Ok(md) = e.metadata() {
            on(Entry {
                path: e.path(),
                is_dir: false,
                bytes: md.len(),
                files: 1,
            });
        }
    }
    dirs.par_iter().for_each(|d| {
        let m = measure_until(d, false, cancel);
        if !cancel.load(Ordering::Relaxed) {
            on(Entry {
                path: d.clone(),
                is_dir: true,
                bytes: m.bytes,
                files: m.files,
            });
        }
    });
    Ok(!cancel.load(Ordering::Relaxed))
}
