# Profile: Desktop — Rust egui / eframe

Read with `desktop/common.md` and `lang/rust.md`.

- Window state: enable eframe feature `persistence`; `NativeOptions { persist_window: true,
  .. }`; stable app id in `run_native`; `.with_inner_size(..)` and `centered: true` for
  first launch.
- Renderer: eframe's default features pull in `wgpu`. For forms, tables and tool UIs, use
  `default-features = false` and `features = ["glow", "persistence", "default_fonts",
  "accesskit"]`, plus `"clipboard"` and `"links"` if used. Measured on dirsweep (release,
  Windows): idle private RAM 517 -> 149 MB, exe 15.7 -> 10.1 MB. Use wgpu only for custom
  GPU rendering, and only with numbers that justify it.
- Nothing heavy in the `App` constructor or on the first frame: a tab or view loads its
  data the first time it is opened.
- Immediate mode: `update()` runs every frame. Keep it cheap: no I/O, no allocation-heavy
  work, no blocking. Precompute view models when data changes, not per frame.
- Background work on threads (`std::thread`/rayon/tokio runtime) sending results through a
  channel; call `ctx.request_repaint()` when results arrive. Do not repaint continuously
  when idle (idle CPU should be ~0%).
- App state split: persistent settings (serde, saved via eframe storage), domain data, and
  transient UI state. Do not persist large data in eframe storage.
- Large lists: `ScrollArea::show_rows` / `egui_extras::TableBuilder` with row virtualization.
- Textures: load once, keep `TextureHandle`, free when not needed.
