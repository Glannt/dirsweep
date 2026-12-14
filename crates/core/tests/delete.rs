mod common;

use common::*;
use dirsweep_core::delete::{DeleteMode, DeleteOptions, delete_all};
use dirsweep_core::{Candidate, ScanResult};
use std::path::Path;
use std::sync::atomic::AtomicBool;

fn permanent(log: Option<&Path>) -> DeleteOptions {
    DeleteOptions { jobs: 2, mode: DeleteMode::Permanent, log_path: log.map(Path::to_path_buf) }
}

fn del(r: &ScanResult, o: &DeleteOptions) -> dirsweep_core::delete::DeleteSummary {
    delete_all(&r.candidates, o, &AtomicBool::new(false), &|_| {})
}

#[test]
fn deletes_only_candidates() {
    let d = tmp();
    write(d.path(), "kept/a.txt", "keep");
    write(d.path(), "a/node_modules/x.js", "x");
    let r = run(d.path(), &opts());
    let s = del(&r, &permanent(None));
    assert!(s.failures.is_empty(), "{:?}", s.failures);
    assert!(!d.path().join("a/node_modules").exists());
    assert!(d.path().join("kept/a.txt").exists());
    assert!(d.path().join("a").exists());
}

#[test]
fn nested_candidates_deleted_once() {
    let d = tmp();
    write(d.path(), "a/node_modules/x/node_modules/y.js", "1");
    let mut r = run(d.path(), &opts());
    let mut inner = r.candidates[0].clone();
    inner.path = inner.path.join("x").join("node_modules");
    inner.freed = 1;
    r.candidates.push(inner);
    let s = del(&r, &permanent(None));
    assert!(s.failures.is_empty());
    assert_eq!(s.deleted.len(), 1);
    assert_eq!(s.bytes_freed, 1);
}

#[test]
fn readonly_file_inside_is_removed() {
    let d = tmp();
    write(d.path(), "node_modules/x.js", "x");
    let f = d.path().join("node_modules/x.js");
    let mut p = std::fs::metadata(&f).unwrap().permissions();
    p.set_readonly(true);
    std::fs::set_permissions(&f, p).unwrap();
    let r = run(d.path(), &opts());
    let s = del(&r, &permanent(None));
    assert!(s.failures.is_empty(), "{:?}", s.failures);
    assert!(!d.path().join("node_modules").exists());
}

#[test]
fn locked_file_is_reported_not_panicked() {
    use std::os::windows::fs::OpenOptionsExt;
    let d = tmp();
    write(d.path(), "node_modules/locked.js", "x");
    let _lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(d.path().join("node_modules/locked.js")).unwrap();
    let r = run(d.path(), &opts());
    let s = del(&r, &permanent(None));
    assert_eq!(s.failures.len(), 1);
    assert!(s.deleted.is_empty());
}

#[test]
fn writes_one_log_line_per_deleted_dir() {
    let d = tmp();
    write(d.path(), "a/node_modules/x.js", "x");
    write(d.path(), "b/node_modules/x.js", "x");
    let log = d.path().join("logs/deleted.log");
    let r = run(d.path(), &opts());
    let s = del(&r, &permanent(Some(&log)));
    let text = std::fs::read_to_string(&log).unwrap();
    assert_eq!(text.lines().count(), s.deleted.len());
    assert_eq!(s.deleted.len(), 2);
    assert!(text.contains("permanent"));
}

#[test]
fn refuses_candidate_outside_root() {
    let outside = tmp();
    write(outside.path(), "node_modules/keep.js", "x");
    let d = tmp();
    let fake = Candidate {
        root: std::fs::canonicalize(d.path()).unwrap(),
        path: std::fs::canonicalize(outside.path().join("node_modules")).unwrap(),
        ..Default::default()
    };
    let s = delete_all(&[fake], &permanent(None), &AtomicBool::new(false), &|_| {});
    assert_eq!(s.failures.len(), 1);
    assert!(outside.path().join("node_modules/keep.js").exists());
}

#[test]
fn refuses_junction_candidate() {
    let outside = tmp();
    write(outside.path(), "keep.js", "x");
    let d = tmp();
    junction(&d.path().join("node_modules"), outside.path());
    let fake = Candidate {
        root: std::fs::canonicalize(d.path()).unwrap(),
        path: d.path().join("node_modules"),
        ..Default::default()
    };
    let s = delete_all(&[fake], &permanent(None), &AtomicBool::new(false), &|_| {});
    assert_eq!(s.failures.len(), 1);
    assert!(outside.path().join("keep.js").exists());
}

#[test]
fn handles_path_longer_than_260_chars() {
    let d = tmp();
    let seg = "a".repeat(40);
    let deep = (0..8).map(|_| seg.as_str()).collect::<Vec<_>>().join("/");
    write(d.path(), &format!("node_modules/{deep}/x.js"), "x");
    let r = run(d.path(), &opts());
    assert!(r.candidates[0].path.join(&deep).as_os_str().len() > 260);
    let s = del(&r, &permanent(None));
    assert!(s.failures.is_empty(), "{:?}", s.failures);
    assert!(!d.path().join("node_modules").exists());
}

#[test]
fn default_mode_moves_to_recycle_bin() {
    let d = tmp();
    write(d.path(), "node_modules/dirsweep-trash-test.js", "x");
    let r = run(d.path(), &opts());
    let s = del(&r, &DeleteOptions::default());
    assert!(s.failures.is_empty(), "{:?}", s.failures);
    assert!(!d.path().join("node_modules").exists());
    let ours: Vec<_> = trash::os_limited::list()
        .unwrap()
        .into_iter()
        .filter(|i| i.original_parent.starts_with(dirsweep_core::util::plain_path(&r.root)))
        .collect();
    assert_eq!(ours.len(), 1);
    trash::os_limited::purge_all(ours).unwrap(); // leave the user's Recycle Bin as it was
}

#[test]
fn cancel_deletes_nothing() {
    let d = tmp();
    write(d.path(), "node_modules/x.js", "x");
    let r = run(d.path(), &opts());
    let s = delete_all(&r.candidates, &permanent(None), &AtomicBool::new(true), &|_| {});
    assert!(s.deleted.is_empty());
    assert!(d.path().join("node_modules").exists());
}
