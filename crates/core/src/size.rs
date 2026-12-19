//! Size of a candidate: logical bytes, and the bytes deleting it would actually free.

use serde::Serialize;
use std::collections::HashSet;
use std::fs::OpenOptions;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const FILE_ATTRIBUTE_OFFLINE: u32 = 0x1000;
const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x4_0000;
const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
const CLOUD_ATTRS: u32 =
    FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Measured {
    pub bytes: u64,
    /// Bytes not shared through a hardlink and not cloud placeholders.
    pub freed: u64,
    pub files: u64,
    pub hardlinked: bool,
    pub cloud: bool,
}

/// Number of links and a volume-unique id, or `None` if the file cannot be opened.
fn link_info(path: &Path) -> Option<(u64, (u64, u64))> {
    // access 0: query attributes only, works on files other processes hold open.
    let f = OpenOptions::new()
        .access_mode(0)
        .share_mode(7)
        .open(path)
        .ok()?;
    let info = winapi_util::file::information(&f).ok()?;
    Some((
        info.number_of_links(),
        (info.volume_serial_number(), info.file_index()),
    ))
}

/// Walks `path` without following links.
/// `count_links` opens every file to read its link count (pnpm/bun stores); otherwise
/// `freed == bytes - cloud`.
/// shortcut: a file with links > 1 counts as not freed even when every link lives inside this
/// candidate; exact accounting needs a link census across the whole volume.
pub fn measure(path: &Path, count_links: bool) -> Measured {
    measure_until(path, count_links, &AtomicBool::new(false))
}

/// Like [`measure`], but stops between directories once `cancel` is set (result is partial).
pub fn measure_until(path: &Path, count_links: bool, cancel: &AtomicBool) -> Measured {
    let mut m = Measured::default();
    let mut seen = HashSet::new();
    let mut stack: Vec<PathBuf> = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(e.path());
                continue;
            }
            // On Windows this comes from the directory listing: no extra syscall.
            let Ok(md) = e.metadata() else { continue };
            let len = md.len();
            m.files += 1;
            if md.file_attributes() & CLOUD_ATTRS != 0 {
                m.cloud = true;
                m.bytes += len;
                continue;
            }
            if count_links
                && let Some((links, id)) = link_info(&e.path())
                && links > 1
            {
                m.hardlinked = true;
                if seen.insert(id) {
                    m.bytes += len;
                }
                continue;
            }
            m.bytes += len;
            m.freed += len;
        }
    }
    m
}

/// pnpm (`node_modules/.pnpm`) and bun install packages as hardlinks into a global store.
pub fn may_be_hardlinked(candidate: &Path) -> bool {
    let is_nm = candidate
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("node_modules"));
    is_nm
        && (candidate.join(".pnpm").is_dir()
            || candidate
                .parent()
                .is_some_and(|p| p.join("bun.lock").is_file() || p.join("bun.lockb").is_file()))
}
