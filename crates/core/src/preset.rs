//! Rule table: which directory names are build/dependency output, and what vouches for them.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    Js,
    Py,
    Rust,
    Dotnet,
    Java,
    Go,
    Flutter,
    Ios,
    Infra,
    Zig,
    Elixir,
    Haskell,
    Elm,
    Cmake,
    Unity,
    Unreal,
}

impl Preset {
    pub const ALL: [Preset; 16] = [
        Preset::Js,
        Preset::Py,
        Preset::Rust,
        Preset::Dotnet,
        Preset::Java,
        Preset::Go,
        Preset::Flutter,
        Preset::Ios,
        Preset::Infra,
        Preset::Zig,
        Preset::Elixir,
        Preset::Haskell,
        Preset::Elm,
        Preset::Cmake,
        Preset::Unity,
        Preset::Unreal,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Preset::Js => "js",
            Preset::Py => "py",
            Preset::Rust => "rust",
            Preset::Dotnet => "dotnet",
            Preset::Java => "java",
            Preset::Go => "go",
            Preset::Flutter => "flutter",
            Preset::Ios => "ios",
            Preset::Infra => "infra",
            Preset::Zig => "zig",
            Preset::Elixir => "elixir",
            Preset::Haskell => "haskell",
            Preset::Elm => "elm",
            Preset::Cmake => "cmake",
            Preset::Unity => "unity",
            Preset::Unreal => "unreal",
        }
    }

    /// Unity and Unreal use generic names (`Library`, `Binaries`), so they are opt-in.
    pub fn on_by_default(self) -> bool {
        !matches!(self, Preset::Unity | Preset::Unreal)
    }
}

pub fn default_presets() -> Vec<Preset> {
    Preset::ALL
        .into_iter()
        .filter(|p| p.on_by_default())
        .collect()
}

