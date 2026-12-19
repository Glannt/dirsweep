# Workflow: Refactor

Behavior must not change. A refactor and a feature/fix never share one commit.

1. **State the benefit**: what concrete problem (coupling, duplication, testability, cycle)
   it removes. "Cleaner" alone is not enough.
2. **Bracket with tests**: make sure tests cover the behavior first; add characterization
   tests if missing. Run them green before starting.
3. **Small steps**: move/rename/extract one thing at a time, tests green after each step.
4. **Keep contracts**: public API, schemas, file formats, IPC, config keys unchanged (or
   deprecated with a shim + plan).
5. **Verify**: full gates; compare outputs/snapshots before vs after where possible.
6. **Update** structure docs (CLAUDE.md, DEPENDENCY_MAP) in the same change.
