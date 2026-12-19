# Profile: Language — Rust

- Edition and MSRV pinned in `Cargo.toml` (`rust-version`); `Cargo.lock` committed for
  binaries.
- Workspace for multi-crate projects: `crates/core` (domain, no I/O), `crates/infra`
  (fs, db, network), `apps/<bin>` (wiring, UI). Dependencies point to `core`, never back.
- Errors: `thiserror` enums in libraries, `anyhow` (with `.context(...)`) only in binaries /
  top-level. No `unwrap()`/`expect()` on external input or I/O; `expect` allowed only for
  true invariants with a message saying why it cannot fail.
- No `unsafe` without a `// SAFETY:` comment stating the invariant; keep it in small,
  tested functions. FFI (e.g. `windows` crate) wrapped in safe functions.
- Ownership: borrow over clone; clone in hot loops needs a reason. Prefer iterators.
- Concurrency: bounded channels; no blocking calls inside async tasks (use
  `spawn_blocking`); every spawned thread/task has an owner and shutdown path.
- Lints: `cargo clippy --all-targets -- -D warnings` clean; `cargo fmt` enforced.
  Consider `#![deny(clippy::unwrap_used)]` in library crates.
- Release profile: decide `lto`, `codegen-units`, `strip`, `panic` deliberately and
  document build time impact.
- Tests: unit tests next to code, integration tests in `tests/`; `#[ignore]` tests that
  touch the real machine, with a comment saying what they touch.
- Build output (`target/`) can grow to many GB: document where it lives; `cargo clean`
  or `cargo sweep` periodically.
