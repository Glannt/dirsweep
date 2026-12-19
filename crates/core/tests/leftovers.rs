use dirsweep_core::leftovers::{DirInfo, InstalledApp, LeftoverReason, find, normalize};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

const DAY: u64 = 86_400;

fn dir(name: &str, idle_days: u64) -> DirInfo {
    DirInfo {
        path: PathBuf::from(format!(r"C:\U\AppData\Local\Programs\{name}")),
        name: name.into(),
        last_active: Some(SystemTime::now() - Duration::from_secs(idle_days * DAY)),
    }
}

fn app(name: &str) -> InstalledApp {
    InstalledApp {
        name: name.into(),
        ..Default::default()
    }
}

fn go(dirs: &[DirInfo], apps: &[InstalledApp]) -> Vec<dirsweep_core::leftovers::Leftover> {
    find(dirs, apps, SystemTime::now(), Duration::from_secs(90 * DAY))
}

#[test]
fn matched_app_is_not_flagged() {
    assert!(go(&[dir("Bruno", 400)], &[app("Bruno 2.1.0")]).is_empty());
}

#[test]
fn recent_unmatched_dir_is_not_flagged() {
    assert!(go(&[dir("Mystery", 5)], &[]).is_empty());
}

#[test]
fn old_unmatched_dir_is_flagged() {
    let r = go(&[dir("OldTool", 200)], &[app("Bruno")]);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].reason, LeftoverReason::NoMatchingApp);
}

#[test]
fn install_location_counts_as_match() {
    let mut a = app("Something Else");
    a.location = Some(PathBuf::from(r"C:\U\AppData\Local\Programs\weird-dir\bin"));
    assert!(go(&[dir("weird-dir", 400)], &[a]).is_empty());
}

#[test]
fn stale_name_variants_are_duplicates() {
    let r = go(
        &[dir("Antigravity IDE", 1), dir("antigravity", 120)],
        &[app("Antigravity")],
    );
    assert_eq!(r.len(), 1);
    assert!(
        matches!(&r[0].reason, LeftoverReason::LikelyDuplicateOf(p) if p.ends_with("Antigravity IDE"))
    );
}

#[test]
fn recently_used_variant_is_not_a_duplicate() {
    assert!(go(&[dir("Claude", 0), dir("Claude-Data", 0)], &[app("Claude")]).is_empty());
}

#[test]
fn no_double_row_for_flagged_duplicate() {
    let r = go(
        &[dir("ms-playwright", 1), dir("ms-playwright-go", 200)],
        &[],
    );
    assert_eq!(r.len(), 1, "{r:?}");
}

#[test]
fn installer_cache_and_wsl_are_ignored() {
    assert!(go(&[dir("Package Cache", 400), dir("wsl", 400)], &[]).is_empty());
}

#[test]
fn microsoft_dirs_are_ignored() {
    assert!(
        go(
            &[
                dir("Microsoft", 400),
                dir("Packages", 400),
                dir("Temp", 400)
            ],
            &[]
        )
        .is_empty()
    );
}

#[test]
fn normalize_strips_case_and_spaces() {
    assert_eq!(normalize("Antigravity IDE"), "antigravityide");
    assert_eq!(normalize("ms-playwright"), "msplaywright");
}
