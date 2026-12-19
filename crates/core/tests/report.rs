use dirsweep_core::report::{build, render_json, render_table};
use dirsweep_core::{Candidate, ScanResult, SkipReason, Skipped};
use std::path::PathBuf;
use std::time::Duration;

const MIB: u64 = 1024 * 1024;

fn cand(name: &str, freed: u64, idle_days: Option<u64>) -> Candidate {
    Candidate {
        root: PathBuf::from(r"D:\w"),
        path: PathBuf::from(format!(r"D:\w\{name}\node_modules")),
        kind: "node_modules".into(),
        bytes: freed,
        freed,
        files: 3,
        measured: true,
        idle_secs: idle_days.map(|d| d * 86_400),
        ..Default::default()
    }
}

fn result(c: Vec<Candidate>) -> ScanResult {
    ScanResult {
        root: PathBuf::from(r"D:\w"),
        candidates: c,
        skipped: vec![Skipped {
            path: PathBuf::from(r"D:\w\b\dist"),
            reason: SkipReason::NoManifest,
        }],
        dirs_visited: 10,
        depth_pruned: 0,
    }
}

#[test]
fn table_sorted_by_freed_with_totals() {
    let r = build(
        result(vec![
            cand("small", MIB, Some(1)),
            cand("big", 5 * MIB, Some(40)),
        ]),
        0,
        None,
    );
    let t = render_table(&r);
    assert!(t.find("big").unwrap() < t.find("small").unwrap());
    assert!(t.contains("TOTAL") && t.contains("6.0 MiB"));
    assert!(t.contains("no-manifest=1"));
}

#[test]
fn table_shows_why() {
    let mut c = cand("a", MIB, None);
    c.why = Some(r"D:\w\a\package.json".into());
    let t = render_table(&build(result(vec![c]), 0, None));
    assert!(t.contains("package.json"));
}

#[test]
fn json_roundtrips() {
    let r = build(result(vec![cand("a", MIB, Some(2))]), 0, None);
    let v: serde_json::Value = serde_json::from_str(&render_json(&[r])).unwrap();
    assert_eq!(v[0]["candidates"][0]["freed"], MIB);
    assert!(v[0]["root"].is_string());
}

#[test]
fn min_size_filters() {
    let r = build(
        result(vec![cand("a", MIB, None), cand("b", 3 * MIB, None)]),
        2 * MIB,
        None,
    );
    assert_eq!(r.candidates.len(), 1);
    assert_eq!(r.total_freed, 3 * MIB);
}

#[test]
fn older_than_filters_recent_and_unknown() {
    let cs = vec![
        cand("new", MIB, Some(1)),
        cand("old", MIB, Some(60)),
        cand("unknown", MIB, None),
    ];
    let r = build(result(cs), 0, Some(Duration::from_secs(30 * 86_400)));
    assert_eq!(r.candidates.len(), 1);
    assert!(r.candidates[0].path.to_string_lossy().contains("old"));
}
