mod common;

use common::*;
use dirsweep_core::{Note, ScanOptions, SkipReason, Tier};

use std::time::Duration;

#[test]
fn finds_and_prunes_nested() {
    let d = tmp();
    write(d.path(), "a/package.json", "{}");
    write(d.path(), "a/node_modules/x/x.js", "0123456789");
    write(d.path(), "a/node_modules/x/node_modules/y/y.js", "1");
    write(d.path(), "src/main.rs", "fn main(){}");
    let r = run(d.path(), &opts());
    assert_eq!(rels(&r), vec!["a/node_modules"]);
    let c = &r.candidates[0];
    assert_eq!((c.bytes, c.files, c.freed), (11, 2, 11));
    assert_eq!(c.tier, Tier::Safe);
}

#[test]
fn never_enters_dot_git() {
    let d = tmp();
    write(d.path(), ".git/node_modules/evil.js", "x");
    let r = run(d.path(), &opts());
    assert!(r.candidates.is_empty());
}

#[test]
fn max_depth_limits_search() {
    let d = tmp();
    write(d.path(), "node_modules/a.js", "x");
    write(d.path(), "p/node_modules/a.js", "x");
    let o = ScanOptions {
        max_depth: Some(0),
        ..opts()
    };
    assert!(run(d.path(), &o).candidates.is_empty());
    let o = ScanOptions {
        max_depth: Some(1),
        ..opts()
    };
    assert_eq!(rels(&run(d.path(), &o)), vec!["node_modules"]);
}

#[test]
fn skips_junction_pointing_outside_root() {
    let outside = tmp();
    write(outside.path(), "node_modules/keep.js", "x");
    let d = tmp();
    std::fs::create_dir_all(d.path().join("inside")).unwrap();
    junction(&d.path().join("inside").join("link"), outside.path());
    let r = run(d.path(), &opts());
    assert!(r.candidates.is_empty());
    assert!(r.skipped.iter().any(|s| s.reason == SkipReason::Symlink));
}

#[test]
fn refuses_root_on_denied_path() {
    let d = tmp();
    let bad = d.path().join("AppData").join("x");
    std::fs::create_dir_all(&bad).unwrap();
    let err = dirsweep_core::scan(&bad, &opts(), &Default::default(), &|_| {}).unwrap_err();
    assert!(err.to_string().contains("refusing"));
}

#[test]
fn veto_and_denied_dirs_are_pruned() {
    let d = tmp();
    write(d.path(), ".vscode/node_modules/a.js", "x");
    write(d.path(), ".pnpm-store/node_modules/a.js", "x");
    let r = run(d.path(), &opts());
    assert!(r.candidates.is_empty());
    assert!(r.skipped.iter().any(|s| s.reason == SkipReason::Veto));
    assert!(r.skipped.iter().any(|s| s.reason == SkipReason::Denied));
}

#[test]
fn include_and_exclude() {
    let d = tmp();
    write(d.path(), "p/DerivedStuff/a.bin", "x");
    write(d.path(), "q/node_modules/a.js", "x");
    let o = ScanOptions {
        include: vec!["DerivedStuff".into()],
        exclude: vec!["q".into()],
        ..opts()
    };
    assert_eq!(rels(&run(d.path(), &o)), vec!["p/DerivedStuff"]);
    let o = ScanOptions {
        include: vec!["DerivedStuff".into()],
        exclude: vec!["DerivedStuff".into()],
        ..opts()
    };
    assert_eq!(rels(&run(d.path(), &o)), vec!["q/node_modules"]);
}

#[test]
fn risky_dist_needs_package_json() {
    let d = tmp();
    write(d.path(), "a/package.json", "{}");
    write(d.path(), "a/dist/out.js", "x");
    write(d.path(), "b/dist/out.js", "x");
    let r = run(d.path(), &opts());
    assert_eq!(rels(&r), vec!["a/dist"]);
    assert!(
        r.candidates[0]
            .why
            .as_deref()
            .unwrap()
            .ends_with("package.json")
    );
    assert!(
        r.skipped
            .iter()
            .any(|s| s.reason == SkipReason::NoManifest && s.path.ends_with("b\\dist"))
    );
}

#[test]
fn dotnet_bin_needs_dotnet_manifest() {
    let d = tmp();
    write(d.path(), "c/App.csproj", "<Project/>");
    write(d.path(), "c/bin/Debug/a.dll", "x");
    write(d.path(), "e/package.json", "{}");
    write(d.path(), "e/bin/a.sh", "x");
    assert_eq!(rels(&run(d.path(), &opts())), vec!["c/bin"]);
}

#[test]
fn rust_target_needs_cargo_toml() {
    let d = tmp();
    write(d.path(), "r/target/debug/x", "x");
    assert!(run(d.path(), &opts()).candidates.is_empty());
    write(d.path(), "r/Cargo.toml", "[package]");
    assert_eq!(rels(&run(d.path(), &opts())), vec!["r/target"]);
}

#[test]
fn env_dir_needs_pyvenv_cfg_inside() {
    let d = tmp();
    write(d.path(), "p/pyproject.toml", "");
    write(d.path(), "p/env/settings.py", "x = 1");
    write(d.path(), "p/.venv/pyvenv.cfg", "home = x");
    assert_eq!(rels(&run(d.path(), &opts())), vec!["p/.venv"]);
}

