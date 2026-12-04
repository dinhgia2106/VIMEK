# Tích hợp IME (TSF) trong VIMEK

Mặc định, VIMEK chạy như bộ gõ thường bằng móc phím (`WH_KEYBOARD_LL`) và không cần cài đặt gì vào hệ thống. Ngoài ra, bạn có thể bật thêm **tuỳ chọn IME (Windows Text Services Framework — TSF)** để Windows và các ứng dụng/game tương thích giao tiếp trực tiếp với VIMEK.

## Khi nào nên dùng tuỳ chọn IME?

- **Gõ tại chỗ (in-place composition):** Từ đang gõ hiện trực tiếp trong ô nhập liệu (có thể gạch chân nét chấm) thay vì phải xoá ký tự bằng Backspace liên tục.
- **Đặt bảng gợi ý AI đúng vị trí ô gõ trong game và ứng dụng tuỳ biến:** DLL IME nằm trong tiến trình đích có thể hỏi trực tiếp `ITfContextView::GetTextExt` và trạng thái IMM32 của game (`ImmGetCandidateWindow` / `ImmGetCompositionWindow`) để biết toạ độ màn hình chính xác của khung chat hoặc con trỏ gõ.
- **Tích hợp trình chuyển ngôn ngữ Windows (`Win + Space`):** Đăng ký hồ sơ ngôn ngữ Tiếng Việt (`0x042A`) mang tên **VIMEK**.

## Kiến trúc

1. **`crates/vimek-ime` (`VIMEK-IME64.dll` & `VIMEK-IME32.dll`):** Thư viện COM TSF rất mỏng (không chứa model AI hay giao diện), chỉ chuyển sự kiện phím, tiêu điểm, thuộc tính hiển thị và toạ độ con trỏ qua Named Pipe. Gói x64 đi kèm cả bản 64-bit và 32-bit (WOW64) để ứng dụng/game 32-bit trên Windows 64-bit vẫn dùng được.
2. **`crates/vimek-ime-proto`:** Giao thức nhị phân gọn nhẹ có kiểm tra phiên bản (`PROTOCOL_VERSION`) và giới hạn khung (`64 KiB`), chia sẻ tên pipe theo phiên đăng nhập Windows (`\\.\pipe\VIMEK.IME.<session_id>`).
3. **`crates/vimek-windows` (`VIMEK.exe`):** Lưu giữ toàn bộ `vimek-core::Engine`, `SuggestRun`, bộ suy luận AI (ONNX Runtime) và cửa sổ gợi ý. Khi ứng dụng đang có tiêu điểm kết nối qua TSF, móc phím toàn cục tự nhường phím gõ để tránh lặp ký tự trong khi vẫn giữ nguyên các phím tắt chuyển Việt/Anh và chuyển mã.

## Giới hạn khi chưa có chứng chỉ ký số (code-signing certificate)

Các bản dựng hiện tại **chưa được ký số**. Do đó:

- **Ứng dụng desktop thông thường** (Notepad, trình duyệt Win32, ứng dụng Electron, game không chặn DLL lạ…) hoạt động bình thường sau khi cài đặt IME (cần quyền Admin/UAC một lần để ghi `HKLM` và cấp quyền đọc/chạy cho gói ứng dụng).
- **Ứng dụng UWP / AppContainer bảo mật cao** (một số cửa sổ hệ thống Windows 11, Store app) hoặc **game dùng anti-cheat nhân** (Riot Vanguard, Easy Anti-Cheat, BattlEye…) có thể từ chối nạp DLL chưa ký.
- **Tự động lùi về bộ gõ thường:** Khi bật *"Tự dùng bộ gõ thường khi ứng dụng không tải IME"*, nếu người dùng đang chọn **VIMEK IME** mà tiến trình đang mở chặn không cho DLL kết nối, móc phím của VIMEK sẽ tự động tiếp quản để việc gõ tiếng Việt không bị gián đoạn. Riêng với game có anti-cheat nhân, nên chuyển `Win + Space` về bàn phím **ENG** trước khi vào trận để chỉ dùng móc phím chuẩn.

## Cài đặt và gỡ cài đặt

Mở **Bảng điều khiển > Gõ phím > Tích hợp IME (TSF)**:

- Bấm **Cài đặt IME** (xác nhận UAC một lần) để chép DLL sang thư mục quản trị `%ProgramFiles%\VIMEK\IME`, đăng ký COM/TSF vào `HKLM` và thêm **VIMEK** vào danh sách bàn phím của tài khoản hiện tại.
- Sau khi cập nhật VIMEK có bản DLL mới, bấm **Cập nhật IME** để đồng bộ bản DLL trong `%ProgramFiles%\VIMEK\IME`.
- Bấm **Gỡ cài đặt IME** bất cứ lúc nào để xoá sạch mục đăng ký khỏi tài khoản hiện tại và `HKLM`.

