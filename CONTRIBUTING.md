# Đóng góp cho VIMEK

Cảm ơn bạn đã quan tâm đến VIMEK. Dự án được phát triển và duy trì bởi **GrazT**.

## Báo lỗi và đề xuất

Khi báo lỗi, hãy cung cấp phiên bản VIMEK, hệ điều hành, ứng dụng đang dùng,
kiểu gõ và các bước tái hiện. Với lỗi gõ tiếng Việt, kèm chuỗi phím đã nhập,
kết quả thực tế và kết quả mong đợi.

Bạn có thể đề xuất tính năng trong Issues. Với thay đổi lớn, hãy trao đổi
về hành vi mong muốn trước khi triển khai.

## Mã nguồn

| Thư mục | Nội dung |
| --- | --- |
| `crates/vimek-core` | Lõi gõ tiếng Việt bằng Rust: Telex, VNI, chính tả, bảng mã, gõ tắt |
| `crates/vimek-core/tests` | Kiểm thử chấp nhận, viết độc lập theo đặc tả |
| `crates/vimek-windows` | Ứng dụng Windows: hook bàn phím, tray, bảng điều khiển |
| `docs/spec/engine.md` | Đặc tả hành vi của engine |
| `assets/brand` | Vector và biểu tượng V/E |

Hướng dẫn build và chạy kiểm thử nằm trong [README](README.md).
Thay đổi quy tắc gõ cần sửa [đặc tả](docs/spec/engine.md) trước, kèm ca kiểm thử cho chuỗi phím liên quan.

Mã Rust của VIMEK độc lập với các bộ gõ khác. Khi viết hoặc sửa `crates/`, không sao chép,
dịch hay tham khảo mã nguồn của bộ gõ khác (OpenKey, Unikey…), kể cả mã của VIMEK 0.2 trở về trước
trong lịch sử Git.
Chỉ dựa vào quy tắc chính tả tiếng Việt, đặc tả và hành vi quan sát được.
Thay đổi hook hoặc giao diện cần được thử trên hệ điều hành tương ứng.

## Phiên bản

VIMEK đánh số theo [SemVer](https://semver.org/lang/vi/): `MAJOR.MINOR.PATCH`.
[version.json](version.json) là nguồn duy nhất; không sửa số phiên bản bằng tay ở chỗ khác.

Từ 1.0.0:

- **PATCH** (`1.0.0` → `1.0.1`): chỉ sửa lỗi. Không thêm tính năng, không đổi mặc định; cùng chuỗi
  phím vẫn ra cùng kết quả (trừ khi kết quả cũ là lỗi).
- **MINOR** (`1.0.0` → `1.1.0`): thêm tính năng hoặc tuỳ chọn mà vẫn tương thích ngược: cài đặt và
  tệp gõ tắt cũ vẫn đọc được, cách gõ cũ vẫn cho kết quả cũ. Đổi bộ model gợi ý AI cũng là MINOR.
- **MAJOR** (`1.x` → `2.0.0`): thay đổi phá vỡ: cùng chuỗi phím ra kết quả khác theo mặc định, cài
  đặt hoặc gõ tắt cũ không còn đọc được, bỏ tính năng, đổi giấy phép hoặc yêu cầu hệ thống.
- Hậu tố `-rc.N` (`1.1.0-rc.1`) chỉ dùng khi cần cho người khác thử trước, và chỉ vài bản; bản có
  hậu tố được đánh dấu pre-release.
- Không tăng số khi chỉ đổi tài liệu, website, CI hay test mà không phát hành.

Quy trình phát hành:

1. Trong lúc làm, ghi thay đổi của ứng dụng vào mục `## Chưa phát hành` ở đầu [CHANGELOG](CHANGELOG.md)
   (các cập nhật chỉ thuộc website không ghi vào CHANGELOG) và cập nhật [release notes](.github/release-notes.md) nếu cần.
2. Chọn số theo quy tắc trên rồi chạy `node scripts/set-version.mjs X.Y.Z`. Script đặt số ở
   mọi nơi (Cargo, tài nguyên và manifest Windows, script đóng gói) và đổi
   `## Chưa phát hành` thành `## X.Y.Z (ngày)`.
3. Commit `Release X.Y.Z`, tạo tag `vX.Y.Z`, push cả commit và tag. CI chạy
   `set-version.mjs --check`: tag khác `version.json` hoặc một file lệch số thì không phát hành.

## Pull request

Giữ mỗi pull request tập trung vào một thay đổi. Mô tả vấn đề, hành vi mới
và cách bạn đã kiểm tra. Nếu thay đổi giao diện, kèm ảnh minh họa.

Đóng góp được phát hành theo [PolyForm Noncommercial 1.0.0](LICENSE.md).
Giữ thông báo bản quyền và giấy phép của các thành phần bên thứ ba.