/// `None` or empty means the default set.
pub fn presets_from_csv(s: Option<&str>) -> anyhow::Result<Vec<Preset>> {
    let Some(s) = s.filter(|s| !s.trim().is_empty()) else {
        return Ok(default_presets());
    };
    s.split(',')
        .map(|part| {
            let part = part.trim().to_ascii_lowercase();
            Preset::ALL
                .into_iter()
                .find(|p| p.name() == part)
                .ok_or_else(|| anyhow::anyhow!("unknown preset '{part}'"))
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Tier {
    Safe,
    Risky,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Manifest {
    Node,
    Python,
    /// `pyvenv.cfg` inside the directory itself.
    PyVenv,
    Cargo,
    Dotnet,
    Jvm,
    Go,
    Pubspec,
    Podfile,
    Zig,
    Mix,
    /// A `ProjectSettings` directory next to the candidate.
    Unity,
    /// A `*.uproject` file next to the candidate.
    Unreal,
}

pub struct Rule {
    pub pattern: &'static str,
    pub tier: Tier,
    pub manifests: &'static [Manifest],
    pub preset: Preset,
}

const fn safe(pattern: &'static str, preset: Preset) -> Rule {
    Rule {
        pattern,
        tier: Tier::Safe,
        manifests: &[],
        preset,
    }
}

const fn risky(pattern: &'static str, preset: Preset, manifests: &'static [Manifest]) -> Rule {
    Rule {
        pattern,
        tier: Tier::Risky,
        manifests,
        preset,
    }
}

use Manifest as M;
use Preset as P;

pub const RULES: &[Rule] = &[
    safe("node_modules", P::Js),
    safe(".next", P::Js),
    safe(".nuxt", P::Js),
    safe(".svelte-kit", P::Js),
    safe(".turbo", P::Js),
    safe(".parcel-cache", P::Js),
    safe(".vite", P::Js),
    safe(".angular", P::Js),
    safe("storybook-static", P::Js),
    safe("coverage", P::Js),
    safe(".nyc_output", P::Js),
    safe(".serverless", P::Js),
    risky("dist", P::Js, &[M::Node]),
    risky("out", P::Js, &[M::Node]),
    risky("build", P::Js, &[M::Node]),
    risky("release", P::Js, &[M::Node]),
    risky("debug", P::Js, &[M::Node]),
    risky(".output", P::Js, &[M::Node]),
    risky(".cache", P::Js, &[M::Node]),
    safe("__pycache__", P::Py),
    safe(".pytest_cache", P::Py),
    safe(".mypy_cache", P::Py),
    safe(".ruff_cache", P::Py),
    safe(".tox", P::Py),
    safe(".hypothesis", P::Py),
    safe(".ipynb_checkpoints", P::Py),
    safe("htmlcov", P::Py),
    safe("*.egg-info", P::Py),
    risky(".venv", P::Py, &[M::PyVenv]),
    risky("venv", P::Py, &[M::PyVenv]),
    risky("env", P::Py, &[M::PyVenv]),
    risky("dist", P::Py, &[M::Python]),
    risky("build", P::Py, &[M::Python]),
    risky("target", P::Rust, &[M::Cargo]),
    risky("bin", P::Dotnet, &[M::Dotnet]),
    risky("obj", P::Dotnet, &[M::Dotnet]),
    risky("testresults", P::Dotnet, &[M::Dotnet]),
    risky(".gradle", P::Java, &[M::Jvm]),
    risky("build", P::Java, &[M::Jvm]),
    risky("out", P::Java, &[M::Jvm]),
    risky("target", P::Java, &[M::Jvm]),
    risky("vendor", P::Go, &[M::Go]),
    safe(".dart_tool", P::Flutter),
    risky("build", P::Flutter, &[M::Pubspec]),
    risky("pods", P::Ios, &[M::Podfile]),
    safe(".terraform", P::Infra),
    risky(".zig-cache", P::Zig, &[M::Zig]),
    risky("zig-cache", P::Zig, &[M::Zig]),
    risky("zig-out", P::Zig, &[M::Zig]),
    risky("_build", P::Elixir, &[M::Mix]),
    risky("deps", P::Elixir, &[M::Mix]),
    safe(".stack-work", P::Haskell),
    safe("dist-newstyle", P::Haskell),
    safe("elm-stuff", P::Elm),
    safe("cmake-build-*", P::Cmake),
    risky("library", P::Unity, &[M::Unity]),
    risky("temp", P::Unity, &[M::Unity]),
    risky("logs", P::Unity, &[M::Unity]),
    risky("obj", P::Unity, &[M::Unity]),
    risky("binaries", P::Unreal, &[M::Unreal]),
    risky("intermediate", P::Unreal, &[M::Unreal]),
    risky("deriveddatacache", P::Unreal, &[M::Unreal]),
];

/// What a directory name matched, merged over every active rule with that name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// The rule pattern, e.g. `node_modules` or `*.egg-info`.
    pub kind: &'static str,
    pub tier: Tier,
    /// Any of these vouches for a `Risky` match.
    pub manifests: Vec<Manifest>,
}

fn pattern_matches(pattern: &str, lower_name: &str) -> bool {
    match (pattern.strip_prefix('*'), pattern.strip_suffix('*')) {
        (Some(suffix), _) => lower_name.len() > suffix.len() && lower_name.ends_with(suffix),
        (_, Some(prefix)) => lower_name.len() > prefix.len() && lower_name.starts_with(prefix),
        _ => lower_name == pattern,
    }
}

pub fn match_name(name: &str, active: &[Preset]) -> Option<Match> {
    let lower = name.to_ascii_lowercase();
    let mut found: Option<Match> = None;
    for rule in RULES
        .iter()
        .filter(|r| active.contains(&r.preset) && pattern_matches(r.pattern, &lower))
    {
        let m = found.get_or_insert(Match {
            kind: rule.pattern,
            tier: rule.tier,
            manifests: vec![],
        });
        if rule.tier == Tier::Safe {
            m.tier = Tier::Safe;
        }
        for &man in rule.manifests {
            if !m.manifests.contains(&man) {
                m.manifests.push(man);
            }
        }
    }
    found
}

const VETO: &[&str] = &[
    ".vercel", ".expo", ".idea", ".vscode", ".git", ".github", ".gitlab", ".svn", ".hg",
];

pub fn is_veto(name: &str) -> bool {
    VETO.iter().any(|v| v.eq_ignore_ascii_case(name))
}

const DENIED: &[&str] = &[
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "appdata",
    "$recycle.bin",
    "system volume information",
    ".pnpm-store",
    ".npm",
    ".cargo",
    ".rustup",
    ".m2",
    ".nuget",
    ".bun",
    ".docker",
];

/// Path components that are never scanned into or deleted.
/// `.gradle` is handled separately: it is a project candidate, denied only in the home folder.
pub fn is_denied_component(name: &str) -> bool {
    DENIED.iter().any(|d| d.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_names_need_no_manifest() {
        let m = match_name("node_modules", &Preset::ALL).unwrap();
        assert_eq!(m.tier, Tier::Safe);
        assert!(m.manifests.is_empty());
    }

    #[test]
    fn wildcard_patterns_match() {
        assert_eq!(
            match_name("mypkg.egg-info", &Preset::ALL).unwrap().kind,
            "*.egg-info"
        );
        assert_eq!(
            match_name("cmake-build-debug", &Preset::ALL).unwrap().kind,
            "cmake-build-*"
        );
        assert!(match_name(".egg-info", &Preset::ALL).is_none());
    }

    #[test]
    fn name_match_is_case_insensitive() {
        assert!(match_name("NODE_MODULES", &Preset::ALL).is_some());
        assert!(match_name("Pods", &Preset::ALL).is_some());
    }

    #[test]
    fn target_merges_rust_and_java_manifests() {
        let m = match_name("target", &default_presets()).unwrap();
        assert_eq!(m.tier, Tier::Risky);
        assert!(m.manifests.contains(&Manifest::Cargo) && m.manifests.contains(&Manifest::Jvm));
    }

    #[test]
    fn veto_and_deny() {
        assert!(is_veto(".vercel") && is_veto(".GIT"));
        assert!(is_denied_component("AppData") && is_denied_component(".pnpm-store"));
        assert!(!is_denied_component("project"));
    }

    #[test]
    fn unity_off_by_default() {
        let d = presets_from_csv(None).unwrap();
        assert!(!d.contains(&Preset::Unity));
        assert!(match_name("Library", &d).is_none());
        assert!(match_name("Library", &[Preset::Unity]).is_some());
    }

    #[test]
    fn csv_parsing() {
        assert_eq!(
            presets_from_csv(Some("js, PY")).unwrap(),
            vec![Preset::Js, Preset::Py]
        );
        assert!(presets_from_csv(Some("nope")).is_err());
    }
}
