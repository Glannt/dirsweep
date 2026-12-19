# Profile: Domain — file scanning and cleanup tools

For apps that find files or folders and delete, move or modify them (disk cleaners, build
cache sweepers, duplicate finders). Read with `core/CORE.md` and the app's desktop/lang
profile. Source: dirsweep (implemented and tested) and Czkawka/Krokiet spec review,
2026-12-19.

## Scope discipline
- Write the one core job in the README (example: "delete build/dependency folders safely").
  Judge every feature by how much it serves that job, against its CPU, disk, RAM and binary
  cost.
- Do not copy a bigger product's feature list. Hashing or decoding every file (duplicates,
  similar media) and modifying file content (EXIF, transcode, rename) each need a separate,
  explicit decision.
- A disk usage view that shows where the space went, with lazy drill-down, read-only,
  answers "why is my disk still full" better than adding more cleaners.

## Safety model (deleting)
- Canonicalize every path. A candidate must stay inside its scan root. Never follow symlinks
  or junctions, during the scan or during the delete.
- Keep a deny list of system and package-manager store dirs (Windows, Program Files,
  AppData, `.cargo`, `.rustup`, `.pnpm-store`, `.m2`, `.nuget`, `$Recycle.Bin`, ...). Check
  it again right before each delete, not only at scan time.
- Generic names (`build`, `dist`, `out`, `bin`, `obj`) need proof that they are generated:
  a gitignore rule that matches the dir itself, or a manifest nearby and the dir is not
  git-tracked. Show that proof to the user ("why" column).
- Default action = system trash. Permanent delete is opt-in and visually distinct (color,
  wording, confirm button text).
- Check each item against the trash capacity of its drive before trashing it. On Windows,
  the per-volume `MaxCapacity` setting lives under `HKCU\...\Explorer\BitBucket\Volume\{guid}`.
  An item over capacity fails, or is silently deleted permanently depending on the API.
  Refuse it up front with a clear message and offer permanent delete.
- The confirm dialog shows: count, total size, the largest items, the mode, and items that
  will fail (too big for trash).
- CLI: dry run by default. Deleting needs `--yes`, permanent needs `--permanent`.
- Log every result, success and failure: time, mode, size, path, and error for failures.
  Store the log in the per-user data dir. Never report all-success when some items failed.

## Scan and results
- Long operations (scan, measure, delete) run off the UI thread. Each one has a cancel flag
  and coalesced progress (for example every N dirs), and ends in one of: complete, stopped
  (partial), or failed. Never show partial results as complete.
- Every result row says why it is included: rule or preset, evidence, idle time.
- Size has two numbers: on-disk size, and space actually freed. The freed number excludes
  hardlinked files (pnpm/bun stores, counted once per file id) and cloud placeholders.
- Checking a row (selecting it for the action) is separate from highlighting or opening it.
  Removing a row from the list never touches the disk, and the UI says so.
- A cache is only an optimization: show cached results as stale, and re-check before any
  delete. A directory's mtime does not reflect changes deeper inside, so never key a size
  cache on it alone.

## Tests
- Fixtures live outside paths the guard denies (on Windows, `%TEMP%` is under AppData). Each
  fixture runs `git init` so parent repos' ignore rules do not leak into it.
- Test, at minimum: deny list, junction or symlink not followed, candidate outside its root
  refused, nested candidates deleted once, locked file reported as a failure, failure
  logged, too-big-for-trash refused, cancel deletes nothing.
