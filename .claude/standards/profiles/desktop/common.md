# Profile: Desktop — common rules (included by every desktop profile)

## Window state (mandatory)
- First launch: sensible default size, centered on the primary monitor.
- On close: save width, height, position and maximized flag.
- Next launch: restore it (maximized if it was).
- If the saved position is off-screen (monitor removed, resolution changed): fall back to
  centered. Clamp size to the monitor; enforce a minimum size.
- Use the framework's persistence: eframe `persist_window`, `tauri-plugin-window-state`,
  `electron-window-state` (or `getBounds()` + `isMaximized()`).
- State lives in the per-user config dir (`%APPDATA%\<app>`), never next to the exe.

## Process and threads
- The UI thread only renders and handles input. File scans, network, DB, compression,
  hashing run on workers and report back by message/event. Never block the UI thread.
- Background work is cancellable and shows progress; closing the app stops it cleanly.
- Single-instance behavior decided and implemented deliberately (focus existing window).
- No heavy work at startup (scans, disk measuring, network refresh): run it when the user
  opens the view that needs it, or when they click.
- A long operation ends in an explicit state: complete, stopped (partial results) or failed.
  The UI never shows partial results as complete, and never shows results from an old
  configuration as current.

## Files and data
- User data, settings, logs, caches in per-user dirs, separated: config / data / cache /
  logs. Cache is deletable without losing anything.
- Writes of settings/data are atomic: write temp file in same dir, fsync, rename.
- Destructive file operations (delete, move, overwrite) go to the recycle bin/trash when
  possible, require confirmation, and are logged.
- Paths from the user are canonicalized; never follow symlinks/junctions blindly when
  deleting recursively.

## Updates and release
- Signed binaries/installers where the platform expects it (Windows SmartScreen,
  macOS notarization).
- Auto-update verifies signatures; user data format is migrated forward, never lost.
- Logs rotate (size cap + max files).

## Measure
- Track: cold start time, idle RAM, idle CPU (should be ~0%), installer/binary size.
  Measure the release build twice: in the first ~10 s after launch (this catches startup
  work), and again after it settles (~60 s). Report working set and private bytes.
- Before choosing or switching a UI framework, measure the idle RAM floor of an empty app in
  each candidate. Rewrite only when the current app is well above its framework's floor
  after startup work is removed.
  Record baseline numbers in `docs/engineering/PERFORMANCE.md` and compare per release.
