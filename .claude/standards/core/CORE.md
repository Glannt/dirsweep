# Engineering Core (applies to every project)

Source: `engineering-standards` repo. Project rules in the project's own CLAUDE.md
win over this file when they conflict; record the reason there.

## 1. Before changing anything

- Read the code a change touches, plus its callers, tests and config. Never infer a
  module's purpose from its file name.
- Find the project's existing pattern (helper, service, component, error type) and
  reuse it. Never add a second abstraction for the same job.
- List what the change can break: public API, DB schema, file formats, CLI flags,
  IPC messages, stored settings. Those are contracts.

## 2. Architecture

- Dependencies point inward: UI / transport -> application (use cases) -> domain.
  Infrastructure (DB, HTTP clients, file system, queues) implements interfaces that
  the application layer owns. Domain code imports no framework, DB or HTTP code.
- No circular dependencies between modules or packages.
- No hidden global mutable state. Pass dependencies in (constructor / parameter).
- One module, one responsibility. A file over ~400 lines or a function over ~60
  lines is a signal to check, not an automatic split.
- Extension points are explicit: a registry, interface or strategy that a new
  provider/operation plugs into without editing unrelated modules. Add one only
  when a second implementation exists or is planned and documented. No speculative
  abstraction.
- Capability detection over version/platform checks: ask "does this provider support
  X?" through a declared capability, not `if (name === "foo")`.

## 3. Code quality

- Explicit error types. Errors are handled or propagated, never swallowed. Every
  intentionally ignored error has a one-line comment saying why.
- Validate and parse all external input at the boundary (HTTP, IPC, CLI args, files,
  env, DB rows from other systems) into typed values. Inside, trust the types.
- No unchecked casts (`as any`, `unwrap()` on external data, `!` on nullable input).
- No magic numbers or strings for limits, timeouts, URLs: named constants or config.
- Functions are predictable: no hidden I/O or mutation behind getter-like names.
- One business rule lives in one place. Duplicated rules drift.

## 4. Security (never weaken to make something pass)

- No secrets in code, tests, fixtures, logs, docs or commit history. Use env vars or
  the platform secret store; commit only `.env.example` with placeholder values.
- Parameterized queries only. No string-built SQL/shell commands from input.
- Escape output for its context (HTML, shell, SQL, path).
- File paths from input: canonicalize, then confirm they stay inside the allowed root.
- AuthN at the edge, AuthZ checked per resource in the application layer (not only UI).
- Do not log tokens, passwords, full card numbers, personal data.
- New dependency: state why, check license and maintenance, prefer the standard library.

## 5. Data integrity

- Schema changes go through versioned migrations; never edit an applied migration.
- Multi-step writes that must stay consistent run in one transaction.
- Destructive operations (delete, overwrite, migrate) need a backup or undo path and
  are never automatic on user data.
- Keep backward compatibility of stored data, APIs and config unless a migration plan
  is written and approved.

## 6. Resources (measure first, then optimize)

- Bound everything that grows: queues, caches (size + TTL), concurrency, retries,
  request/response sizes, log files (rotation).
- Stream large files/results; paginate lists. Never load an unbounded set into memory.
- Every network/IO call has a timeout. Retries use backoff + jitter + max attempts,
  and only for idempotent operations.
- No polling where an event/notification exists. If polling, document interval.
- Temp files: create in a known dir, delete on success and on failure.
- Long or CPU-heavy work runs off the UI / request thread.
- Performance claims need a before/after number (time, memory, query count).

## 7. Testing

- Every business rule and every bug fix gets a test that fails without the change.
- Test behavior through public interfaces, not private internals.
- Tests are deterministic: no real network, clock or randomness without control.
- Never delete, skip or loosen a test to make it pass without stating why.

## 8. Workflow and honesty

- Report only checks that actually ran, with their result. "Builds" is not "works".
- Small, reviewable changes. No drive-by refactors inside a feature or fix.
- Update docs (CLAUDE.md, README, ADR) in the same change that makes them wrong.
- Never create tags, releases or deployments without an explicit request.
- Workflows: `.claude/standards/workflows/` (audit, feature, bugfix, refactor,
  optimize, release). Read the matching one before starting that kind of task.

## 9. Prohibited

- Committing secrets, `.env`, credentials, private keys, generated build output.
- Silent changes to public API, DB schema, file formats or stored settings.
- Catch-all error handlers that hide failures (`catch {}`, `except: pass`, `_ = err`).
- Unbounded concurrency, queues, caches or retries.
- Business logic in UI components, controllers or DB layer.
- Disabling lint, type checks, tests or security controls to get a green build.
- Copy-pasting a module instead of extracting or reusing it.
- Adding a dependency for something a few lines or the stdlib can do.
