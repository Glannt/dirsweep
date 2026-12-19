//! dirsweep core: find build/dependency folders and global caches, measure them, delete safely.

pub mod delete;
pub mod gitinfo;
pub mod leftovers;
pub mod manifest;
pub mod preset;
pub mod report;
pub mod safety;
pub mod scan;
pub mod size;
pub mod system;
pub mod usage;
pub mod util;

use serde::Serialize;
use std::path::PathBuf;

pub use preset::{Preset, Tier};
pub use scan::{ScanOptions, ScanResult, scan};
pub use size::Measured;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Note {
    /// Files are hardlinks into a shared store: deleting frees little.
    Hardlink,
    /// Files are cloud placeholders (OneDrive): deleting frees little.
    Cloud,
}

#[derive(Clone, Debug, Serialize)]
pub struct Candidate {
    /// Canonical scan root this candidate was found under.
    pub root: PathBuf,
    pub path: PathBuf,
    /// Rule pattern that matched, e.g. `node_modules`, or `include`.
    pub kind: String,
    pub tier: Tier,
    /// Folder whose activity decides `idle`.
    pub project: PathBuf,
    /// `.gitignore` or the manifest path that vouched for a Risky match.
    pub why: Option<String>,
    /// Seconds since the project was last active, if known.
    pub idle_secs: Option<u64>,
    pub bytes: u64,
    pub freed: u64,
    pub files: u64,
    pub measured: bool,
    pub notes: Vec<Note>,
}

impl Default for Candidate {
    fn default() -> Self {
        Self {
            root: PathBuf::new(),
            path: PathBuf::new(),
            kind: String::new(),
            tier: Tier::Safe,
            project: PathBuf::new(),
            why: None,
            idle_secs: None,
            bytes: 0,
            freed: 0,
            files: 0,
            measured: false,
            notes: vec![],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SkipReason {
    Denied,
    Veto,
    NoManifest,
    Tracked,
    Symlink,
}

impl SkipReason {
    pub fn label(self) -> &'static str {
        match self {
            SkipReason::Denied => "deny",
            SkipReason::Veto => "veto",
            SkipReason::NoManifest => "no-manifest",
            SkipReason::Tracked => "git-tracked",
            SkipReason::Symlink => "symlink",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Skipped {
    pub path: PathBuf,
    pub reason: SkipReason,
}

/// Streamed while scanning, so a UI can show rows as they appear.
#[derive(Clone, Debug)]
pub enum Event {
    Found(Candidate),
    Measured { path: PathBuf, m: Measured },
    Progress { dirs: u64 },
}
