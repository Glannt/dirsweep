//! PathGuard: everything scanned or deleted stays inside a canonical root and off denied paths.

use crate::preset::is_denied_component;
use anyhow::{Context, bail};
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug)]
pub struct PathGuard {
    pub root: PathBuf,
}

fn denied_in(p: &Path) -> Option<String> {
    p.components().find_map(|c| match c {
        Component::Normal(n) if is_denied_component(&n.to_string_lossy()) => {
            Some(n.to_string_lossy().into_owned())
        }
        _ => None,
    })
}

impl PathGuard {
    /// Canonicalizes `root`. Fails when it is missing, not a directory, or on a denied path.
    pub fn new(root: &Path) -> anyhow::Result<Self> {
        let canon = std::fs::canonicalize(root)
            .with_context(|| format!("path not found: {}", root.display()))?;
        if !canon.is_dir() {
            bail!("not a directory: {}", root.display());
        }
        if let Some(bad) = denied_in(&canon) {
            bail!("refusing protected path ({bad}): {}", root.display());
        }
        Ok(Self { root: canon })
    }

    pub fn is_within(&self, p: &Path) -> bool {
        p != self.root && p.starts_with(&self.root)
    }

    /// Final check right before deleting: not a link, canonical, inside root, not denied.
    pub fn check_for_delete(&self, p: &Path) -> Result<PathBuf, String> {
        let meta = std::fs::symlink_metadata(p).map_err(|e| format!("cannot stat: {e}"))?;
        if meta.file_type().is_symlink() {
            return Err("is a symlink/junction".into());
        }
        let canon = std::fs::canonicalize(p).map_err(|e| format!("cannot canonicalize: {e}"))?;
        if !self.is_within(&canon) {
            return Err(format!("outside root {}", self.root.display()));
        }
        if let Some(bad) = denied_in(canon.strip_prefix(&self.root).unwrap_or(&canon)) {
            return Err(format!("protected path component {bad}"));
        }
        Ok(canon)
    }
}
