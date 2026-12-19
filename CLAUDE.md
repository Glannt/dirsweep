# dirsweep

<!-- Fill the sections below during the first audit (workflows/audit.md). Keep them true. -->

## Overview
- Purpose: find build/dependency folders (target, node_modules, .next, ...) in projects and
  delete them safely (Recycle Bin by default). System caches and leftovers are secondary.
- Stack: Rust 2024 workspace. eframe/egui 0.38 (glow renderer), rayon, trash, winreg, clap.
- Entry points: `crates/cli/src/main.rs` (bin `dirsweep`), `crates/gui/src/main.rs`
  (bin `dirsweep-gui`).

## Structure
- `crates/core`: scan (parallel walker, presets, git/manifest vouching), size, usage (disk usage view), safety
  (PathGuard), delete, report, system caches, leftovers. No UI code.
- `crates/cli`, `crates/gui`: frontends; depend on core only.
- `docs/spec.md`, `docs/plan.md`, `docs/architecture-review.md` (phases vs Czkawka).

## Commands
```powershell
cargo test --workspace
cargo run -p dirsweep-gui
cargo run -p dirsweep -- scan D:\WorkSpace
cargo build --release
```

## Project rules
- Never delete anything on the user's machine while testing. Fixtures live under
  `CARGO_TARGET_TMPDIR`, not `%TEMP%` (the guard denies AppData).
- `cargo build --release` fails with "Access is denied" while the GUI is open: build debug
  or ask the user to close it.

## Common mistakes
<!-- Symptom / root cause / why dangerous / fix / how to verify. -->

## Known technical debt
<!-- Issue / severity / impact / recommended fix / priority. -->

<!-- standards:begin -->
## Engineering standards (engineering-standards v0.2.0, managed by `standards.mjs apply` — do not edit inside this block)

Profiles: lang-rust, desktop-egui, domain-file-cleanup.
Workflows — read the matching one before an audit, feature, bugfix, refactor, optimization or release: `.claude/standards/workflows/`.
Project-specific rules elsewhere in this file override these standards.

@.claude/standards/core/CORE.md
@.claude/standards/profiles/lang/rust.md
@.claude/standards/profiles/desktop/common.md
@.claude/standards/profiles/desktop/egui.md
@.claude/standards/profiles/domain/file-cleanup.md
<!-- standards:end -->
