# Đánh giá kiến trúc: dirsweep so với Czkawka/Krokiet

- Ngày: 2026-12-19
- Nhánh: `refactor/arch-mvp`. `main` giữ nguyên, không bị ghi đè.
- Nguồn so sánh: spec Czkawka/Krokiet v1.0.0 (16 tool, core Rust + UI Slint). Spec này dựng từ
  tài liệu công khai, chưa đối chiếu với mã nguồn.
- Mục tiêu dirsweep không đổi: **quét thư mục build/dependency (target, node_modules, ...) và xóa
  an toàn**. Mọi thứ khác là phụ.

## 1. Số đo nền (bản release, Windows, cửa sổ 1200×760, sau khi xong việc nền)

| Bản build | exe | Working set | Private | CPU khi rảnh |
|---|---|---|---|---|
| main (eframe mặc định = wgpu) | 15.7 MB | 279 MB | 517 MB | 0.07% |
| nhánh này (glow, `default-features = false`) | 10.1 MB | 163 MB | 149 MB | 0% |
| main, 8–18 s đầu sau khi mở | | 281 MB | 511 MB | **8.4%** |

Hai phát hiện:
1. wgpu chiếm khoảng 370 MB RAM private và 5.6 MB exe. App dạng bảng/danh sách không cần
   wgpu. **Đã đổi sang glow ở nhánh này** và đã kiểm tra hiển thị.
2. Tab Hệ thống đo dung lượng cache (khoảng 28 GB file) **mỗi lần mở app**, kể cả khi không
   mở tab đó. Đó là nguồn của 8.4% CPU và I/O đĩa lúc khởi động.

## 2. So sánh kiến trúc

| Chủ đề | Czkawka | dirsweep | Kết luận |
|---|---|---|---|
| Tách lớp | `czkawka_core` + nhiều frontend (CLI, GTK, Slint) | `core` + `cli` + `gui` | Giống nhau. Giữ nguyên. |
| Hợp đồng chung cho tool | Mỗi tool dùng chung: đường dẫn, loại trừ, tiến độ, cờ dừng | `scan` có cancel và progress. `system`/`leftovers` không có | Học: việc chạy lâu nào cũng có cancel, progress và trạng thái hoàn tất. |
| Vòng đời quét | `Idle → Scanning → ResultsReady`, có trạng thái `Stopped` riêng | Sau khi Hủy vẫn báo "Tìm thấy N thư mục" như đã quét xong | **Lỗi cần sửa** (BR-007): kết quả một phần phải ghi rõ là một phần. |
| Highlight khác checked | Có (BR-002) | Bảng chỉ có checkbox, click hàng không chọn | Đã đúng. Giữ. |
| Bỏ khỏi danh sách mà không xóa | Có (FR-COM-011) | Không có | Học: rẻ và hữu ích khi muốn giữ lại một thư mục. |
| Đảo chọn | Có | Chỉ có chọn tất cả / bỏ chọn | Học, khoảng 5 dòng code. |
| Thùng rác khác xóa vĩnh viễn | Có (BR-009) | Có: tô màu riêng, cảnh báo, kiểm tra sức chứa Thùng rác | Đã tốt hơn spec. |
| Lỗi từng mục | Có (BR-012) | Có: cột Ghi chú và dòng `FAILED-*` trong log | Đã đủ. |
| Loại trừ đường dẫn | Ô nhập trong UI | Core có `exclude` glob, GUI chưa có | Học: thêm 1 ô nhập. |
| Reference path, nhóm, giữ bản gốc | Cốt lõi của tính năng trùng file | Không áp dụng | **Bỏ**: dirsweep không so sánh file. |
| Cache hash/metadata | Có, cache không là nguồn sự thật | Chưa có. Quét không đo size 0.56 s, có đo size khoảng 26 s | Hoãn. mtime của thư mục không phản ánh thay đổi sâu bên trong, nên cache size dễ sai. |
| Disk Usage (F15) | Cây thư mục kèm dung lượng | Không có. Lần trước phải đo ổ D bằng tay | **Học**: trả lời trực tiếp câu "vì sao ổ còn đầy". |
| Big Files (F03) | Có | Không có | Gộp vào Disk Usage, không làm riêng. |
| Xuất kết quả | Text/JSON | CLI có `--json`, GUI không có | Đủ cho MVP: CLI đã xuất được. |
| UI | Slint (Krokiet) | egui | Xem mục 4. |

## 3. Bỏ, dư thừa, không làm

Không làm vì không phục vụ mục tiêu xóa thư mục build và tốn tài nguyên:
- F01 Duplicate, F06 Similar Images, F07 Similar Videos, F08 Music: phải hash hoặc giải mã
  toàn bộ file (CPU và đĩa nặng), kéo theo thư viện ảnh/ffmpeg làm exe phình to.
- F09 Symlink, F10 Broken, F11 Bad Ext, F12 Bad Names, F13 EXIF, F14 Video Optimizer: không
  giải phóng dung lượng đáng kể, lại có thao tác sửa file khó hoàn tác.
- F16 File Search: Windows Search/Everything đã làm tốt.
- F02 Empty Folders, F04 Empty Files, F05 Temp: gần như không lấy lại được dung lượng. Temp đã
  có trong tab Hệ thống.

