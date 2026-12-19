# Workflow: Pre-tag / pre-release

Never tag, publish or deploy without an explicit request. "It compiles" is not a release.

Checklist (record the result of each):
1. Working tree clean, or intentional changes documented.
2. On the right branch, up to date with remote.
3. `node <standards>/scripts/standards.mjs check .` — standards imports resolve, no drift
   surprises.
4. `node <standards>/scripts/standards.mjs gate . --run` — format, lint, typecheck, tests,
   build all pass. Any SKIPPED gate is justified in the release notes.
5. Dependency/security audit for the stack (npm/pnpm audit, cargo audit, pip-audit,
   `dotnet list package --vulnerable`, `mvn dependency-check`, image scan) — whichever exists.
6. DB migrations: run from zero and from the previous release's schema on a copy; rollback
   or forward-fix plan written.
7. Config: new env vars/config keys documented in `.env.example`/README; defaults safe.
8. No secrets: scan the diff since the last tag (`git diff <last-tag>..HEAD`) for keys,
   tokens, passwords, `.env` files.
9. No open P0/P1 defects for this release.
10. Performance: compare key numbers (startup, bundle/binary/image size, main query times)
    with the last release; explain regressions.
11. Docs updated: README, CLAUDE.md, API docs.
12. CHANGELOG entry (Added/Changed/Fixed/Removed/Security), user-facing language.
13. Version consistent everywhere it appears (package.json, Cargo.toml, tauri.conf.json,
    pom/gradle, csproj, pubspec, app constants).
14. Rollback plan: previous artifact available, DB compatibility for rollback known.
15. Then, only on request: tag `vX.Y.Z` (SemVer), push tag, publish/deploy, smoke test.
