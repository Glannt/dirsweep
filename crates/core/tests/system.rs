mod common;

use common::*;
use dirsweep_core::system::{
    Action, Env, clean_older_than, items, measure_items, run, rustup_suggestions, which,
};
use std::time::{Duration, SystemTime};

fn env(root: &std::path::Path) -> Env {
    Env {
        temp: Some(root.join("temp")),
        local: Some(root.join("local")),
        home: Some(root.join("home")),
        path: Some(root.join("bin").into_os_string()),
        pathext: Some(".EXE;.CMD".into()),
        wsl_bases: vec![],
    }
}

#[test]
fn items_only_use_allowlisted_roots() {
    let d = tmp();
    let e = env(d.path());
    for it in items(&e) {
        for p in &it.paths {
            assert!(
                p.starts_with(d.path()),
                "{} escapes the env roots",
                p.display()
            );
        }
    }
}

#[test]
fn temp_cleanup_keeps_recent_files() {
    let d = tmp();
    write(d.path(), "t/new.txt", "x");
    write(d.path(), "t/old.txt", "x");
    write(d.path(), "t/olddir/inner.txt", "x");
    write(d.path(), "t/mixed/old.txt", "x");
    write(d.path(), "t/mixed/new.txt", "x");
    let ten = Duration::from_secs(10 * 86_400);
    for p in [
        "t/old.txt",
        "t/olddir/inner.txt",
        "t/olddir",
        "t/mixed/old.txt",
        "t/mixed",
    ] {
        set_mtime(&d.path().join(p), ten);
    }
    let (ok, failed) = clean_older_than(
        &d.path().join("t"),
        Duration::from_secs(7 * 86_400),
        SystemTime::now(),
    );
    assert_eq!((ok, failed), (2, 0));
    assert!(d.path().join("t/new.txt").exists());
    assert!(
        d.path().join("t/mixed/new.txt").exists(),
        "folder with a recent file is kept"
    );
    assert!(!d.path().join("t/old.txt").exists());
    assert!(!d.path().join("t/olddir").exists());
}

#[test]
fn locked_temp_file_is_skipped() {
    use std::os::windows::fs::OpenOptionsExt;
    let d = tmp();
    write(d.path(), "t/locked.txt", "x");
    set_mtime(
        &d.path().join("t/locked.txt"),
        Duration::from_secs(10 * 86_400),
    );
    let _l = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(d.path().join("t/locked.txt"))
        .unwrap();
    let (ok, failed) = clean_older_than(
        &d.path().join("t"),
        Duration::from_secs(86_400),
        SystemTime::now(),
    );
    assert_eq!((ok, failed), (0, 1));
}

#[test]
fn missing_tool_is_not_runnable() {
    let d = tmp();
    write(d.path(), "local/npm-cache/x", "x");
    let e = env(d.path());
    let npm = items(&e).into_iter().find(|i| i.id == "npm").unwrap();
    assert!(npm.exists && npm.tool.is_none() && !npm.runnable());
    assert!(run(&npm).is_err());
}

#[test]
fn which_uses_pathext() {
    let d = tmp();
    write(d.path(), "bin/npm.cmd", "@echo off");
    let found = which("npm", &env(d.path())).unwrap();
    assert!(found.is_file() && found.to_string_lossy().to_lowercase().ends_with("npm.cmd"));
    assert!(which("pnpm", &env(d.path())).is_none());
}

#[test]
fn rustup_keeps_default_and_pinned() {
    let d = tmp();
    for t in [
        "stable-x86_64-pc-windows-msvc",
        "1.100.0-x86_64-pc-windows-msvc",
        "nightly-x86_64-pc-windows-msvc",
    ] {
        std::fs::create_dir_all(d.path().join("toolchains").join(t)).unwrap();
    }
    let s = rustup_suggestions(
        &d.path().join("toolchains"),
        Some("stable"),
        &["1.100.0".into()],
    );
    assert_eq!(s, vec!["nightly-x86_64-pc-windows-msvc"]);
}

#[test]
fn junction_in_allowlist_is_not_followed() {
    let outside = tmp();
    write(outside.path(), "precious.txt", "x");
    let d = tmp();
    std::fs::create_dir_all(d.path().join("local")).unwrap();
    junction(&d.path().join("local").join("CrashDumps"), outside.path());
    let e = env(d.path());
    let mut its = items(&e);
    measure_items(&mut its);
    let crash = its.iter().find(|i| i.id == "crashdumps").unwrap();
    assert_eq!(crash.bytes, Some(0));
    run(crash).unwrap();
    assert!(outside.path().join("precious.txt").exists());
}

#[test]
fn clear_contents_keeps_folder() {
    let d = tmp();
    write(d.path(), "local/CrashDumps/a.dmp", "x");
    let e = env(d.path());
    let crash = items(&e)
        .into_iter()
        .find(|i| i.id == "crashdumps")
        .unwrap();
    assert!(matches!(crash.action, Action::ClearContents(_)));
    run(&crash).unwrap();
    assert!(d.path().join("local/CrashDumps").is_dir());
    assert!(!d.path().join("local/CrashDumps/a.dmp").exists());
}

#[test]
fn playwright_keeps_newest_build() {
    let d = tmp();
    for b in [
        "chromium-1140",
        "chromium-1150",
        "firefox-1460",
        "ffmpeg-1010",
    ] {
        std::fs::create_dir_all(d.path().join("local/ms-playwright").join(b)).unwrap();
    }
    let e = env(d.path());
    let pw = items(&e)
        .into_iter()
        .find(|i| i.id == "playwright")
        .unwrap();
    assert_eq!(
        pw.paths,
        vec![d.path().join("local/ms-playwright/chromium-1140")]
    );
}

#[test]
fn wsl_disks_finds_distro_and_docker_disk_vhdx() {
    use dirsweep_core::system::wsl_disks;
    let d = tmp();
    write(d.path(), "Ubuntu/ext4.vhdx", "x");
    write(d.path(), "Ubuntu/notes.txt", "x");
    write(d.path(), "DockerDesktopWSL/main/ext4.vhdx", "x");
    write(d.path(), "DockerDesktopWSL/disk/docker_data.vhdx", "x");
    let bases = [
        d.path().join("Ubuntu"),
        d.path().join("DockerDesktopWSL/main"),
    ];
    let names: Vec<_> = wsl_disks(&bases)
        .iter()
        .map(|p| {
            p.strip_prefix(d.path())
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    assert_eq!(
        names,
        [
            "DockerDesktopWSL/disk/docker_data.vhdx",
            "DockerDesktopWSL/main/ext4.vhdx",
            "Ubuntu/ext4.vhdx"
        ]
    );
}

#[test]
fn vhdx_item_is_suggest_only_and_measured_by_file_size() {
    use dirsweep_core::system::{Action, items, measure_items};
    let d = tmp();
    write(d.path(), "Ubuntu/ext4.vhdx", "12345");
    let mut e = env(d.path());
    e.wsl_bases = vec![d.path().join("Ubuntu")];
    let mut its: Vec<_> = items(&e)
        .into_iter()
        .filter(|i| i.id == "wsl-vhdx")
        .collect();
    assert_eq!(its.len(), 1);
    assert!(matches!(its[0].action, Action::SuggestOnly(_)));
    assert!(!its[0].runnable());
    measure_items(&mut its);
    assert_eq!(its[0].bytes, Some(5));
}
