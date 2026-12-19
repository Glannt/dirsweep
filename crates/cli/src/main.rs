//! `dirsweep scan|clean` — CLI over dirsweep-core.

use clap::{Args, Parser, Subcommand};
use dirsweep_core::delete::{
    DeleteMode, DeleteOptions, default_log_path, delete_all, too_big_for_trash,
};
use dirsweep_core::report::{Report, build, render_json, render_table};
use dirsweep_core::util::{fmt_bytes, plain_path};
use dirsweep_core::{Event, ScanOptions, preset::presets_from_csv, scan};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};

const EXIT_OK: u8 = 0;
const EXIT_PARTIAL: u8 = 1;
const EXIT_FATAL: u8 = 2;
const EXIT_EMPTY: u8 = 3;

#[derive(Parser)]
#[command(
    name = "dirsweep",
    version,
    about = "Find and remove build/dependency folders (node_modules, target, dist, ...)"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Report candidates. Never deletes.
    Scan(CommonArgs),
    /// Report candidates, then delete them when --yes is given.
    Clean {
        #[command(flatten)]
        common: CommonArgs,
        /// Actually delete. Without it, clean is a dry run.
        #[arg(long)]
        yes: bool,
        /// Delete permanently instead of moving to the Recycle Bin.
        #[arg(long)]
        permanent: bool,
    },
    /// List temp and global dev caches with sizes and the cleanup each would run. Read-only.
    System,
    /// List AppData folders that match no installed program. Read-only.
    Leftovers,
}

fn list_system() -> u8 {
    use dirsweep_core::system::{Env, items, measure_items};
    let mut its = items(&Env::from_os());
    measure_items(&mut its);
    for it in &its {
        let size = match (it.exists, it.bytes) {
            (false, _) => "-".to_string(),
            (true, b) => fmt_bytes(b.unwrap_or(0)),
        };
        let ready = if it.runnable() {
            ""
        } else {
            "  [not runnable]"
        };
        println!("{:<34} {:>10}  {}{ready}", it.label, size, it.describe());
    }
    EXIT_OK
}

fn list_leftovers() -> u8 {
    use dirsweep_core::leftovers::{default_parents, find, installed_apps, list_dirs};
    let found = find(
        &list_dirs(&default_parents()),
        &installed_apps(),
        SystemTime::now(),
        Duration::from_secs(90 * 86_400),
    );
    for l in &found {
        let idle = l
            .idle_secs
            .map_or("?".into(), |s| format!("{}d", s / 86_400));
        println!(
            "{:>6}  {}  {:?}",
            idle,
            plain_path(&l.path).display(),
            l.reason
        );
    }
    if found.is_empty() {
        EXIT_EMPTY
    } else {
        EXIT_OK
    }
}

#[derive(Args)]
struct CommonArgs {
    /// Folders to scan.
    #[arg(required = true)]
    paths: Vec<PathBuf>,
    /// Comma-separated presets (js,py,rust,dotnet,java,go,flutter,ios,infra,zig,elixir,haskell,elm,cmake,unity,unreal).
    #[arg(long)]
    preset: Option<String>,
    /// Extra folder name or relative-path glob to treat as a candidate. Repeatable.
    #[arg(long)]
    include: Vec<String>,
    /// Folder name or relative-path glob to skip entirely. Repeatable; wins over --include.
    #[arg(long)]
    exclude: Vec<String>,
    /// Only report candidates freeing at least this much, e.g. 100MB, 2GB.
    #[arg(long, value_parser = parse_size)]
    min_size: Option<u64>,
    /// Only report projects idle for at least this long, e.g. 30d, 12h.
    #[arg(long, value_parser = parse_age)]
    older_than: Option<Duration>,
    /// Deepest folder level to look at (root's children are level 1).
    #[arg(long)]
    max_depth: Option<usize>,
    /// Worker threads.
    #[arg(long)]
    jobs: Option<usize>,
    /// Skip measuring sizes (faster).
    #[arg(long)]
    no_size: bool,
    /// Machine-readable output.
    #[arg(long)]
    json: bool,
}

fn parse_size(s: &str) -> Result<u64, String> {
    let lower = s.trim().to_ascii_lowercase();
    let split = lower
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(lower.len());
    let (num, unit) = lower.split_at(split);
    let n: u64 = num.parse().map_err(|_| format!("bad size '{s}'"))?;
    let mul = match unit.trim() {
        "" | "b" => 1,
        "k" | "kb" | "kib" => 1 << 10,
        "m" | "mb" | "mib" => 1 << 20,
        "g" | "gb" | "gib" => 1 << 30,
        "t" | "tb" | "tib" => 1 << 40,
        _ => return Err(format!("bad size unit in '{s}'")),
    };
    n.checked_mul(mul)
        .ok_or_else(|| format!("size too large '{s}'"))
}

