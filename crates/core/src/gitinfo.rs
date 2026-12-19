//! Git signals: is a directory ignored or tracked, and when was the repo last active.

use crate::util::{command, plain_path};
use ignore::Match as IgnoreMatch;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

#[derive(Default)]
pub struct GitCtx {
    repos: Mutex<HashMap<PathBuf, Option<PathBuf>>>,
    ignores: Mutex<HashMap<PathBuf, Arc<Gitignore>>>,
    git_ok: OnceLock<bool>,
}

impl GitCtx {
    /// The repo work tree that contains `dir` (the folder holding `.git`), cached per folder.
    pub fn repo_for(&self, dir: &Path) -> Option<PathBuf> {
        let mut walked = vec![];
        let mut found = None;
        for a in dir.ancestors() {
            if let Some(hit) = self.repos.lock().unwrap().get(a) {
                found = hit.clone();
                break;
            }
            walked.push(a.to_path_buf());
            if a.join(".git").exists() {
                found = Some(a.to_path_buf());
                break;
            }
        }
        let mut cache = self.repos.lock().unwrap();
        for w in walked {
            cache.insert(w, found.clone());
        }
        found
    }

    fn gitignore_at(&self, dir: &Path, repo: &Path) -> Arc<Gitignore> {
        if let Some(g) = self.ignores.lock().unwrap().get(dir) {
            return g.clone();
        }
        let mut b = GitignoreBuilder::new(dir);
        let file = dir.join(".gitignore");
        if file.is_file() {
            b.add(file);
        }
        if dir == repo {
            let exclude = repo.join(".git").join("info").join("exclude");
            if exclude.is_file() {
                b.add(exclude);
            }
        }
        let g = Arc::new(b.build().unwrap_or_else(|_| Gitignore::empty()));
        self.ignores
            .lock()
            .unwrap()
            .insert(dir.to_path_buf(), g.clone());
        g
    }

    /// True when a `.gitignore` between `path` and `repo` has a pattern for `path` itself.
    /// Deeper files win, as in git. A pattern that only ignores a parent does not count: it
    /// would vouch for every hand-written `build/` inside an ignored folder.
    pub fn is_ignored(&self, repo: &Path, path: &Path) -> bool {
        let Some(parent) = path.parent() else {
            return false;
        };
        for d in parent.ancestors().take_while(|d| d.starts_with(repo)) {
            let Ok(rel) = path.strip_prefix(d) else {
                continue;
            };
            match self.gitignore_at(d, repo).matched(rel, true) {
                IgnoreMatch::Ignore(_) => return true,
                IgnoreMatch::Whitelist(_) => return false,
                IgnoreMatch::None => {}
            }
        }
        false
    }

    /// True when git tracks any file under `path`. False when git is not installed.
    pub fn is_tracked(&self, repo: &Path, path: &Path) -> bool {
        if !*self.git_ok.get_or_init(|| {
            command("git")
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
        }) {
            return false;
        }
        let Ok(rel) = path.strip_prefix(repo) else {
            return false;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        command("git")
            .arg("-C")
            .arg(plain_path(repo))
            .args(["ls-files", "-z", "--", &rel])
            .output()
            .is_ok_and(|o| o.status.success() && !o.stdout.is_empty())
    }
}

/// Last activity of a repo: mtime of `.git/logs/HEAD` (commit, checkout, pull, clone).
/// `None` for a repo with no history yet, so the caller falls back to file times.
pub fn last_activity(repo: &Path) -> Option<SystemTime> {
    std::fs::metadata(repo.join(".git").join("logs").join("HEAD"))
        .and_then(|m| m.modified())
        .ok()
}
