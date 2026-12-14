# dirsweep — Spec

_2026-12-14 · nguồn: `D:\WorkSpace\ideas\y-tuong-dirsweep-don-build-node-modules.md` (bản cập nhật 2026-12-14)_

## 1. Mục đích

App Windows viết bằng Rust, gồm GUI egui và CLI. Dùng để giải phóng ổ đĩa:

1. **Project** — tìm thư mục build/dependency (`node_modules`, `target`, `dist`, `__pycache__`, …) trong các root người dùng chọn, cho biết project đó đã bỏ không bao lâu và xóa đi giải phóng được bao nhiêu thật.
2. **Hệ thống** — đo và dọn temp + cache toàn cục của dev tool, chỉ trong allowlist cố định, ưu tiên gọi lệnh chính thức của tool.
3. **App sót lại** — gắn cờ thư mục trong AppData không khớp phần mềm nào đã cài. Chỉ gắn cờ, không xóa.

## 2. Bất biến an toàn

- Mặc định không xóa gì. CLI chỉ xóa với `clean --yes`. GUI chỉ xóa sau hộp xác nhận.
- Xóa mặc định vào **Thùng rác**. Xóa vĩnh viễn chỉ khi chọn `--permanent` hoặc tùy chọn tương ứng trong GUI. Riêng file cũ trong `%TEMP%` thì xóa vĩnh viễn (đưa temp vào Thùng rác không giải phóng được gì).
- Mọi đường dẫn được canonicalize lại ngay trước khi xóa. Đường dẫn phải nằm trong root và không chứa thành phần bị cấm.
- Không theo symlink/junction, cả khi quét lẫn khi đo.
- Root có thành phần bị cấm (`Windows`, `Program Files`, `AppData`, …) bị từ chối (exit 2).
- Thư mục `Risky` nằm trong git repo mà **được git track** thì không bao giờ xóa.
- Tab App sót lại không có đường code nào dẫn tới hàm xóa.

## 3. Luật nhận diện (Project)

- So tên thư mục, không phân biệt hoa thường. Hỗ trợ `*` ở đầu hoặc cuối mẫu (`*.egg-info`, `cmake-build-*`).
- `Safe`: tên không thể là mã nguồn viết tay, khớp tên là đủ.
- `Risky`: phải có bảo lãnh, kiểm theo thứ tự:
  1. Thư mục nằm trong git repo và có `.gitignore` chứa mẫu khớp **chính thư mục đó** → `WHY = .gitignore`. Thư mục cha bị ignore không tính, vì như vậy mọi `build/` viết tay bên trong một thư mục bị ignore đều được bảo lãnh.
  2. Thư mục nằm trong git repo, không bị ignore, có file được track → `Skipped(Tracked)`.
  3. Có manifest đúng hệ sinh thái ở tổ tiên gần nhất (tối đa 8 cấp, không vượt root) → `WHY = <đường dẫn manifest>`.
  4. Không có gì → `Skipped(NoManifest)`, vẫn đi tiếp vào trong thư mục đó.
- `.venv`, `venv`, `env`: bắt buộc có `pyvenv.cfg` bên trong.
- Gặp thư mục khớp thì dừng đệ quy (prune). Không vào `.git`.
- Veto (không bao giờ là candidate, prune): `.vercel .expo .idea .vscode .git .github .gitlab .svn .hg`.
- Thành phần bị cấm (prune): `windows`, `program files`, `program files (x86)`, `programdata`, `appdata`, `$recycle.bin`, `system volume information`, `.pnpm-store`, `.npm`, `.cargo`, `.rustup`, `.m2`, `.gradle` (riêng thư mục home), `.nuget`, `.bun`, `.docker`.
  - `.gradle` trong project là candidate của preset `java`. Chỉ cấm `.gradle` nằm ngay trong thư mục home của user.

Bảng preset như §5.2 của file ý tưởng, kèm các điều chỉnh sau:

| Preset | Thay đổi | Lý do |
|---|---|---|
| `unity` | `Library Temp Logs obj` chuyển sang Risky, cần thư mục `ProjectSettings` cạnh nó | tên quá chung |
| `unreal` | `Binaries Intermediate DerivedDataCache` chuyển sang Risky, cần `*.uproject`; **bỏ `Saved`** | `Saved` chứa config và autosave |

## 4. Số liệu mỗi candidate

| Trường | Định nghĩa |
|---|---|
| `bytes` | tổng logical size của file bên trong (không theo link) |
| `freed` | phần giải phóng thật: trừ file có số hardlink > 1 và file cloud placeholder (OneDrive) |
| `files` | số file |
| `idle` | `now − hoạt động cuối của project`. Hoạt động cuối lấy theo thứ tự: mtime `.git/logs/HEAD` của repo chứa project (repo chưa có commit thì không tính), nếu không có thì mtime mới nhất của file nguồn (bỏ qua thư mục candidate/veto, tối đa 2.000 file) |
| `why` | `.gitignore`, đường dẫn manifest, hoặc trống (Safe) |
| `notes` | `hardlink`, `cloud` |

Chỉ đếm hardlink (phải mở file) khi candidate là `node_modules` có `.pnpm` bên trong, hoặc có `bun.lock`/`bun.lockb` bên cạnh.

## 5. CLI

```
dirsweep scan  <path…> [--preset js,py] [--include G]… [--exclude G]… [--min-size 100MB]
                       [--older-than 30d] [--max-depth N] [--jobs N] [--no-size] [--json]
dirsweep clean <path…> [cùng cờ] [--yes] [--permanent]
```

- `--min-size` lọc theo `freed`. `--older-than` lọc theo `idle` (candidate không có `idle` bị loại khi bật lọc).
- Exit: `0` xong · `1` có lỗi một phần · `2` lỗi nghiêm trọng · `3` không tìm thấy gì.
- Log xóa: `%LOCALAPPDATA%\dirsweep\deleted-<ts>.log`, mỗi dòng gồm thời điểm, mode, size, path.

## 6. GUI

Như §5.6–5.8 của file ý tưởng: 3 tab; worker thread gửi sự kiện qua `std::sync::mpsc`; nút Hủy; không tick sẵn dòng `idle < 30d` hoặc dòng có `hardlink`; hộp xác nhận liệt kê 5 path lớn nhất; nút xác nhận không nhận phím Enter.

## 7. Lệch so với file ý tưởng (cố ý)

| Ý tưởng | Spec | Lý do |
|---|---|---|
| `jwalk` | walker tự viết bằng `std::fs::read_dir` + `rayon::scope` | prune theo từng entry đơn giản hơn, bớt một dependency |
| `comfy-table`, `humansize`, `indicatif` | tự format bảng / size; CLI in số thư mục đã duyệt ra stderr | vài chục dòng code, bớt 3 dependency |
| `crossbeam-channel` | `std::sync::mpsc` | std là đủ |
| `--follow-links` | bỏ | junction trỏ ngược lên tổ tiên gây vòng lặp; không có nhu cầu thật |
| cache `last-scan.json` | để v2 | không cần cho chức năng chính |
| Unity/Unreal Safe | Risky + bảo lãnh | xem §3 |
| `--min-size` lọc theo `bytes` | lọc theo `freed` | thứ người dùng quan tâm là dung lượng giải phóng thật |
