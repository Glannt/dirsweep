# dirsweep — Kế hoạch triển khai

Spec: [spec.md](spec.md). Mỗi task: viết test trước → cài đặt → `cargo test` xanh → commit (Conventional Commits).

Bố cục workspace:

```
crates/core  lib dirsweep_core   preset, safety, manifest, gitinfo, scan, size, report, delete, system, leftovers
crates/cli   bin dirsweep        clap, exit code
crates/gui   bin dirsweep-gui    eframe/egui
```

Test cần thư mục tạm thì tạo dưới `CARGO_TARGET_TMPDIR`, không dùng `%TEMP%`, vì `%TEMP%` nằm trong `AppData` (thành phần bị cấm).

## Task 1 — Khung workspace
- [x] Tạo `Cargo.toml` workspace, 3 crate, `.gitignore`, `git init`.
- [x] Profile release: `lto`, `strip`, `codegen-units = 1`.

## Task 2 — preset.rs
- [x] Test: Safe không cần manifest; `*.egg-info`, `cmake-build-*` khớp; không phân biệt hoa thường; veto; thành phần bị cấm; unity tắt mặc định; `target` khớp cả rust lẫn java (gộp manifest).
- [x] Cài đặt `Preset`, `Tier`, `Manifest`, `RULES`, `match_name`, `presets_from_csv`, `is_veto`, `is_denied_component`.

## Task 3 — safety.rs + scan.rs (walker, prune)
- [x] Test: tìm và prune `node_modules` lồng; không vào `.git`; `max_depth`; junction ra ngoài root bị bỏ; root có `AppData` bị từ chối; include/exclude.
- [x] Cài đặt `PathGuard`, `scan()` (song song, gửi `Event::Found`, hủy được).

## Task 4 — manifest.rs + gitinfo.rs
- [x] Test: `dist` cần `package.json`; `bin` cần `.csproj`; `target` cần `Cargo.toml`; `env` cần `pyvenv.cfg`; không tìm manifest ngoài root; `build` được track → `Tracked`; `build` bị ignore → `WHY=.gitignore`; idle theo `.git/logs/HEAD`; idle không có git theo file nguồn mới nhất.
- [x] Cài đặt, nối vào scan.

## Task 5 — size.rs
- [x] Test: chỉ đếm cây con; bỏ qua symlink bên trong; hardlink không tính vào `freed` và chỉ đếm 1 lần; `--no-size` để 0.
- [x] Cài đặt `measure()`, đo song song trong scan.

## Task 6 — report.rs
- [x] Test: sắp theo `freed` giảm dần, có dòng TOTAL; cột WHY; JSON đọc lại được; lọc min_size, older_than.
- [x] Cài đặt `build`, `render_table`, `render_json`, `fmt_bytes`, `fmt_age`.

## Task 7 — delete.rs + log
- [x] Test: chỉ xóa candidate; candidate lồng nhau chỉ xóa 1 lần; file readonly; file bị khóa → báo lỗi, không panic; từ chối path ngoài root; path > 260 ký tự; mỗi lần xóa ghi 1 dòng log; mặc định vào Thùng rác; `Permanent` xóa hẳn; hủy giữa chừng.
- [x] Cài đặt `delete_all` (rayon pool theo `jobs`, retry 3×80 ms).

## Task 8 — CLI
- [x] Test (`assert_cmd`): `--help`; path không tồn tại → 2; `scan` không xóa; `clean` không có `--yes` không xóa; `clean --yes` xóa → 0; không có gì → 3; `--json` có output parse được và stderr rỗng.
- [x] Cài đặt `crates/cli`.

## Task 9 — system.rs
- [x] Test: mọi path nằm dưới các gốc env; dọn temp giữ file mới, xóa file cũ; file bị khóa được bỏ qua; thiếu tool thì `tool_available=false`; gợi ý rustup giữ default và bản được pin; junction trong allowlist không bị theo.
- [x] Cài đặt `items`, `measure_items`, `run`, `rustup_suggestions`, `which`.

## Task 10 — leftovers.rs
- [x] Test: khớp tên app → không gắn cờ; thư mục mới dùng gần đây → không gắn cờ; cũ và không khớp → gắn cờ; biến thể hoa/thường/khoảng trắng → nghi trùng; thư mục Microsoft bị bỏ qua.
- [x] Cài đặt `installed_apps` (winreg), `find`, `normalize`.

## Task 11 — GUI
- [x] `app.rs` (3 tab, font Segoe UI), `project_tab.rs`, `system_tab.rs`, `leftovers_tab.rs`; worker threads + mpsc; Hủy; hộp xác nhận; thoát app khi đang xóa thì chờ thread worker xong.
- [x] Kiểm tay: quét `D:\WorkSpace`, UI không đứng, Hủy hoạt động.

## Task 12 — README, bench, kiểm chứng thật
- [x] README: build, preset, cảnh báo, exit code, cách khôi phục, vị trí log.
- [x] `scripts/bench.ps1`; đo `scan D:\WorkSpace --no-size` (mục tiêu < 5 s, baseline 83,1 s).
- [x] Dry-run thật trên `D:\WorkSpace`: không path bị cấm, mọi dòng Risky có WHY.
- [x] Xóa thật trên bản copy của một project nhỏ.

## Trạng thái (2026-12-14)

Đã làm xong Task 1–12. Có 76 test (`cargo test`).

- Task 11: mới kiểm tay phần GUI hiển thị đúng (3 tab, font tiếng Việt). **Chưa** click thử luồng Quét/Xóa trong GUI. Luồng này dùng chung core với CLI, và CLI đã chạy thật trên `D:\WorkSpace`.
- Task 12: `scan --no-size` 0,56 s (mục tiêu < 5 s). Dry-run thật: 625 thư mục, 132 GB, 0 dòng Risky thiếu WHY, 0 path bị cấm. Đã xóa thật trên bản copy của DevCleaner, `npm install` khôi phục được.
- Phát sinh khi chạy thật, đã sửa:
  - `.gitignore` chỉ bảo lãnh khi có mẫu khớp chính thư mục, không tính việc thư mục cha bị ignore.
  - Cờ "nghi trùng" ở tab App sót lại chỉ gắn khi thư mục bỏ không ≥ 30 ngày.
  - `Package Cache` và `wsl` được đưa vào danh sách bỏ qua.
- Thêm lệnh CLI chỉ đọc `system` và `leftovers`.
