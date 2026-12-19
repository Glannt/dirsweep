//! Filtered, sorted report rendered as a text table or JSON.

use crate::util::{fmt_age, fmt_bytes};
use crate::{Candidate, ScanResult, Tier};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Serialize)]
pub struct Report {
    pub root: PathBuf,
    pub candidates: Vec<Candidate>,
    /// Skip reason label -> count.
    pub skipped: BTreeMap<&'static str, u64>,
    pub total_bytes: u64,
    pub total_freed: u64,
    pub total_files: u64,
    pub dirs_visited: u64,
}

/// `min_freed` filters only measured candidates. `older_than` drops candidates whose idle time
/// is shorter or unknown.
pub fn build(r: ScanResult, min_freed: u64, older_than: Option<Duration>) -> Report {
    let mut candidates: Vec<_> = r
        .candidates
        .into_iter()
        .filter(|c| !c.measured || c.freed >= min_freed)
        .filter(|c| older_than.is_none_or(|age| c.idle_secs.is_some_and(|s| s >= age.as_secs())))
        .collect();
    candidates.sort_by(|a, b| {
        b.freed
            .cmp(&a.freed)
            .then(b.bytes.cmp(&a.bytes))
            .then(a.path.cmp(&b.path))
    });
    let mut skipped = BTreeMap::new();
    for s in &r.skipped {
        *skipped.entry(s.reason.label()).or_insert(0) += 1;
    }
    if r.depth_pruned > 0 {
        skipped.insert("depth", r.depth_pruned);
    }
    Report {
        root: r.root,
        total_bytes: candidates.iter().map(|c| c.bytes).sum(),
        total_freed: candidates.iter().map(|c| c.freed).sum(),
        total_files: candidates.iter().map(|c| c.files).sum(),
        candidates,
        skipped,
        dirs_visited: r.dirs_visited,
    }
}

pub fn display_path(r: &Report, c: &Candidate) -> String {
    c.path
        .strip_prefix(&r.root)
        .unwrap_or(&c.path)
        .display()
        .to_string()
}

fn why_short(c: &Candidate) -> String {
    match &c.why {
        None => "-".into(),
        Some(w) => std::path::Path::new(w)
            .file_name()
            .map_or(w.clone(), |f| f.to_string_lossy().into_owned()),
    }
}

pub fn render_table(r: &Report) -> String {
    let header = [
        "PATH", "KIND", "SIZE", "FREED", "FILES", "IDLE", "WHY", "NOTE",
    ];
    let rows: Vec<[String; 8]> = r
        .candidates
        .iter()
        .map(|c| {
            let measured = |v: String| if c.measured { v } else { "-".into() };
            [
                display_path(r, c),
                if c.tier == Tier::Risky {
                    format!("{} (risky)", c.kind)
                } else {
                    c.kind.clone()
                },
                measured(fmt_bytes(c.bytes)),
                measured(fmt_bytes(c.freed)),
                measured(c.files.to_string()),
                c.idle_secs
                    .map_or("?".into(), |s| fmt_age(Duration::from_secs(s))),
                why_short(c),
                c.notes
                    .iter()
                    .map(|n| format!("{n:?}").to_lowercase())
                    .collect::<Vec<_>>()
                    .join(","),
            ]
        })
        .collect();
    let mut widths = header.map(str::len);
    for row in &rows {
        for (w, cell) in widths.iter_mut().zip(row) {
            *w = (*w).max(cell.chars().count());
        }
    }
    let line = |cells: &[String]| {
        let mut s = cells
            .iter()
            .zip(widths)
            .map(|(c, w)| format!("{c:<w$}"))
            .collect::<Vec<_>>()
            .join("  ");
        s.truncate(s.trim_end().len());
        s.push('\n');
        s
    };
    let mut out = format!("root: {}\n", crate::util::plain_path(&r.root).display());
    out += &line(&header.map(String::from));
    for row in &rows {
        out += &line(row);
    }
    out += &format!(
        "TOTAL  {} dirs  {} size  {} freed  {} files  ({} dirs scanned)\n",
        r.candidates.len(),
        fmt_bytes(r.total_bytes),
        fmt_bytes(r.total_freed),
        r.total_files,
        r.dirs_visited
    );
    if !r.skipped.is_empty() {
        let parts: Vec<_> = r.skipped.iter().map(|(k, v)| format!("{k}={v}")).collect();
        out += &format!("skipped: {}\n", parts.join(" "));
    }
    out
}

pub fn render_json(reports: &[Report]) -> String {
    serde_json::to_string_pretty(reports).expect("report serializes")
}