#[test]
fn manifest_lookup_stops_at_root() {
    let d = tmp();
    write(d.path(), "package.json", "{}");
    write(d.path(), "inner/dist/a.js", "x");
    let r = run(&d.path().join("inner"), &opts());
    assert!(r.candidates.is_empty());
}

#[test]
fn tracked_build_dir_is_skipped() {
    let d = tmp();
    write(d.path(), "package.json", "{}");
    write(d.path(), "build/handwritten.js", "x");
    git_init(d.path());
    git(d.path(), &["add", "."]);
    git(d.path(), &["commit", "-qm", "init"]);
    let r = run(d.path(), &opts());
    assert!(r.candidates.is_empty());
    assert!(r.skipped.iter().any(|s| s.reason == SkipReason::Tracked));
}

#[test]
fn ignored_build_dir_is_candidate_even_without_manifest() {
    let d = tmp();
    write(d.path(), ".gitignore", "build/\n");
    write(d.path(), "build/out.js", "x");
    git_init(d.path());
    let r = run(d.path(), &opts());
    assert_eq!(rels(&r), vec!["build"]);
    assert_eq!(r.candidates[0].why.as_deref(), Some(".gitignore"));
}

#[test]
fn ignored_parent_does_not_vouch_for_build_inside() {
    let d = tmp();
    write(d.path(), ".gitignore", "/vendor-copy\n");
    write(d.path(), "vendor-copy/lib/build/handwritten.js", "x");
    let r = run(d.path(), &opts());
    assert!(r.candidates.is_empty(), "{:?}", rels(&r));
}

#[test]
fn nested_gitignore_pattern_vouches() {
    let d = tmp();
    write(d.path(), "pkg/.gitignore", "dist\n");
    write(d.path(), "pkg/dist/out.js", "x");
    let r = run(d.path(), &opts());
    assert_eq!(r.candidates[0].why.as_deref(), Some(".gitignore"));
}

#[test]
fn idle_uses_last_commit_not_node_modules_mtime() {
    let d = tmp();
    write(d.path(), "package.json", "{}");
    write(d.path(), ".gitignore", "node_modules/\n");
    write(d.path(), "node_modules/a.js", "x");
    set_mtime(
        &d.path().join("node_modules"),
        Duration::from_secs(400 * 86_400),
    );
    git_init(d.path());
    git(d.path(), &["add", "."]);
    git(d.path(), &["commit", "-qm", "init"]);
    let r = run(d.path(), &opts());
    assert!(r.candidates[0].idle_secs.unwrap() < 86_400);
}

#[test]
fn idle_without_git_uses_newest_source_file() {
    let d = tmp();
    write(d.path(), "p/package.json", "{}");
    write(d.path(), "p/src/a.js", "x");
    write(d.path(), "p/node_modules/a.js", "x");
    set_mtime(
        &d.path().join("p/package.json"),
        Duration::from_secs(10 * 86_400),
    );
    set_mtime(
        &d.path().join("p/src/a.js"),
        Duration::from_secs(10 * 86_400),
    );
    let r = run(d.path(), &opts());
    let idle = r.candidates[0].idle_secs.unwrap();
    assert!((9 * 86_400..11 * 86_400).contains(&idle), "idle = {idle}");
}

#[test]
fn hardlinked_files_do_not_count_as_freed() {
    let d = tmp();
    write(d.path(), "store/pkg.js", "0123456789");
    write(d.path(), "p/package.json", "{}");
    std::fs::create_dir_all(d.path().join("p/node_modules/.pnpm")).unwrap();
    std::fs::hard_link(
        d.path().join("store/pkg.js"),
        d.path().join("p/node_modules/.pnpm/pkg.js"),
    )
    .unwrap();
    std::fs::hard_link(
        d.path().join("store/pkg.js"),
        d.path().join("p/node_modules/.pnpm/pkg2.js"),
    )
    .unwrap();
    write(d.path(), "p/node_modules/own.js", "12345");
    let r = run(d.path(), &opts());
    let c = &r.candidates[0];
    assert_eq!(c.bytes, 15, "same file counted once");
    assert_eq!(c.freed, 5);
    assert!(c.notes.contains(&Note::Hardlink));
}

#[test]
fn size_ignores_links_inside() {
    let outside = tmp();
    write(outside.path(), "big.bin", &"x".repeat(1000));
    let d = tmp();
    write(d.path(), "node_modules/a.js", "x");
    junction(&d.path().join("node_modules").join("link"), outside.path());
    let r = run(d.path(), &opts());
    assert_eq!(r.candidates[0].bytes, 1);
}

#[test]
fn no_size_leaves_zero() {
    let d = tmp();
    write(d.path(), "node_modules/a.js", "abc");
    let o = ScanOptions {
        measure: false,
        ..opts()
    };
    let r = run(d.path(), &o);
    assert_eq!(r.candidates[0].bytes, 0);
    assert!(!r.candidates[0].measured);
}

#[test]
fn cancel_stops_early() {
    let d = tmp();
    for i in 0..50 {
        write(d.path(), &format!("p{i}/node_modules/a.js"), "x");
    }
    let cancel = std::sync::atomic::AtomicBool::new(true);
    let r = dirsweep_core::scan(d.path(), &opts(), &cancel, &|_| {}).unwrap();
    assert!(r.candidates.is_empty());
}
