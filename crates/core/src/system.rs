//! System tab: temp and global dev-tool caches, from a fixed allowlist only.

use crate::size::measure;
use crate::util::{command, newest_mtime};
use rayon::prelude::*;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Resolved environment, injected so tests do not touch the real profile.
#[derive(Clone, Debug, Default)]
pub struct Env {
    pub temp: Option<PathBuf>,
    pub local: Option<PathBuf>,
    pub home: Option<PathBuf>,
    pub path: Option<OsString>,
    pub pathext: Option<OsString>,
    /// WSL distro folders (`BasePath` under HKCU\...\Lxss).
    pub wsl_bases: Vec<PathBuf>,
}

impl Env {
    pub fn from_os() -> Self {
        use crate::util::env_path;
        Self {
            temp: env_path("TEMP"),
            local: env_path("LOCALAPPDATA"),
            home: env_path("USERPROFILE"),
            path: std::env::var_os("PATH"),
            pathext: std::env::var_os("PATHEXT"),
            wsl_bases: wsl_base_paths(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Run the tool's own cleanup command.
    Command {
        program: &'static str,
        args: Vec<String>,
    },
    /// Delete what is inside each folder, keep the folder. Locked entries are skipped.
    ClearContents(Vec<PathBuf>),
    /// Delete each folder entirely.
    RemoveDirs(Vec<PathBuf>),
    /// Delete top-level entries of `dir` not modified for `age`. Permanent: temp gains nothing in the Recycle Bin.
    RemoveOlderThan { dir: PathBuf, age: Duration },
    /// Open a Windows settings page.
    OpenUri(&'static str),
    /// Only show advice; nothing runs.
    SuggestOnly(String),
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: &'static str,
    pub label: &'static str,
    pub note: &'static str,
    pub paths: Vec<PathBuf>,
    pub exists: bool,
    pub bytes: Option<u64>,
    pub action: Action,
    /// Full path of the program for `Action::Command`, when found in PATH.
    pub tool: Option<PathBuf>,
}

impl Item {
    /// What runs, shown verbatim to the user before they click.
    pub fn describe(&self) -> String {
        match &self.action {
            Action::Command { program, args } => format!("{program} {}", args.join(" ")),
            Action::ClearContents(p) => format!("xóa nội dung: {}", join(p)),
            Action::RemoveDirs(p) => format!("xóa thư mục: {}", join(p)),
            Action::RemoveOlderThan { dir, age } => {
                format!(
                    "xóa mục cũ hơn {} ngày trong {}",
                    age.as_secs() / 86_400,
                    dir.display()
                )
            }
            Action::OpenUri(u) => format!("mở {u}"),
            Action::SuggestOnly(s) => s.clone(),
        }
    }

    pub fn runnable(&self) -> bool {
        match &self.action {
            Action::Command { .. } => self.tool.is_some() && self.exists,
            Action::OpenUri(_) => true,
            Action::SuggestOnly(_) => false,
            _ => self.exists,
        }
    }
}

fn join(p: &[PathBuf]) -> String {
    p.iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join("; ")
}

/// Finds `program` in PATH, trying each PATHEXT extension (npm is `npm.cmd`).
pub fn which(program: &str, env: &Env) -> Option<PathBuf> {
    let exts: Vec<String> = env
        .pathext
        .as_ref()
        .map(|e| {
            e.to_string_lossy()
                .split(';')
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_else(|| vec![".COM".into(), ".EXE".into(), ".BAT".into(), ".CMD".into()]);
    let path = env.path.as_ref()?;
    std::env::split_paths(path).find_map(|dir| {
        exts.iter()
            .map(|e| dir.join(format!("{program}{e}")))
            .find(|p| p.is_file())
    })
}

/// Toolchains that look removable: not the default and not pinned by a project.
pub fn rustup_suggestions(
    toolchains_dir: &Path,
    default: Option<&str>,
    pinned: &[String],
) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(toolchains_dir) else {
        return vec![];
    };
    let mut out: Vec<String> = rd
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| default.is_none_or(|d| !name.starts_with(d)))
        .filter(|name| !pinned.iter().any(|p| name.starts_with(p.as_str())))
        .collect();
    out.sort();
    out
}

fn rustup_default(rustup: &Path) -> Option<String> {
    let out = command(rustup).arg("default").output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    s.split_whitespace().next().map(str::to_string)
}

/// Old browser builds: for each `<name>-<build>` keep the highest build.
fn playwright_old(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut builds: Vec<(String, u64, PathBuf)> = rd
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let (base, num) = name.rsplit_once('-')?;
            Some((base.to_string(), num.parse().ok()?, e.path()))
        })
        .collect();
    builds.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    let mut old = vec![];
    for (i, b) in builds.iter().enumerate() {
        if i > 0 && builds[i - 1].0 == b.0 {
            old.push(b.2.clone());
        }
    }
    old
}

pub fn items(env: &Env) -> Vec<Item> {
    let mut v = vec![];
    let mut push = |id, label, note, paths: Vec<PathBuf>, action: Action| {
        let tool = match &action {
            Action::Command { program, .. } => which(program, env),
            _ => None,
        };
        let exists = paths.iter().any(|p| p.exists()) || matches!(action, Action::OpenUri(_));
        v.push(Item {
            id,
            label,
            note,
            paths,
            exists,
            bytes: None,
            action,
            tool,
        });
    };
    let cmd = |program, args: &[&str]| Action::Command {
        program,
        args: args.iter().map(|s| s.to_string()).collect(),
    };

    if let Some(t) = &env.temp {
        push(
            "temp",
            "Temp người dùng",
            "Bỏ qua file đang bị khóa",
            vec![t.clone()],
            Action::RemoveOlderThan {
                dir: t.clone(),
                age: Duration::from_secs(7 * 86_400),
            },
        );
    }
    if let Some(l) = &env.local {
        push(
            "npm",
            "npm cache",
            "",
            vec![l.join("npm-cache")],
            cmd("npm", &["cache", "clean", "--force"]),
        );
        push(
            "pnpm",
            "pnpm store",
            "Không xóa tay store",
            vec![l.join("pnpm").join("store"), l.join("pnpm-cache")],
            cmd("pnpm", &["store", "prune"]),
        );
        push(
            "yarn",
            "Yarn cache",
            "",
            vec![l.join("Yarn").join("Cache")],
            cmd("yarn", &["cache", "clean"]),
        );
        push(
            "pip",
            "pip cache",
            "",
            vec![l.join("pip").join("cache")],
            cmd("pip", &["cache", "purge"]),
        );
        push(
            "uv",
            "uv cache",
            "",
            vec![l.join("uv").join("cache")],
            cmd("uv", &["cache", "prune"]),
        );
        let pw = l.join("ms-playwright");
        let old = playwright_old(&pw);
        push(
            "playwright",
            "Playwright (bản cũ)",
            "Giữ bản mới nhất mỗi trình duyệt",
            old.clone(),
            Action::RemoveDirs(old),
        );
        push(
            "docker",
            "Docker",
            "Không xóa tay thư mục Docker",
            vec![l.join("Docker")],
            cmd("docker", &["system", "prune", "-f"]),
        );
        let crash = l.join("CrashDumps");
        push(
            "crashdumps",
            "Crash dumps",
            "",
            vec![crash.clone()],
            Action::ClearContents(vec![crash]),
        );
        let d3d = l.join("D3DSCache");
        push(
            "d3dscache",
            "Shader cache (D3DSCache)",
            "Tự tạo lại",
            vec![d3d.clone()],
            Action::ClearContents(vec![d3d]),
        );
    }
    if let Some(h) = &env.home {
        push(
            "bun",
            "bun cache",
            "",
            vec![h.join(".bun").join("install").join("cache")],
            cmd("bun", &["pm", "cache", "rm"]),
        );
        let reg = h.join(".cargo").join("registry");
        let cargo_dirs = vec![
            reg.join("cache"),
            reg.join("src"),
            h.join(".cargo").join("git").join("checkouts"),
        ];
        push(
            "cargo",
            "Cargo registry cache",
            "Tải lại được; không đụng registry/index và .cargo/bin",
            cargo_dirs.clone(),
            Action::ClearContents(cargo_dirs),
        );
        push(
            "nuget",
            "NuGet packages",
            "",
            vec![h.join(".nuget").join("packages")],
            cmd("dotnet", &["nuget", "locals", "all", "--clear"]),
        );
        let gradle = h.join(".gradle").join("caches");
        push(
            "gradle",
            "Gradle caches",
            "Tắt Gradle daemon trước",
            vec![gradle.clone()],
            Action::ClearContents(vec![gradle]),
        );
        let m2 = h.join(".m2").join("repository");
        push(
            "maven",
            "Maven repository",
            "Tải lại được, chậm",
            vec![m2.clone()],
            Action::ClearContents(vec![m2]),
        );
        let tc = h.join(".rustup").join("toolchains");
        let default = which("rustup", env).and_then(|r| rustup_default(&r));
        let extra = rustup_suggestions(&tc, default.as_deref(), &[]);
        let advice = if extra.is_empty() {
            "Chỉ có toolchain mặc định".to_string()
        } else {
            let cmds: Vec<_> = extra
                .iter()
                .map(|t| format!("rustup toolchain uninstall {t}"))
                .collect();
            format!(
                "Không phải mặc định ({}): {}",
                default.as_deref().unwrap_or("?"),
                cmds.join(" ; ")
            )
        };
        let paths = extra.iter().map(|t| tc.join(t)).collect();
        push(
            "rustup",
            "Rust toolchains thừa",
            "Chỉ gợi ý, kiểm tra rust-toolchain.toml trước",
            paths,
            Action::SuggestOnly(advice),
        );
    }
    let disks = wsl_disks(&env.wsl_bases);
    if !disks.is_empty() {
        // diskpart ships with every edition; Optimize-VHD needs Hyper-V (not on Windows Home).
        let cmds: Vec<_> = disks
            .iter()
            .map(|p| {
                format!(
                    "select vdisk file=\"{}\" / attach vdisk readonly / compact vdisk / detach vdisk",
                    p.display()
                )
            })
            .collect();
        let advice = format!(
            "Docker: chạy docker system prune rồi thoát Docker Desktop. Chạy wsl --shutdown. Mở terminal quyền admin, gõ diskpart, rồi lần lượt: {} / exit. Muốn thu gọn nhiều hơn: chạy sudo fstrim -av trong distro trước khi wsl --shutdown",
            cmds.join(" / ")
        );
        push(
            "wsl-vhdx",
            "Ổ đĩa ảo WSL/Docker (.vhdx)",
            "Không tự nhỏ lại khi xóa dữ liệu bên trong. Chỉ gợi ý, không chạy gì",
            disks,
            Action::SuggestOnly(advice),
        );
    }
    push(
        "storagesense",
        "Windows Update, C:\\Windows\\Temp",
        "Cần quyền admin: dùng Storage Sense",
        vec![],
        Action::OpenUri("ms-settings:storagesense"),
    );
    v
}

/// Distro folders registered with WSL for the current user.
fn wsl_base_paths() -> Vec<PathBuf> {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    let Ok(lxss) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Lxss")
    else {
        return vec![];
    };
    lxss.enum_keys()
        .flatten()
        .filter_map(|k| {
            lxss.open_subkey(k)
                .ok()?
                .get_value::<String, _>("BasePath")
                .ok()
        })
        .map(PathBuf::from)
        .collect()
}

/// `*.vhdx` in each distro folder and in its sibling `disk` folder, where Docker Desktop
/// keeps `docker_data.vhdx` next to its `main` distro.
pub fn wsl_disks(bases: &[PathBuf]) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = bases
        .iter()
        .flat_map(|b| [Some(b.clone()), b.parent().map(|p| p.join("disk"))])
        .flatten()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|rd| rd.flatten().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("vhdx"))
                && p.is_file()
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Fills `bytes` for every item, in parallel, never following links.
pub fn measure_items(items: &mut [Item]) {
    items.par_iter_mut().for_each(|it| {
        if it.exists {
            it.bytes = Some(
                it.paths
                    .iter()
                    .filter(|p| !is_link(p))
                    .map(|p| match std::fs::metadata(p) {
                        Ok(md) if md.is_file() => md.len(),
                        _ => measure(p, false).bytes,
                    })
                    .sum(),
            );
        }
    });
}

fn is_link(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

fn remove_entry(p: &Path) -> std::io::Result<()> {
    let md = std::fs::symlink_metadata(p)?;
    if md.is_dir() && !md.file_type().is_symlink() {
        std::fs::remove_dir_all(p)
    } else if md.file_type().is_symlink() && md.is_dir() {
        std::fs::remove_dir(p) // a junction: remove the link, never its target
    } else {
        std::fs::remove_file(p)
    }
}

/// (removed, failed) counts for the top-level entries of `dir` matching `pick`.
fn remove_children(dir: &Path, pick: &dyn Fn(&std::fs::DirEntry) -> bool) -> (u64, u64) {
    let (mut ok, mut failed) = (0, 0);
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (0, 0);
    };
    for e in rd.flatten() {
        if !pick(&e) {
            continue;
        }
        match remove_entry(&e.path()) {
            Ok(()) => ok += 1,
            Err(_) => failed += 1,
        }
    }
    (ok, failed)
}

/// Deletes top-level entries of `dir` whose newest file is older than `age`.
pub fn clean_older_than(dir: &Path, age: Duration, now: SystemTime) -> (u64, u64) {
    remove_children(dir, &|e| {
        let own = e.metadata().and_then(|m| m.modified()).ok();
        let inner = if e.file_type().is_ok_and(|t| t.is_dir()) {
            newest_mtime(&e.path(), 20_000, &|_| false)
        } else {
            None
        };
        let newest = own.into_iter().chain(inner).max();
        newest.is_some_and(|t| now.duration_since(t).is_ok_and(|d| d >= age))
    })
}

/// Runs an item's action. Returns a human-readable result.
pub fn run(item: &Item) -> anyhow::Result<String> {
    match &item.action {
        Action::Command { args, .. } => {
            let tool = item
                .tool
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("không tìm thấy công cụ trong PATH"))?;
            let out = command(tool).args(args).output()?;
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            anyhow::ensure!(out.status.success(), "lệnh lỗi ({}): {text}", out.status);
            Ok(text)
        }
        Action::ClearContents(dirs) => {
            let (mut ok, mut failed) = (0, 0);
            for d in dirs.iter().filter(|d| !is_link(d)) {
                let (o, f) = remove_children(d, &|_| true);
                ok += o;
                failed += f;
            }
            Ok(format!("đã xóa {ok} mục, bỏ qua {failed} mục đang bị khóa"))
        }
        Action::RemoveDirs(dirs) => {
            let mut failed = vec![];
            for d in dirs {
                if is_link(d) || remove_entry(d).is_err() {
                    failed.push(d.display().to_string());
                }
            }
            Ok(format!(
                "đã xóa {} thư mục, lỗi: {}",
                dirs.len() - failed.len(),
                failed.len()
            ))
        }
        Action::RemoveOlderThan { dir, age } => {
            anyhow::ensure!(!is_link(dir), "temp là junction, không xử lý");
            let (ok, failed) = clean_older_than(dir, *age, SystemTime::now());
            Ok(format!(
                "đã xóa {ok} mục cũ, bỏ qua {failed} mục đang bị khóa"
            ))
        }
        Action::OpenUri(uri) => {
            command("explorer").arg(uri).spawn()?;
            Ok(format!("đã mở {uri}"))
        }
        Action::SuggestOnly(s) => Ok(s.clone()),
    }
}
