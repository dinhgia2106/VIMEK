# VIMEK

[English](README.md) | **Tiếng Việt**

Bộ gõ tiếng Việt cho Windows, macOS, Android và iOS, được phát triển bởi [GrazT](https://github.com/dinhgia2106).
VIMEK là một chương trình nhỏ viết bằng Rust, có bảng điều khiển gọn, tự theo giao diện sáng/tối
của hệ thống và chuyển Việt/Anh thuận tiện.

> VIMEK đang ở giai đoạn alpha. Mọi phản hồi xin gửi qua issue trên GitHub.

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
- Tuỳ chọn tích hợp IME chuẩn hệ thống: TSF trên Windows và InputMethodKit trên macOS.
- Bàn phím cho Android (Android 8.0 trở lên) với Telex, VNI, kiểm tra chính tả, gõ tắt và gợi ý AI
  chạy ngay trên máy hiện ở thanh gợi ý, kèm emoji, bảng nhớ tạm và công cụ chọn văn bản.
- Bàn phím cho iPhone và iPad (iOS / iPadOS 16 trở lên) với Telex, VNI và gợi ý AI chạy ngay trên máy.
- Hỗ trợ màn hình DPI cao / Retina và giao diện sáng/tối.

## Tải về

Tải VIMEK cho Windows (64-bit) tại [trang chủ VIMEK](https://vimek.vn/) hoặc
[GitHub Releases](https://github.com/dinhgia2106/VIMEK/releases), giải nén
cả thư mục và chạy VIMEK. Bản alpha hiện chưa có chữ ký số.

Với Android, tải tệp `Android.apk` trong cùng bản phát hành, cài đặt (cho phép cài từ trình duyệt
hoặc trình quản lý tệp nếu Android hỏi), mở VIMEK rồi làm theo hai bước bật bàn phím. Bộ gợi ý AI
(khoảng 190 MB) được tải về khi bạn bật gợi ý lần đầu.

Với iPhone và iPad, tải VIMEK trên [App Store](https://apps.apple.com/app/vimek/id6846422658), mở
ứng dụng rồi làm theo hướng dẫn để thêm bàn phím. Bộ gợi ý AI được tải về khi bạn bật gợi ý lần đầu.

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
Bản VIMEK cho macOS đang được hoàn thiện, chưa có gói cài.

## Phản hồi

Báo lỗi và đề xuất tính năng xin gửi qua
[issue trên GitHub](https://github.com/dinhgia2106/VIMEK/issues).

## Tác giả và giấy phép

VIMEK được phát triển và duy trì bởi **GrazT**. Đây là phần mềm độc quyền, dùng
[Giấy phép Phần mềm VIMEK 1.0](LICENSE.md): miễn phí cho cá nhân (phi thương mại) và giáo dục,
nghiên cứu phi lợi nhuận; nghiêm cấm dịch ngược, giải mã hay trích xuất thành phần; mã nguồn không
được công bố. Doanh nghiệp và mục đích thương mại cần liên hệ **grazt@vimek.vn** để được cấp phép.
Model gợi ý AI đồng thời tuân theo **Giấy phép Model VIMEK 2.0** (trong gói cài,
`suggest/licenses/vimek-models.txt`).
Ghi nhận thành phần bên thứ ba tại [NOTICE.md](NOTICE.md).
