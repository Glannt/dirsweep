//! Project manifests that vouch for a `Risky` directory name.

use crate::preset::{Manifest, Match};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// How far up from the candidate to look for a manifest.
const MAX_UP: usize = 8;

fn is_manifest(m: Manifest, lower: &str, is_dir: bool) -> bool {
    if is_dir {
        return m == Manifest::Unity && lower == "projectsettings";
    }
    match m {
        Manifest::Node => lower == "package.json",
        Manifest::Python => matches!(lower, "pyproject.toml" | "setup.py" | "setup.cfg"),
        Manifest::PyVenv => lower == "pyvenv.cfg",
        Manifest::Cargo => lower == "cargo.toml",
        Manifest::Dotnet => [".csproj", ".fsproj", ".vbproj", ".sln", ".slnx"]
            .iter()
            .any(|e| lower.ends_with(e)),
        Manifest::Jvm => {
            matches!(
                lower,
                "pom.xml"
                    | "build.gradle"
                    | "build.gradle.kts"
                    | "settings.gradle"
                    | "settings.gradle.kts"
            )
        }
        Manifest::Go => lower == "go.mod",
        Manifest::Pubspec => lower == "pubspec.yaml",
        Manifest::Podfile => lower == "podfile",
        Manifest::Zig => lower == "build.zig",
        Manifest::Mix => lower == "mix.exs",
        Manifest::Unity => false,
        Manifest::Unreal => lower.ends_with(".uproject"),
    }
}

/// (original name, lowercase name, is_dir) of every entry in a directory.
type Listing = Arc<Vec<(String, String, bool)>>;

/// Directory listings, cached because sibling candidates share ancestors.
#[derive(Default)]
pub struct ManifestCache {
    listings: Mutex<HashMap<PathBuf, Listing>>,
}

impl ManifestCache {
    /// (original name, lowercase name, is_dir) of every entry in `dir`.
    fn list(&self, dir: &Path) -> Listing {
        if let Some(l) = self.listings.lock().unwrap().get(dir) {
            return l.clone();
        }
        let entries: Vec<_> = std::fs::read_dir(dir)
            .map(|rd| {
                rd.flatten()
                    .map(|e| {
                        let name = e.file_name().to_string_lossy().into_owned();
                        let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                        (name.clone(), name.to_ascii_lowercase(), is_dir)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let entries = Arc::new(entries);
        self.listings
            .lock()
            .unwrap()
            .insert(dir.to_path_buf(), entries.clone());
        entries
    }

    fn find_in(&self, dir: &Path, manifests: &[Manifest]) -> Option<PathBuf> {
        self.list(dir)
            .iter()
            .find(|(_, lower, is_dir)| manifests.iter().any(|&m| is_manifest(m, lower, *is_dir)))
            .map(|(name, _, _)| dir.join(name))
    }

    /// The manifest file that vouches for candidate `dir`, if any.
    /// `PyVenv` looks inside `dir`; `Unity`/`Unreal` look next to it; the rest walk up at most
    /// 8 levels and never above `root`.
    pub fn justify(&self, m: &Match, dir: &Path, root: &Path) -> Option<PathBuf> {
        if m.manifests.contains(&Manifest::PyVenv) {
            let cfg = dir.join("pyvenv.cfg");
            if cfg.is_file() {
                return Some(cfg);
            }
        }
        let parent = dir.parent()?;
        let beside: Vec<_> = m
            .manifests
            .iter()
            .copied()
            .filter(|m| matches!(m, Manifest::Unity | Manifest::Unreal))
            .collect();
        if !beside.is_empty()
            && let Some(p) = self.find_in(parent, &beside)
        {
            return Some(p);
        }
        let upward: Vec<_> = m
            .manifests
            .iter()
            .copied()
            .filter(|m| !matches!(m, Manifest::PyVenv | Manifest::Unity | Manifest::Unreal))
            .collect();
        if upward.is_empty() {
            return None;
        }
        parent
            .ancestors()
            .take(MAX_UP)
            .take_while(|a| a.starts_with(root))
            .find_map(|a| self.find_in(a, &upward))
    }
}
