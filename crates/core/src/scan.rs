//! Parallel walk: find candidates, prune at each match, never follow links.

use crate::gitinfo::{GitCtx, last_activity};
use crate::manifest::ManifestCache;
use crate::preset::{Match, Preset, Tier, is_denied_component, is_veto, match_name};
use crate::safety::PathGuard;
use crate::size::{may_be_hardlinked, measure};
use crate::util::newest_mtime;
use crate::{Candidate, Event, Note, SkipReason, Skipped};
use globset::{GlobSet, GlobSetBuilder};
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::SystemTime;

#[derive(Clone, Debug, Default)]
pub struct ScanOptions {
    pub presets: Vec<Preset>,
    /// Extra directory names / relative paths to treat as Safe candidates.
    pub include: Vec<String>,
    /// Names / relative paths never to report or enter. Wins over `include`.
    pub exclude: Vec<String>,
    /// Depth of the deepest directory considered; root's children are depth 1.
    pub max_depth: Option<usize>,
    pub measure: bool,
    pub jobs: Option<usize>,
}

#[derive(Debug, Default)]
pub struct ScanResult {
    pub root: PathBuf,
    pub candidates: Vec<Candidate>,
    pub skipped: Vec<Skipped>,
    pub dirs_visited: u64,
    pub depth_pruned: u64,
}

fn globset(patterns: &[String]) -> anyhow::Result<GlobSet> {
    let mut b = GlobSetBuilder::new();
    for p in patterns {
        b.add(
            globset::GlobBuilder::new(p)
                .case_insensitive(true)
                .literal_separator(false)
                .build()?,
        );
    }
    Ok(b.build()?)
}

struct Ctx<'a> {
    guard: &'a PathGuard,
    opts: &'a ScanOptions,
    include: GlobSet,
    exclude: GlobSet,
    home: Option<PathBuf>,
    cancel: &'a AtomicBool,
    on: &'a (dyn Fn(Event) + Sync),
    manifests: ManifestCache,
    git: GitCtx,
    idle_cache: Mutex<HashMap<PathBuf, Option<SystemTime>>>,
    now: SystemTime,
    visited: AtomicU64,
    depth_pruned: AtomicU64,
    found: Mutex<Vec<Candidate>>,
    skipped: Mutex<Vec<Skipped>>,
}

impl Ctx<'_> {
    fn skip(&self, path: PathBuf, reason: SkipReason) {
        self.skipped.lock().unwrap().push(Skipped { path, reason });
    }

    /// Decide whether a matched directory is a candidate; returns `why` or the skip reason.
    fn classify(&self, m: &Match, path: &Path) -> Result<(Option<String>, PathBuf), SkipReason> {
        let parent = path.parent().unwrap_or(path).to_path_buf();
        if m.tier == Tier::Safe {
            return Ok((None, parent));
        }
        if let Some(repo) = self.git.repo_for(&parent) {
            if self.git.is_ignored(&repo, path) {
                return Ok((Some(".gitignore".into()), parent));
            }
            if self.git.is_tracked(&repo, path) {
                return Err(SkipReason::Tracked);
            }
        }
        match self.manifests.justify(m, path, &self.guard.root) {
            Some(man) => {
                let project = man.parent().unwrap_or(&parent).to_path_buf();
                // pyvenv.cfg lives inside the venv; the project is the venv's parent.
                let project = if project == path { parent } else { project };
                Ok((
                    Some(crate::util::plain_path(&man).to_string_lossy().into_owned()),
                    project,
                ))
            }
            None => Err(SkipReason::NoManifest),
        }
    }

    fn last_active(&self, project: &Path) -> Option<SystemTime> {
        if let Some(t) = self.idle_cache.lock().unwrap().get(project) {
            return *t;
        }
        let presets = &self.opts.presets;
        let t = match self.git.repo_for(project).and_then(|r| last_activity(&r)) {
            Some(t) => Some(t),
            None => newest_mtime(project, 2000, &|name| {
                name.starts_with('.') || is_veto(name) || match_name(name, presets).is_some()
            }),
        };
        self.idle_cache
            .lock()
            .unwrap()
            .insert(project.to_path_buf(), t);
        t
    }

    fn rel_str(&self, path: &Path) -> String {
        path.strip_prefix(&self.guard.root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    }
}

