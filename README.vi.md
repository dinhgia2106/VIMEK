# VIMEK

[English](README.md) | **Tiếng Việt**

Bộ gõ tiếng Việt cho Windows và macOS, được phát triển bởi [GrazT](https://github.com/dinhgia2106).
VIMEK là một chương trình nhỏ viết bằng Rust, có bảng điều khiển gọn, tự theo giao diện sáng/tối
của hệ thống và chuyển Việt/Anh thuận tiện.

> VIMEK đang ở giai đoạn alpha. Phản hồi và đóng góp luôn được chào đón.

![Giao diện VIMEK](docs/images/dashboard-light.png)

## Tính năng

- Năm kiểu gõ: AI (gõ không dấu, AI gợi ý dấu), Telex + AI, VNI + AI, Telex và VNI; bỏ dấu ở bất kỳ đâu trong từ.
- Kiểm tra chính tả mà không đụng đến chữ tiếng Anh (`windows`, `what` giữ nguyên).
- Đặt dấu kiểu cũ hoặc mới (`hòa` / `hoà`), Quick Telex, phụ âm đầu và cuối nhanh, tự viết hoa
  đầu câu.
- Unicode, Unicode tổ hợp, CP1258, TCVN3 (ABC) và VNI Windows; chuyển mã văn bản, kể cả VIQR,
  đổi hoa thường và bỏ dấu, kèm phím tắt chuyển mã clipboard.
- Gõ tắt (nhập/xuất tệp), nhớ chế độ theo ứng dụng và danh sách ứng dụng luôn gõ tiếng Anh.
- Chế độ game, bật sẵn cho các game phổ biến và cho game bạn tự thêm: game nhận đúng phím chữ bạn bấm (W/A/S/D di chuyển bình thường), VIMEK sửa chữ
  ngay sau đó nên chat trong game vẫn gõ tiếng Việt (`w` → `ư`).
- Chuyển Việt/Anh bằng **Ctrl+Alt** (Windows) / **Control+Option** (macOS), **Ctrl+Shift** hoặc phím tự chọn, hay bấm biểu tượng V/E.
- Gợi ý dấu bằng AI cho chữ gõ liền không dấu, không cách (`xinchao` → `xin chào`), chạy ngay
  trong VIMEK trên máy bạn (Windows x64 và macOS Apple Silicon).
- Tuỳ chọn tích hợp IME chuẩn hệ thống: TSF trên Windows và InputMethodKit trên macOS (xem [docs/ime.md](docs/ime.md) và [docs/macos.md](docs/macos.md)).
- Hỗ trợ màn hình DPI cao / Retina và giao diện sáng/tối.

## Tải về

Tải VIMEK tại [trang chủ VIMEK](https://dinhgia2106.github.io/VIMEK/) hoặc
[GitHub Releases](https://github.com/dinhgia2106/VIMEK/releases): chọn bản x64 hoặc x86, giải nén
cả thư mục và chạy VIMEK. Bản alpha hiện chưa có chữ ký số.

## Sử dụng

Mở VIMEK: bảng điều khiển hiện ra và biểu tượng **V** (tiếng Việt) hoặc **E** (tiếng Anh) nằm ở
khay hệ thống. Để tránh xung đột, chọn bàn phím **ENG** và tắt các bộ gõ tiếng Việt khác.

Phím chuyển mặc định là **Ctrl+Alt**: giữ Ctrl, bấm rồi thả Alt để chuyển; có thể bấm nhiều lần
khi vẫn giữ Ctrl. Bấm biểu tượng ở khay hệ thống để chuyển, bấm chuột phải để mở menu.

| Kiểu gõ | Gõ | Kết quả |
| --- | --- | --- |
| Telex | `Tooi yeeu tieengs Vieetj` | Tôi yêu tiếng Việt |
| VNI | `tie6ng1 Vie6t5` | tiếng Việt |

Cài đặt được lưu tại `%APPDATA%\VIMEK\settings.json` (Windows) hoặc `~/Library/Application Support/VIMEK/settings.json` (macOS).
Xem hướng dẫn cài đặt, cấp quyền Trợ năng và InputMethodKit trên macOS tại [docs/macos.md](docs/macos.md).

## Build từ mã nguồn

Cài [Rust](https://rustup.rs) (toolchain MSVC) và bộ build tools **Desktop development with C++**
của Visual Studio, rồi chạy:

```powershell
cargo test --workspace
cargo build --release -p vimek-windows   # target/release/VIMEK.exe
./scripts/build-windows.ps1              # chạy kiểm thử, rồi tạo dist/x64/VIMEK64.exe
./scripts/build-windows.ps1 -Platform x86
```

`VIMEK.exe` chạy bộ gõ (hook bàn phím và khay hệ thống); `VIMEK.exe --settings` mở bảng điều
khiển ở tiến trình riêng. Lõi gõ nằm trong `crates/vimek-core`; hành vi được đặc tả tại
[docs/spec/engine.md](docs/spec/engine.md).
Đóng VIMEK đang chạy trước khi build vào cùng thư mục.

## Đóng góp

Báo lỗi, đề xuất tính năng và pull request đều được chào đón.
Xem [CONTRIBUTING.md](CONTRIBUTING.md) để bắt đầu.

## Tác giả và giấy phép

VIMEK được phát triển và duy trì bởi **GrazT**. Đây là mã độc lập, dùng giấy phép
[PolyForm Noncommercial 1.0.0](LICENSE.md): công khai mã nguồn, được dùng, sửa và chia sẻ cho mọi
mục đích phi thương mại (đây không phải giấy phép mã nguồn mở theo chuẩn OSI).
Ghi nhận thành phần bên thứ ba tại [NOTICE.md](NOTICE.md).
