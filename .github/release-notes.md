VIMEK là bộ gõ tiếng Việt cho Windows, do GrazT phát triển.

**VIMEK được viết lại hoàn toàn bằng Rust**, độc lập, không còn dùng mã nguồn OpenKey. Từ bản này VIMEK chỉ dành cho Windows; bản macOS và Linux đã ngừng.

- Một tệp `VIMEK.exe` duy nhất. Phần chạy thường trú (hook bàn phím, khay hệ thống) rất nhẹ; bảng điều khiển là cửa sổ riêng, chỉ mở khi cần.
- Bảng điều khiển mới, thống nhất, theo giao diện sáng/tối của Windows: Chung, Gõ phím, Gõ tắt, Chuyển mã, Ứng dụng, Thông tin.
- Telex, VNI, Simple Telex 1 và 2; bỏ dấu tự do; kiểm tra chính tả và tự khôi phục phím khi gõ tiếng Anh; đặt dấu kiểu cũ hoặc mới; Quick Telex, phụ âm đầu/cuối nhanh; tự viết hoa đầu câu.
- Bảng mã Unicode, Unicode tổ hợp, CP1258, TCVN3, VNI Windows; chuyển mã thêm VIQR, đổi hoa thường, bỏ dấu và phím tắt chuyển mã clipboard.
- Gõ tắt (nhập/xuất tệp), nhớ chế độ theo ứng dụng, danh sách ứng dụng luôn gõ tiếng Anh, phím chuyển Ctrl+Alt, Ctrl+Shift hoặc tuỳ chỉnh.
- Gợi ý dấu bằng AI (thử nghiệm, tắt mặc định): phím 1-5 chọn gợi ý, Esc giữ chữ đã gõ. Bản x64 kèm sẵn model chạy trên máy (thư mục `suggest`); bản x86 cần tự chạy server của [vi-restore-llm](https://github.com/dinhgia2106/vi-restore-llm) ở cổng 8765.
- Cài đặt của bản 0.2 không được chuyển sang; cài đặt mới nằm ở `%APPDATA%\VIMEK\settings.json`.

Tải bản x64 hoặc x86 phù hợp với máy, giải nén cả thư mục (giữ thư mục `suggest` cạnh VIMEK64.exe) và chạy VIMEK. Chọn bàn phím ENG và tắt các bộ gõ tiếng Việt khác trước khi dùng.

VIMEK hiện chưa có chữ ký số. Đây là bản Alpha để thử nghiệm và nhận phản hồi.

VIMEK dùng giấy phép PolyForm Noncommercial 1.0.0 (công khai mã nguồn, chỉ dùng cho mục đích phi thương mại). Mỗi gói kèm LICENSE.md và NOTICE.md; mã nguồn tương ứng và SHA256SUMS được đính kèm.
