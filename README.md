# dirsweep

Dọn ổ đĩa cho máy dev Windows. Tìm thư mục build/dependency (`node_modules`, `target`, `.next`, `dist`, `__pycache__`, …) ở các project bỏ không lâu ngày, cùng temp và cache toàn cục của dev tool. Có GUI (egui) và CLI.

- **Project:** quét các thư mục bạn chọn, hiển thị dung lượng giải phóng **thật** (đã trừ hardlink của pnpm/bun và file OneDrive) và thời gian project bị bỏ không (theo commit git cuối).
- **Hệ thống:** `%TEMP%`, npm/pnpm/yarn/pip/uv/bun cache, Cargo registry, NuGet, Gradle, Maven, Playwright bản cũ, Docker, crash dump. Có lệnh dọn chính thức thì chạy lệnh đó.
- **App sót lại:** gắn cờ thư mục trong AppData không khớp phần mềm nào đã cài. **Chỉ gắn cờ, không xóa.**

Spec: [docs/spec.md](docs/spec.md) · Kế hoạch: [docs/plan.md](docs/plan.md)

## Build

Cần Rust 1.85+ (edition 2024), target `x86_64-pc-windows-msvc`.

```powershell
cargo build --release
.\target\release\dirsweep-gui.exe
```

```powershell
.\target\release\dirsweep.exe scan D:\WorkSpace --min-size 100MB --older-than 30d
```

Không cần cài runtime. Có thể copy riêng từng file `.exe` sang máy khác.

## CLI

```
dirsweep scan  <path…> [--preset js,py] [--include G]… [--exclude G]… [--min-size 100MB]
                       [--older-than 30d] [--max-depth N] [--jobs N] [--no-size] [--json]
dirsweep clean <path…> [cùng cờ] [--yes] [--permanent]
dirsweep system        # liệt kê temp/cache, dung lượng, lệnh sẽ chạy (chỉ đọc)
dirsweep leftovers     # liệt kê thư mục AppData nghi sót lại (chỉ đọc)
```

- `clean` không có `--yes` chỉ chạy thử, không xóa gì.
- Mặc định xóa vào **Thùng rác**. Thêm `--permanent` để xóa vĩnh viễn. Thư mục lớn hơn dung lượng Thùng rác cho phép sẽ báo lỗi và **được giữ nguyên**, không bị xóa vĩnh viễn.
- Mã thoát: `0` xong · `1` có lỗi một phần · `2` lỗi nghiêm trọng (path không tồn tại, path được bảo vệ) · `3` không tìm thấy gì.
- Mỗi thư mục xóa xong được ghi một dòng vào log: `%LOCALAPPDATA%\dirsweep\deleted-<thời điểm>.log`.

## Luật nhận diện

| Loại | Ví dụ | Điều kiện |
|---|---|---|
| Safe | `node_modules`, `.next`, `__pycache__`, `.dart_tool`, `*.egg-info` | khớp tên là đủ |
| Risky | `dist`, `build`, `out`, `target`, `bin`, `obj`, `vendor`, `.venv` | cần bảo lãnh, xem dưới |

Một thư mục Risky chỉ được nhận khi:

1. có một `.gitignore` chứa mẫu khớp **chính thư mục đó**; hoặc
2. không bị git track, **và** có manifest đúng hệ sinh thái ở tổ tiên trong vòng 8 cấp (`package.json`, `Cargo.toml`, `*.csproj`, `pom.xml`, `go.mod`, …). Riêng `.venv`/`venv`/`env` phải có `pyvenv.cfg` bên trong.

Thư mục **được git track thì không bao giờ xóa.** Không bao giờ đi theo symlink/junction. Không bao giờ vào `.git`, `.vscode`, `.idea`, `AppData`, `Program Files`, `Windows`, `.pnpm-store`, `.cargo`, `.rustup`, …

Preset `unity` và `unreal` tắt mặc định (bật bằng `--preset`).

### Cảnh báo

- Ngoài git repo, một `build/` viết tay nằm trong project có `package.json` **vẫn bị coi là build output**. Hãy soát cột WHY trước khi xóa.
- `node_modules` của pnpm/bun là hardlink trỏ vào store chung: xóa đi gần như không giải phóng được gì. GUI không tick sẵn những dòng này.
- Dọn ở tab Hệ thống là xóa vĩnh viễn.

## Khôi phục sau khi xóa

| Đã xóa | Lệnh |
|---|---|
| `node_modules` | `npm install` / `pnpm install` / `yarn` / `bun install` |
| `target` | `cargo build` |
| `bin`, `obj` | `dotnet restore` / `dotnet build` |
| `.venv` | `python -m venv .venv` rồi `pip install -r requirements.txt` (hoặc `uv sync`) |
| `build`, `.gradle` (Java) | `./gradlew build` / `mvn package` |
| `.next`, `dist`, `.dart_tool` | chạy lại lệnh build của project |

## Hiệu năng (D:\WorkSpace, 2026-12-14)

| | Thời gian |
|---|---|
| PowerShell, chỉ liệt kê `node_modules` | 83,1 s |
| `dirsweep scan --no-size` (trung vị 3 lần, `scripts/bench.ps1`) | **0,56–0,81 s** |
| `dirsweep scan` (có đo size, 625 thư mục, 133,9 GB) | 26,6 s |

`dirsweep.exe` 2,3 MB · `dirsweep-gui.exe` 14,7 MB.

## Test

```powershell
cargo test
```

Test chạy trong `target\tmp`. Không dùng `%TEMP%` vì nó nằm trong `AppData`, thuộc vùng được bảo vệ. Có 1 test chuyển thư mục vào Thùng rác thật, sau đó tự xóa mục đó khỏi Thùng rác.
