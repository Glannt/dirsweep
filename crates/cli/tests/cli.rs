use assert_cmd::Command;
use std::path::Path;
use tempfile::TempDir;

fn tmp() -> TempDir {
    tempfile::Builder::new()
        .prefix("cli")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap()
}

fn fixture() -> TempDir {
    let d = tmp();
    let p = d.path().join("app/node_modules/x");
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(p.join("x.js"), "x").unwrap();
    std::fs::write(d.path().join("app/package.json"), "{}").unwrap();
    d
}

fn bin() -> Command {
    Command::cargo_bin("dirsweep").unwrap()
}

fn nm(d: &Path) -> std::path::PathBuf {
    d.join("app/node_modules")
}

#[test]
fn help_lists_both_subcommands() {
    let out = bin().arg("--help").output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && text.contains("scan") && text.contains("clean"));
}

#[test]
fn missing_path_exits_2() {
    bin()
        .args(["scan", r"C:\__no_such_dir__\nope"])
        .assert()
        .code(2);
}

#[test]
fn protected_path_exits_2() {
    bin().args(["scan", r"C:\Windows"]).assert().code(2);
}

#[test]
fn scan_never_deletes() {
    let d = fixture();
    bin().arg("scan").arg(d.path()).assert().code(0);
    assert!(nm(d.path()).exists());
}

#[test]
fn clean_without_yes_deletes_nothing() {
    let d = fixture();
    let out = bin().arg("clean").arg(d.path()).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).contains("--yes"));
    assert!(nm(d.path()).exists());
}

#[test]
fn clean_with_yes_permanent_deletes() {
    let d = fixture();
    bin()
        .arg("clean")
        .arg(d.path())
        .args(["--yes", "--permanent"])
        .assert()
        .code(0);
    assert!(!nm(d.path()).exists());
    assert!(d.path().join("app/package.json").exists());
}

#[test]
fn exit_3_when_nothing_matches() {
    let d = tmp();
    bin().arg("scan").arg(d.path()).assert().code(3);
}

#[test]
fn json_output_parses_and_stderr_is_empty() {
    let d = fixture();
    let out = bin()
        .arg("scan")
        .arg(d.path())
        .arg("--json")
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v[0]["candidates"][0]["kind"], "node_modules");
    assert!(out.stderr.is_empty());
}

#[test]
fn older_than_hides_fresh_projects() {
    let d = fixture();
    bin()
        .arg("scan")
        .arg(d.path())
        .args(["--older-than", "30d"])
        .assert()
        .code(3);
}
