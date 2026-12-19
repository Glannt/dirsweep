# Workflow: Implement a feature

1. **Understand**: restate the requirement and acceptance criteria. Unclear business rule:
   ask, do not invent.
2. **Locate**: find where similar features live; reuse the existing pattern, components,
   services, error types. Check the project CLAUDE.md for extension points (registry,
   adapter, provider) and plug in there instead of editing core modules.
3. **Contracts**: list API/DB/IPC/config changes. Breaking change -> stop and propose a
   versioned or expand/contract plan.
4. **Plan**: smallest set of changes by layer (domain -> application -> infrastructure ->
   transport/UI). Write it down for anything over a few files.
5. **Test first where practical**: a failing test for each new business rule.
6. **Implement**: follow the matched profiles. Async UI states, input validation, timeouts,
   bounded resources, no secrets.
7. **Verify**: run gates (`standards.mjs gate . --run` or the project's commands) and the
   feature manually/E2E when it has UI. Report what ran and what did not.
8. **Docs**: update CLAUDE.md/README/ADR/CHANGELOG if behavior, commands or contracts changed.
