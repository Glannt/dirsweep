#![allow(dead_code)]

use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;

use dirsweep_core::{Event, Preset, ScanOptions, ScanResult, scan};
use tempfile::TempDir;

/// Under the target dir: `%TEMP%` lives in AppData, which the guard refuses.
/// Each one is its own empty git repo, so dirsweep's own `.gitignore` (`/target`) does not leak in.
pub fn tmp() -> TempDir {
    let d = tempfile::Builder::new()
        .prefix("ds")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap();
    git(d.path(), &["init", "-q"]);
    d
}

pub fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, content).unwrap();
}

pub fn opts() -> ScanOptions {
    ScanOptions {
        presets: Preset::ALL.to_vec(),
        measure: true,
        ..Default::default()
    }
}

pub fn run(root: &Path, o: &ScanOptions) -> ScanResult {
    scan(root, o, &AtomicBool::new(false), &|_: Event| {}).unwrap()
}

pub fn rels(r: &ScanResult) -> Vec<String> {
    let mut v: Vec<_> = r
        .candidates
        .iter()
        .map(|c| {
            c.path
                .strip_prefix(&r.root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    v.sort();
    v
}

pub fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "git {args:?} failed");
}

pub fn git_init(dir: &Path) {
    git(dir, &["init", "-q"]);
    git(dir, &["config", "user.email", "t@t"]);
    git(dir, &["config", "user.name", "t"]);
}

/// `mklink /J link target`
pub fn junction(link: &Path, target: &Path) {
    let ok = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .unwrap()
        .status
        .success();
    assert!(ok, "mklink /J failed");
}

pub fn set_mtime(p: &Path, ago: std::time::Duration) {
    let t = std::time::SystemTime::now() - ago;
    let f = std::fs::File::options()
        .write(true)
        .custom_flags_dir(p)
        .open(p)
        .unwrap();
    f.set_times(std::fs::FileTimes::new().set_modified(t))
        .unwrap();
}

trait DirFlag {
    fn custom_flags_dir(&mut self, p: &Path) -> &mut Self;
}

impl DirFlag for std::fs::OpenOptions {
    /// Directories need FILE_FLAG_BACKUP_SEMANTICS to be opened at all.
    fn custom_flags_dir(&mut self, p: &Path) -> &mut Self {
        use std::os::windows::fs::OpenOptionsExt;
        if p.is_dir() {
            self.custom_flags(0x0200_0000);
        }
        self
    }
}
