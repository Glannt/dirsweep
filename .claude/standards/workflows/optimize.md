# Workflow: Optimize performance / resources

1. **Define the target**: which metric (latency p95, startup, RAM, CPU, bundle/binary size,
   query time, build time) and the goal number.
2. **Measure a baseline** under realistic data with a repeatable command (benchmark,
   profiler, `EXPLAIN ANALYZE`, build stats). Record command + numbers.
3. **Profile** to find the actual hot spot. Do not optimize unmeasured code.
4. **Change one thing**, re-measure with the same command. Keep it only if the gain is real
   and correctness, data integrity and security are unchanged.
5. **Guard**: add a regression check where cheap (query-count assertion, size budget,
   benchmark threshold in CI).
6. **Record** before/after numbers in `docs/engineering/PERFORMANCE.md`.
