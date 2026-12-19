# Workflow: Project engineering audit

Goal: understand the whole project, find real problems, and write the project's
engineering constitution. Audit only: no refactors, no business-logic changes, no schema or
public API changes, no new runtime dependencies, no tags/releases.

## 0. Standards first
1. `node <standards>/scripts/standards.mjs detect .` — see which profiles match and why.
2. If `.claude/standards/manifest.json` is missing or stale: propose `apply` to the user,
   listing the profiles it would bring in. Bring in only what matches (or what the user
   picks with `--only`).
3. Read existing `CLAUDE.md`, `AGENTS.md`, README, `docs/` before writing anything. Never
   overwrite them without reviewing; extend instead.

## 1. Discovery (whole repo, not only `src/`)
Inspect: root, sources, modules, shared libs, config, build scripts, manifests + lockfiles,
DB schemas/migrations, API definitions, tests, CI workflows, Dockerfiles, infra, env files
(names only, never print secret values), docs, generated files, temp/cache/build dirs.
Identify: stack, entry points, main execution flows, module dependencies, external
integrations, DB architecture, state management, background jobs, file pipelines, build
and deploy process. Do not trust the folder structure: follow imports and calls.

## 2. Architecture
Per module: responsibility, dependencies, public interface, extension points, coupling,
tests. Look for: cycles, god objects/services, fat controllers/components, duplicated
rules, cross-layer imports, shared mutable state, hidden infrastructure in domain code,
abstractions with one implementation and no plan for a second.

## 3. Stack-specific review
Apply the matched profiles in `.claude/standards/profiles/`.

## 4. Resources (measure, do not guess)
Record baselines where possible: build time, test time, binary/bundle/image size, startup
time, idle RAM/CPU, heavy queries. Look for unbounded collections/queues/caches/
concurrency, blocking calls on UI/request threads, polling, large files loaded whole,
missing timeouts, log/temp/cache growth.

## 5. Security and reliability
AuthN/AuthZ, input validation, output encoding, secrets in repo/history (`git log -p -S`
on suspicious names), dependency vulnerabilities (`npm audit`, `cargo audit`,
`pip-audit`, `dotnet list package --vulnerable` — what is installed), uploads, path
traversal, injection (SQL/command), XSS, CSRF, SSRF, unsafe deserialization, sensitive
logging, permission boundaries.

## 6. Tests and gates
`node <standards>/scripts/standards.mjs gate . --run` and the project's own test commands.
Map critical business rules to tests; list the ones without tests.

## 7. Extensibility
Only propose a registry/plugin/adapter/strategy/feature flag when a concrete second
implementation or integration exists or is planned. For each: problem, interface,
lifecycle, dependencies, failure behavior, tests, migration path.

## 8. Output
Write or update (only what the project needs, no duplicates of existing docs):
- `CLAUDE.md` — overview, structure + dependency direction, commands, non-negotiable
  project rules, workflow, common mistakes (symptom / root cause / danger / fix /
  verify), troubleshooting, release checklist with exact commands, known debt, prohibited
  practices. Keep the standards import block (managed by `apply`).
- `docs/architecture/OVERVIEW.md`, `DEPENDENCY_MAP.md`, `DECISIONS.md` (ADRs)
- `docs/engineering/PERFORMANCE.md`, `SECURITY.md`, `TESTING.md`, `RELEASE.md`,
  `TECHNICAL_DEBT.md`
Small projects: fold these into CLAUDE.md sections instead of separate files.

## 9. Report to the user
1. Overview 2. Actual architecture 3. Critical problems 4. Security issues 5. CPU/RAM/disk
bottlenecks 6. Testing gaps 7. Recurring mistakes 8. Recommended improvements 9. Debt
10. Files created/updated 11. Commands actually run + results 12. What could not be
verified. Classify findings: P0 critical (data loss, breach, severe correctness),
P1 high, P2 medium, P3 low. Code changes for P0/P1 go in a separate proposed plan.
