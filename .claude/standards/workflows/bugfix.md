# Workflow: Fix a bug

1. **Reproduce**: exact steps, input, environment, expected vs actual. No repro -> gather
   logs/evidence first; do not guess-fix.
2. **Write a failing test** that reproduces it (unit if possible, integration if needed).
3. **Find the root cause**: trace data from input to failure. Ask "why" until reaching the
   real defect, not the place the symptom shows.
4. **Find every caller/sibling**: grep all users of the faulty function and similar code
   paths with the same flaw. Fix once in the shared place.
5. **Fix minimally**: no refactor bundled in. Keep existing error handling and validation.
6. **Verify**: new test passes, full suite passes, original repro steps pass.
7. **Record**: if it is a class of mistake likely to recur, add it to the project
   CLAUDE.md "Common mistakes" (symptom / root cause / fix / verify).