Dư thừa hoặc nặng trong code hiện tại:
- Renderer wgpu: đã thay bằng glow ở nhánh này.
- Tab Hệ thống tự đo lúc khởi động: chuyển sang đo khi mở tab lần đầu.
- Tab "App sót lại": heuristic dễ báo nhầm, chỉ đọc, không xóa. Giữ code và giữ trong CLI,
  không mở rộng thêm. Tab này đã chỉ chạy khi bấm nút.
- Cần đo thêm: feature `svg` của egui_extras (resvg/usvg/tiny-skia) cho 22 icon. Nếu chiếm
  hơn khoảng 1 MB exe thì rasterize sẵn thành PNG lúc build.

## 4. Chọn UI

| Lựa chọn | RAM khi rảnh (ước lượng hoặc đo) | Chi phí chuyển | Nhận xét |
|---|---|---|---|
| **egui + glow (đang dùng ở nhánh này)** | đo: 149 MB private | 0 | Giữ code UI hiện có, khoảng 1.100 dòng. Chỉ vẽ lại khi có input. |
| Slint, software renderer (như Krokiet) | ước lượng thấp hơn, chưa đo | Viết lại toàn bộ UI bằng `.slint` | Giấy phép GPLv3 hoặc royalty-free có điều kiện. Chỉ đáng làm nếu egui+glow không đạt mục tiêu RAM. |
| Tauri / WebView2 | thường trên 100 MB (WebView2) | Viết lại toàn bộ UI | Nặng hơn, không phù hợp mục tiêu. |
| Win32 native | thấp nhất | Rất cao, chỉ chạy Windows | Không đáng. |
| CLI (đang có) | vài MB | 0 | Đường nhẹ nhất cho người dùng nâng cao. |

**Quyết định:** giữ egui với glow. Ở Giai đoạn 1, đo mức RAM sàn của một app eframe+glow rỗng.
Chỉ cân nhắc Slint khi dirsweep vượt mức sàn đó quá 30 MB, sau khi đã bỏ việc chạy lúc khởi động.

## 5. Các giai đoạn

### Giai đoạn 0: renderer nhẹ (xong trên nhánh này)
- eframe `default-features = false`, features `glow`, `persistence`, `default_fonts`,
  `accesskit`.
- Kết quả: RAM private từ 517 xuống 149 MB, exe từ 15.7 xuống 10.1 MB.

### Giai đoạn 1: MVP gọn, chỉ phục vụ cốt lõi
Trạng thái (2026-12-19): đã làm mục 1, 2 và 5. Mục 3 và 4 bỏ: bỏ chọn một hàng đã đủ để giữ
thư mục đó lại, và ô tìm kiếm đã lọc được danh sách. Số đo nằm trong `docs/engineering/PERFORMANCE.md`.

1. Không làm gì nặng lúc khởi động: tab Hệ thống chỉ đo khi mở lần đầu.
2. Vòng đời quét có trạng thái hoàn tất: `ScanResult` có cờ `stopped`. GUI hiện "Đã dừng, kết
   quả một phần" thay vì "Tìm thấy N". Cờ dừng cũng áp dụng cho đo dung lượng ở tab Hệ thống.
3. Thêm "Bỏ khỏi danh sách" ở menu chuột phải (không xóa trên đĩa) và nút "Đảo chọn".
4. Thêm ô nhập loại trừ (glob) trong GUI, nối vào `ScanOptions.exclude` đã có sẵn.
5. Tạo `docs/engineering/PERFORMANCE.md`: ghi số đo bảng trên và mức sàn eframe+glow.

Tiêu chí xong: CPU khi rảnh 0%, không I/O đĩa lúc mở app, RAM private không vượt mức sàn quá
30 MB, toàn bộ test pass.

### Giai đoạn 2: trả lời "vì sao ổ còn đầy"
Trạng thái (2026-12-19): đã làm cả 2 mục. Tab "Dung lượng ổ" dùng `core::usage`. Mục vhdx tìm
đĩa ảo theo registry `Lxss` và thư mục `disk` nằm cạnh (Docker Desktop).

1. Tab Dung lượng ổ đĩa: chọn ổ hoặc thư mục, liệt kê con trực tiếp theo dung lượng, bấm để đi
   sâu. Mỗi cấp chỉ đo khi người dùng mở, dùng lại `size::measure`, có nút dừng.
   Chỉ đọc, không có nút xóa ở tab này.
2. Thêm mục gợi ý trong tab Hệ thống: file ổ đĩa ảo WSL/Docker (`*.vhdx`) không tự nhỏ lại.
   Dạng `SuggestOnly`, chỉ hiện lệnh compact, không tự chạy.

### Giai đoạn 3: chỉ làm khi có nhu cầu thật
- Cache kết quả quét lần trước, có nhãn "cũ" và luôn quét lại trước khi xóa.
- Xuất CSV/JSON từ GUI.

### Không bao giờ làm (trừ khi mục tiêu sản phẩm thay đổi)
F01, F06–F14, F16, reference path, viết lại sang Slint/Tauri khi chưa có số đo chứng minh cần.