fn walk<'s>(s: &rayon::Scope<'s>, ctx: &'s Ctx<'s>, dir: PathBuf, depth: usize) {
    if ctx.cancel.load(Ordering::Relaxed) {
        return;
    }
    let n = ctx.visited.fetch_add(1, Ordering::Relaxed) + 1;
    if n.is_multiple_of(2000) {
        (ctx.on)(Event::Progress { dirs: n });
    }
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return;
    };
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        let path = e.path();
        if ft.is_symlink() {
            // Junctions report as symlinks too. Only directory-ish links matter; files are noise.
            if std::fs::metadata(&path).is_ok_and(|m| m.is_dir()) {
                ctx.skip(path, SkipReason::Symlink);
            }
            continue;
        }
        if !ft.is_dir() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        if name.eq_ignore_ascii_case(".git") {
            continue;
        }
        if is_veto(&name) {
            ctx.skip(path, SkipReason::Veto);
            continue;
        }
        let home_gradle = name.eq_ignore_ascii_case(".gradle")
            && ctx.home.as_deref().is_some_and(|h| plain_eq(h, &dir));
        if is_denied_component(&name) || home_gradle {
            ctx.skip(path, SkipReason::Denied);
            continue;
        }
        let child_depth = depth + 1;
        if ctx.opts.max_depth.is_some_and(|max| child_depth > max) {
            ctx.depth_pruned.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let rel = ctx.rel_str(&path);
        if ctx.exclude.is_match(&name) || ctx.exclude.is_match(&rel) {
            continue;
        }
        let m = if ctx.include.is_match(&name) || ctx.include.is_match(&rel) {
            Some(Match {
                kind: "include",
                tier: Tier::Safe,
                manifests: vec![],
            })
        } else {
            match_name(&name, &ctx.opts.presets)
        };
        if let Some(m) = m {
            match ctx.classify(&m, &path) {
                Ok((why, project)) => {
                    let idle = ctx
                        .last_active(&project)
                        .and_then(|t| ctx.now.duration_since(t).ok());
                    let c = Candidate {
                        root: ctx.guard.root.clone(),
                        path,
                        kind: m.kind.to_string(),
                        tier: m.tier,
                        project,
                        why,
                        idle_secs: idle.map(|d| d.as_secs()),
                        ..Default::default()
                    };
                    (ctx.on)(Event::Found(c.clone()));
                    ctx.found.lock().unwrap().push(c);
                    continue; // prune: never look inside a match
                }
                Err(reason) => ctx.skip(path.clone(), reason),
            }
        }
        s.spawn(move |s| walk(s, ctx, path, child_depth));
    }
}

fn plain_eq(a: &Path, b: &Path) -> bool {
    crate::util::plain_path(a)
        .to_string_lossy()
        .eq_ignore_ascii_case(&crate::util::plain_path(b).to_string_lossy())
}

/// Scans `root`. Events stream through `on` while the scan runs; the full result is returned.
pub fn scan(
    root: &Path,
    opts: &ScanOptions,
    cancel: &AtomicBool,
    on: &(dyn Fn(Event) + Sync),
) -> anyhow::Result<ScanResult> {
    let guard = PathGuard::new(root)?;
    let ctx = Ctx {
        guard: &guard,
        opts,
        include: globset(&opts.include)?,
        exclude: globset(&opts.exclude)?,
        home: crate::util::env_path("USERPROFILE"),
        cancel,
        on,
        manifests: ManifestCache::default(),
        git: GitCtx::default(),
        idle_cache: Mutex::default(),
        now: SystemTime::now(),
        visited: AtomicU64::new(0),
        depth_pruned: AtomicU64::new(0),
        found: Mutex::default(),
        skipped: Mutex::default(),
    };
    let run = || {
        rayon::scope(|s| walk(s, &ctx, guard.root.clone(), 0));
        let mut found = std::mem::take(&mut *ctx.found.lock().unwrap());
        if opts.measure {
            found.par_iter_mut().for_each(|c| {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                let m = measure(&c.path, may_be_hardlinked(&c.path));
                c.apply(m);
                on(Event::Measured {
                    path: c.path.clone(),
                    m,
                });
            });
        }
        found
    };
    let candidates = match opts.jobs {
        Some(n) if n > 0 => rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()?
            .install(run),
        _ => run(),
    };
    Ok(ScanResult {
        root: guard.root.clone(),
        candidates,
        skipped: std::mem::take(&mut *ctx.skipped.lock().unwrap()),
        dirs_visited: ctx.visited.load(Ordering::Relaxed),
        depth_pruned: ctx.depth_pruned.load(Ordering::Relaxed),
    })
}

impl Candidate {
    pub fn apply(&mut self, m: crate::size::Measured) {
        self.bytes = m.bytes;
        self.freed = m.freed;
        self.files = m.files;
        self.measured = true;
        self.notes.clear();
        if m.hardlinked {
            self.notes.push(Note::Hardlink);
        }
        if m.cloud {
            self.notes.push(Note::Cloud);
        }
    }
}
