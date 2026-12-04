# VIMEK cho macOS

VIMEK cho macOS là ứng dụng viết bằng Rust chia sẻ chung lõi gõ (`vimek-core`), pipeline gợi ý AI (`vimek-onnx`), chia sẻ thống kê ẩn danh (`vimek-insights`) và Bảng điều khiển 6 trang (`vimek-desktop`) với bản Windows, kết hợp lớp tích hợp gốc cho macOS (Cocoa, Quartz `CGEventTap`, Accessibility `AXUIElement`, Carbon TIS và `InputMethodKit`).

## Kiến trúc hai chế độ

1. **Móc phím toàn cục (`CGEventTap`, mặc định):**
   - Chạy thường trú trên thanh menu (`NSStatusItem` biểu tượng **V** / **E**) dưới dạng `VIMEK.app` (`LSUIElement`), không chiếm chỗ trên Dock.
   - Hỗ trợ đầy đủ 5 kiểu gõ (`AI`, `Telex + AI`, `VNI + AI`, `Telex`, `VNI`), biến thể Telex (`Telex`, `Telex đơn giản 1`, `Telex đơn giản 2`), kiểm tra chính tả, tự khôi phục từ tiếng Anh, đặt dấu kiểu cũ/mới, Quick Telex, phụ âm đầu/cuối nhanh, tự viết hoa đầu câu, Esc khôi phục, gõ tắt (nhập/xuất EVKey, UniKey, OpenKey, GoTiengViet), đa bảng mã & chuyển mã văn bản/RTF/tệp/clipboard.
   - Phím chuyển mặc định **Control + Option** (hoặc **Control + Shift**, hay tổ hợp tuỳ chọn với Control/Option/Command/Shift).
   - Nhớ chế độ theo ứng dụng, danh sách ứng dụng luôn gõ tiếng Anh (hỗ trợ chọn trực tiếp tệp `.app` lấy Bundle ID), **chế độ Game** (W/A/S/D đi thẳng vào game, vẫn gõ tiếng Việt và AI trong khung chat).
   - Sửa lỗi tự hoàn thành trên thanh địa chỉ trình duyệt (Safari, Chrome, Edge, Brave, Arc, Firefox…) và Spotlight / Raycast mà không ảnh hưởng ô nhập liệu trên trang web.
   - Gợi ý AI nội bộ qua ONNX Runtime (`libonnxruntime.dylib`, kèm sẵn trên bản Apple Silicon `arm64`, macOS 14+), cửa sổ ứng viên nổi `NSPanel` không cướp tiêu điểm, hoạt động trên mọi Space và cửa sổ toàn màn hình; bảo vệ tuyệt đối ô mật khẩu (`IsSecureEventInputEnabled` + `AXSecureTextField`) và dấu nhắc mật khẩu trong terminal (Terminal, iTerm2, Warp, Kitty, Alacritty, WezTerm, Ghostty, terminal trong VS Code / Cursor / Zed / JetBrains…).

2. **Tuỳ chọn tích hợp IME chuẩn macOS (`InputMethodKit`):**
   - Bật tại **Bảng điều khiển > Gõ phím > Tích hợp IME (InputMethodKit)**.
   - Cài gói mỏng `VIMEK-IME.app` vào `~/Library/Input Methods/VIMEK-IME.app` (không cần mật khẩu quản trị) và giao tiếp với `VIMEK.app` qua Unix domain socket riêng theo người dùng (`~/Library/Application Support/VIMEK/vimek-ime-<uid>.sock`, quyền `0600`, xác thực cùng UID bằng `getpeereid`).
   - Hỗ trợ soạn thảo trực tiếp tại con trỏ (`setMarkedText`, tuỳ chọn gạch chân) và nhận toạ độ con trỏ trực tiếp từ `firstRectForCharacterRange` để đặt bảng gợi ý AI chính xác.
   - Khi ứng dụng hoặc game không kết nối InputMethodKit, VIMEK tự lùi về móc phím `CGEventTap`.

## Cài đặt và cấp quyền

1. Tải gói `.dmg` (hoặc `.zip`) phù hợp kiến trúc máy Mac:
   - **Apple Silicon (`arm64`, M1/M2/M3/M4…):** kèm sẵn ONNX Runtime 1.24.4 và bộ model gợi ý AI OmniIME v5 Max.
   - **Intel (`x64`):** đầy đủ tính năng bộ gõ và InputMethodKit; không kèm sẵn ONNX Runtime (Microsoft ONNX Runtime 1.24+ đã ngừng hỗ trợ `osx-x64`), vẫn dùng được máy chủ gợi ý cục bộ tại `127.0.0.1:8765` nếu người dùng tự chạy.
2. Kéo `VIMEK.app` vào thư mục **Applications**.
3. Vì bản alpha ký ad-hoc (chưa ký Apple Developer ID / Notarization), lần đầu mở có thể cần bấm chuột phải vào `VIMEK.app` > **Mở (Open)** hoặc vào **Cài đặt hệ thống > Quyền riêng tư & Bảo mật** chọn **Vẫn mở (Open Anyway)**.
4. Cấp quyền **Trợ năng (Accessibility)** tại **Cài đặt hệ thống > Quyền riêng tư & Bảo mật > Trợ năng** và bật **VIMEK**. Móc phím sẽ tự kích hoạt ngay sau khi bật mà không cần khởi động lại.
   - **Lưu ý khi cập nhật bản ký ad-hoc:** Khi cập nhật lên phiên bản mới chưa ký Apple Developer ID, chữ ký nhị phân thay đổi nên macOS sẽ tạm ngừng quyền Trợ năng cũ. Nếu sau khi cập nhật thấy không gõ được tiếng Việt, hãy xoá mục **VIMEK** cũ (dấu `−`) trong danh sách **Trợ năng** rồi thêm lại `/Applications/VIMEK.app`. (Khi build bằng `--sign-identity "Developer ID Application: …"`, script tự bật Hardened Runtime và timestamp để giữ nguyên quyền Trợ năng qua các lần cập nhật và sẵn sàng Notarization.)

Cài đặt được lưu tại `~/Library/Application Support/VIMEK/settings.json`.
Khởi động cùng macOS dùng LaunchAgent tại `~/Library/LaunchAgents/vn.grazt.vimek.plist`.

## Build từ mã nguồn trên macOS

Cần Xcode Command Line Tools (`xcode-select --install`) và [Rust](https://rustup.rs):

```bash
# Kiểm thử
cargo test -p vimek-core -p vimek-desktop -p vimek-insights -p vimek-onnx -p vimek-ime-proto -p vimek-macos-ime -p vimek-macos

# Build Apple Silicon (không kèm ONNX)
./scripts/build-macos.sh --arch arm64

# Build Apple Silicon kèm ONNX Runtime + model AI
./scripts/prepare-suggest-models.sh --models .build/models
./scripts/build-macos.sh --arch arm64 --native-onnx --onnx-runtime-package .build/ort --models dist/suggest
./scripts/package-macos.sh --arch arm64 --version 1.10.1

# Build Intel x64 (hỗ trợ cross-compile ngay trên máy Apple Silicon)
rustup target add x86_64-apple-darwin
./scripts/build-macos.sh --arch x64
./scripts/package-macos.sh --arch x64 --version 1.10.1
```

Trong GitHub Actions (`.github/workflows/vimek.yml`), job `macos` hiện chạy theo kích hoạt thủ công qua **Actions > VIMEK build and tests > Run workflow** với tuỳ chọn `build_macos = true`.

