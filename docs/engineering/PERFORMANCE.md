# Performance baseline

Measured on Windows 11, release build, GUI window 1200×760, nothing clicked.
- "Early" = sampled 8–18 s after launch; it catches work done at startup.
- "Settled" = sampled 75–85 s after launch.
- Working set and private bytes come from `Process.WorkingSet64` / `PrivateMemorySize64`.
- CPU is the process CPU time over the 10 s window, divided by the number of logical cores.
- Floor = `cargo run --release -p dirsweep-gui --example floor`: an empty eframe window built
  with the same features.

| Date | Build | exe | Early: WS / private / CPU | Settled: WS / private / CPU |
|---|---|---|---|---|
| 2026-12-19 | main, eframe default (wgpu) | 15.7 MB | 281 / 511 MB / 8.4% | 279 / 517 MB / 0.07% |
| 2026-12-19 | glow renderer | 10.1 MB | not measured | 163 / 149 MB / 0% |
| 2026-12-19 | glow + System tab measures on first open | 10.1 MB | 140 / 138 MB / 0.01% | 150 / 146 MB / 0% |
| 2026-12-19 | floor (empty eframe + glow) | 6.3 MB | 153 / 145 MB / 0% | not measured |

Reading:
- dirsweep is at the floor of eframe + glow, about 145 MB private on this machine, most of it
  the OpenGL driver. Lowering RAM further means changing the UI stack (for example the Slint
  software renderer). That is worth trying only with a measured floor for that stack.
- Budget: settled private memory at most floor + 30 MB, idle CPU 0%, no disk I/O at launch.

Scan speed (from docs/plan.md): `D:\WorkSpace` 625 candidates, about 0.56 s without sizes,
about 26.6 s with sizes.