fn parse_age(s: &str) -> Result<Duration, String> {
    let lower = s.trim().to_ascii_lowercase();
    let (num, unit) = lower.split_at(lower.len().saturating_sub(1));
    let n: u64 = num
        .parse()
        .map_err(|_| format!("bad age '{s}', use 30d / 12h / 90m / 45s"))?;
    let secs = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86_400,
        _ => return Err(format!("bad age unit in '{s}'")),
    };
    Ok(Duration::from_secs(n * secs))
}

fn main() -> ExitCode {
    ExitCode::from(run(Cli::parse()))
}

fn run(cli: Cli) -> u8 {
    let (common, delete) = match cli.cmd {
        Cmd::Scan(c) => (c, None),
        Cmd::Clean {
            common,
            yes,
            permanent,
        } => (common, Some((yes, permanent))),
        Cmd::System => return list_system(),
        Cmd::Leftovers => return list_leftovers(),
    };
    let presets = match presets_from_csv(common.preset.as_deref()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return EXIT_FATAL;
        }
    };
    let opts = ScanOptions {
        presets,
        include: common.include.clone(),
        exclude: common.exclude.clone(),
        max_depth: common.max_depth,
        measure: !common.no_size,
        jobs: common.jobs,
    };
    let progress = !common.json && std::io::stderr().is_terminal();
    let cancel = AtomicBool::new(false);
    let on = |e: Event| {
        if let (true, Event::Progress { dirs }) = (progress, e) {
            eprint!("\rscanned {dirs} folders...");
        }
    };

    let mut reports: Vec<Report> = vec![];
    for path in &common.paths {
        match scan(path, &opts, &cancel, &on) {
            Ok(r) => reports.push(build(r, common.min_size.unwrap_or(0), common.older_than)),
            Err(e) => {
                eprintln!("error: {e:#}");
                return EXIT_FATAL;
            }
        }
    }
    if progress {
        eprint!("\r\x1b[2K");
    }
    if common.json {
        println!("{}", render_json(&reports));
    } else {
        for r in &reports {
            print!("{}", render_table(r));
        }
    }
    let total: usize = reports.iter().map(|r| r.candidates.len()).sum();
    if total == 0 {
        return EXIT_EMPTY;
    }
    let Some((yes, permanent)) = delete else {
        return EXIT_OK;
    };
    if !yes {
        if !common.json {
            println!(
                "DRY RUN - add --yes to delete (Recycle Bin by default, --permanent to skip it)"
            );
            if !permanent {
                let big = too_big_for_trash(reports.iter().flat_map(|r| &r.candidates));
                if !big.is_empty() {
                    println!(
                        "WARNING: {} folders are larger than their drive's Recycle Bin and will fail without --permanent:",
                        big.len()
                    );
                    for c in big {
                        println!(
                            "  {} ({})",
                            plain_path(&c.path).display(),
                            fmt_bytes(c.bytes)
                        );
                    }
                }
            }
        }
        return EXIT_OK;
    }

    let candidates: Vec<_> = reports.into_iter().flat_map(|r| r.candidates).collect();
    let opts = DeleteOptions {
        jobs: common.jobs.unwrap_or(0),
        mode: if permanent {
            DeleteMode::Permanent
        } else {
            DeleteMode::Trash
        },
        log_path: default_log_path(SystemTime::now()),
    };
    let summary = delete_all(&candidates, &opts, &cancel, &|_| {});
    if !common.json {
        println!(
            "deleted {} folders, freed {}",
            summary.deleted.len(),
            fmt_bytes(summary.bytes_freed)
        );
        for (p, e) in &summary.failures {
            println!("FAILED {}: {e}", plain_path(p).display());
        }
        if let Some(log) = &summary.log_path {
            println!("log: {}", log.display());
        }
    }
    if summary.failures.is_empty() {
        EXIT_OK
    } else {
        EXIT_PARTIAL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_units() {
        assert_eq!(parse_size("100MB").unwrap(), 100 * 1024 * 1024);
        assert_eq!(parse_size("1024").unwrap(), 1024);
        assert_eq!(parse_size("2gb").unwrap(), 2 << 30);
        assert!(parse_size("5xb").is_err());
    }

    #[test]
    fn age_units() {
        assert_eq!(parse_age("30d").unwrap(), Duration::from_secs(30 * 86_400));
        assert_eq!(parse_age("12h").unwrap(), Duration::from_secs(12 * 3600));
        assert!(parse_age("3w").is_err());
    }
}
