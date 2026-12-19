mod common;

use common::*;
use dirsweep_core::usage::{Entry, children};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

fn collect(dir: &std::path::Path, cancel: &AtomicBool) -> (bool, Vec<Entry>) {
    let got = Mutex::new(vec![]);
    let done = children(dir, cancel, &|e| got.lock().unwrap().push(e)).unwrap();
    let mut v = got.into_inner().unwrap();
    v.sort_by(|a, b| a.path.cmp(&b.path));
    (done, v)
}

#[test]
fn sizes_each_direct_child() {
    let d = tmp();
    write(d.path(), "a/x.bin", "12345");
    write(d.path(), "a/deep/y.bin", "123");
    write(d.path(), "top.txt", "1234567");
    let (done, v) = collect(d.path(), &AtomicBool::new(false));
    assert!(done);
    let get = |name: &str| {
        v.iter()
            .find(|e| e.path.file_name().unwrap() == name)
            .unwrap()
    };
    assert_eq!(
        (get("a").bytes, get("a").files, get("a").is_dir),
        (8, 2, true)
    );
    assert_eq!((get("top.txt").bytes, get("top.txt").is_dir), (7, false));
}

#[test]
fn junction_is_not_followed_or_counted() {
    let target = tmp();
    write(target.path(), "big.bin", "0123456789");
    let d = tmp();
    write(d.path(), "real/f.bin", "1");
    junction(&d.path().join("link"), target.path());
    let (_, v) = collect(d.path(), &AtomicBool::new(false));
    assert!(
        v.iter().all(|e| e.path.file_name().unwrap() != "link"),
        "{v:?}"
    );
}

#[test]
fn cancelled_run_reports_incomplete_and_no_folders() {
    let d = tmp();
    write(d.path(), "a/x.bin", "12345");
    let (done, v) = collect(d.path(), &AtomicBool::new(true));
    assert!(!done);
    assert!(v.iter().all(|e| !e.is_dir), "{v:?}");
}
