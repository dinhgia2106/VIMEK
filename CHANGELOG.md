# Changelog

## 3.9.3 (2026-12-30)

- Gợi ý tiếng Trung và tiếng Nhật nay vẫn hiện khi gõ lặp phím để bỏ dấu (Telex): gõ `wwomen` để ra `women` có gợi ý 我们 như khi gõ `women`, tương tự `wwatashiwa` → 私は.

## 3.9.2 (2026-12-30)

- Gợi ý AI cho chữ viết tắt nay hoạt động cả khi gõ chữ hoa: `BHYT` → `BẢO HIỂM Y TẾ`, `UBND` → `ỦY BAN NHÂN DÂN`, `VN` → `VIỆT NAM`.

## 3.9.1 (2026-12-29)

- Sửa lỗi bị thừa chữ khi gõ lặp một phím để bỏ dấu mũ rồi gõ tiếp (Telex): `banaana` nay ra `banana` thay vì `banaana`, tương tự `canaada` → `canada`. Muốn gõ `cocoon` thì gõ `o` thêm một lần (`cocooon`).
- Gõ ngoặc vuông hoặc ngoặc nhọn ngay trước một chữ (Telex) không còn hiện nhầm giữa chừng: `[mo` ra `[mo` thay vì `ôm`.

## 3.9.0 (2026-12-29)

- Từ đã gõ đủ dấu bằng Telex hoặc VNI không còn hiện gợi ý AI: gõ `tooi` ra `tôi` thì không gợi ý 遠い nữa.
- Trên Windows, gợi ý AI không còn hiện khi gõ phím ở nơi không nhập chữ được, như nền trang web, danh sách tệp hay màn hình nền.
- Trên Windows, gợi ý AI không còn dùng nội dung cũ sau khi click chuột sang chỗ khác.

## 3.8.1 (2026-12-27)

- Sửa lỗi gợi ý AI hiện chậm sau khi chọn một gợi ý hoặc gõ xong một câu khi bật cá nhân hoá, nhất là khi đã dùng lâu.

## 3.8.0 (2026-12-26)

- Sửa lỗi trên Android 14 trở lên: bàn phím và trang cài đặt bị dừng ngay khi mở nếu máy chưa có bộ gợi ý AI hoặc bộ gợi ý đã cũ.
- Gõ được những chữ trước đây bị trả về phím đã gõ: `Quỳnh`, `quýt`, `Đắk Lắk`, `Bắc Kạn`, `Hồng Kông`, `Krông Nô`, `Niê`, `loẻng xoẻng`; `soóc`, `rơ moóc`, `Sơn Đoòng` (Telex gõ ba lần `o`: `sooocs`).
- Gõ được `đ` trong chữ viết tắt: `HDDND` → `HĐND`, `VDDV` → `VĐV`, `LDDLDD` → `LĐLĐ`, `NLDDO` → `NLĐO`, `NSUWT` → `NSƯT` (VNI: `HD9ND`). Muốn gõ `HDD` thì gõ `d` thêm một lần.
- Kéo dài chữ cuối không còn làm hỏng chữ: `ddepjppp` → `đẹpppp`, `owiiii` → `ơiiii`.
- Từ tiếng Anh gõ lẫn trong tiếng Việt (Telex) ít bị sai hơn: không còn mất chữ ở `uses`, `tests`, `posts`, `defense`, `tomorrow`; `data`, `meet`, `photo`, `root`, `WC`, `wow`, `Wi-Fi` giữ nguyên khi gõ xong từ.
- Gõ nhầm một phím cuối chữ rồi xoá đi thì chữ trở lại đúng khi gõ dấu cách (`ddepjk`, Backspace, dấu cách → `đẹp`), và xoá phím nhầm giữa `ươ` không còn làm mất dấu (`dduwom`, Backspace, `wcj` → `được`).
- Xoá phần đuôi của một chữ rồi gõ phần đuôi khác không còn làm hỏng chữ: `đường` xoá `ng` gõ `cj` → `được`, `phải` xoá `i` gõ `ts` → `phát`, `việc` xoá `ệc` gõ lại `eecj` → `việc`.
- Gợi ý AI không còn lệch với chữ đang gõ sau khi dùng Backspace giữa từ.
- Gõ chữ trong ngoặc vuông, ngoặc nhọn bằng Telex ra đúng dấu: `[tieengs]` → `[tiếng]`, `{vieetj}` → `{việt}`; `a[0]`, `x[1]`, `["a"]`, `:]` giữ nguyên ngoặc. Phím `[` `]` vẫn gõ ra `ơ` `ư` trong chữ như trước (`th][ng` → `thương`).
- Gõ `www` ra đủ ba chữ `w` (gõ bốn lần như trước vẫn được). Địa chỉ web và email không còn bị bỏ dấu: `teen@gmail.com`, `hoangf95@gmail.com`, `https://…/teen` giữ nguyên chữ đã gõ.
- VNI: gõ chữ ngay sau số ra đúng dấu: `500d9` → `500đ`, `100trie65u` → `100triệu`. Các mã như `12A1`, `3in1` giữ nguyên.
- Lỡ gõ dấu câu hay số sau một chữ rồi xoá đi thì sửa dấu của chữ đó được tiếp, như với dấu cách: `vieet,` Backspace `j` → `việt`.
- Android và iOS: thanh địa chỉ của trình duyệt không còn tự chuyển sang tiếng Anh mà giữ ngôn ngữ bạn đang gõ. Chỉ ô email bắt đầu bằng tiếng Anh; đổi ngôn ngữ trong ô email chỉ áp dụng cho ô đó.
- Android và iOS: sửa lỗi bỏ dấu sai chữ trong thanh địa chỉ khi bấm Backspace lúc trình duyệt đang tự điền địa chỉ. Trên Android, ô giới hạn số ký tự cũng không còn bị thay nhầm chữ.
- Android và iOS: chạm gần mép giữa hai phím ít ra nhầm chữ hơn: bàn phím chọn phím hợp với chữ đang gõ. Chạm giữa phím thì luôn ra đúng phím đó.
- Android và iOS: gõ thoải mái hơn. Trượt ngón trên phím cách để di chuyển con trỏ; bấm nhầm phím thì trượt sang phím đúng rồi mới nhả tay; giữ Shift và gõ để viết hoa nhiều chữ; bấm Shift hai lần luôn khoá chữ hoa; bàn phím ký hiệu tự về chữ cái sau dấu cách hoặc Enter; giữ phím xoá lâu thì xoá nhanh hơn; giữ một phím rồi nhả ngay luôn ra ký tự đầu tiên trong hàng.
- Android và iOS: bàn phím ký hiệu tiện hơn. Trang đầu có đủ các ký hiệu hay dùng, kể cả `= [ ] { } < >`. Trang mở ngay khi chạm phím `?123`: trượt thẳng tới một ký hiệu rồi nhả tay là gõ xong và về lại chữ cái, hoặc giữ `?123` trong khi ngón khác gõ. Gõ dấu `'` ngay sau một chữ cũng tự về chữ cái. Khoá chữ hoa vẫn giữ khi sang trang ký hiệu rồi quay lại (tự tắt khi sang ô khác; trên iOS là khi mở lại bàn phím hoặc sang ô khác loại). Trượt từ phím Shift tới một chữ để viết hoa chữ đó.
- Android và iOS: phím cạnh dấu cách đổi theo ô đang gõ: `@` trong ô email, `/` trong ô địa chỉ web. Ở hai loại ô này, giữ phím `.` để chọn nhanh `.com`, `.vn`, `.edu.vn`, `@gmail.com`…
- Trong thanh địa chỉ của trình duyệt, tên miền như `docs.google.com`, `aws.amazon.com` và phần sau dấu `/` không còn bị bỏ dấu (Android, iOS; trên Windows và macOS khi bật **Sửa lỗi gợi ý trên trình duyệt**, mặc định đã bật). Tìm kiếm bằng tiếng Việt ở đó vẫn gõ như thường.
- Android và iOS: ô số điện thoại gõ được `+` bằng cách giữ phím `0`, giữ phím `-` để chọn `( ) . / , ;`. Trên Android, ô ngày giờ có sẵn phím `/` và `:`.
- Android và iOS: chọn ký hiệu, emoji hoặc dán chữ ngay sau một từ không còn làm sai từ đó (`data` rồi giữ `.` để chọn `?` ra `data?`, trước đây ra `dât?`).
- Android và iOS: thêm hai tuỳ chọn trong mục Bàn phím, mặc định tắt: **Giữ phím chữ để gõ ký hiệu** (giữ `a` ra `@`, giữ `m` ra `?`, ký hiệu hiện nhỏ ở góc phím) và **Hai dấu cách thành dấu chấm**.
- Android: gõ tiếng Việt được bằng bàn phím rời (Bluetooth, USB); Ctrl+Shift đổi ngôn ngữ, và thanh trạng thái hiện V hoặc E.
- Android và iOS: khi cầm ngang điện thoại, bàn phím thấp lại để vẫn thấy chỗ đang gõ. Trước đây trên Android, bàn phím cao đến mức Chrome đóng lại ngay khi vừa mở.
- Android: bấm phím Tìm, Gửi hoặc Tiếp khi đang chọn chữ không còn làm mất phần chữ đang chọn.
- Windows và macOS: mật khẩu gõ trong terminal (`ssh`, `sudo`, `git`…) không còn bị bỏ dấu. Khi một chương trình hỏi mật khẩu, VIMEK để nguyên các phím cho tới lúc bạn bấm Enter rồi gõ tiếng Việt lại như thường. Trên Windows, terminal nằm trong VS Code và các trình soạn thảo cùng loại cũng được; trên macOS mới có các ứng dụng terminal riêng như Terminal, iTerm2.
- Windows, khi bật **Tích hợp IME (TSF)**: lỡ bấm dấu cách thì Backspace đưa bạn về lại chữ vừa gõ để sửa dấu tiếp (`vieet`, dấu cách, Backspace, `j` → `việt`).

## 3.7.0 (2026-12-17)

- Trên Android và iOS: ứng dụng tự tải bộ gợi ý AI khi có Wi-Fi, cả lần đầu cài đặt lẫn sau mỗi lần cập nhật VIMEK, không cần vào cài đặt để tải. Nếu bạn xoá bộ gợi ý hoặc tắt gợi ý AI, ứng dụng sẽ không tự tải lại.

## 3.6.0 (2026-12-17)

- Gợi ý tiếng Trung chính xác hơn trên Windows, macOS và Android. Trên Android, nếu đang dùng bộ gợi ý AI **Đầy đủ**, hãy tải lại bộ gợi ý trong mục Gợi ý AI sau khi cập nhật.

## 3.5.0 (2026-12-15)

- Sửa lỗi không cài được bộ gợi ý trên iOS 16 và lỗi bàn phím ngừng hiện gợi ý khi gõ.
- Trên iOS, bật **Tiếng Trung** hoặc **Tiếng Nhật** trong mục Ngôn ngữ gợi ý để nhận gợi ý như `nihao` → 你好 hoặc `arigatou` → ありがとう. Sau khi cập nhật, hãy tải lại bộ gợi ý trong mục Gợi ý AI.

## 3.4.2 (2026-12-13)

- Hoàn thiện các gói cài đặt Windows, macOS và Android.

## 3.4.1 (2026-12-13)

- Sửa lỗi khiến bản Android không thể được đóng gói để cài đặt.

## 3.4.0 (2026-12-13)

- Sửa lỗi trên Android khiến không gõ được tiếng Việt và không có gợi ý AI trong ô tìm kiếm Shopee và một số ô nhập tương tự.

- Giảm mức sử dụng RAM trên mọi nền tảng:
  - Giảm lượng RAM khi dùng gợi ý AI và khi tắt gợi ý, tạm rảnh hoặc thu gọn cửa sổ trên Windows, macOS, Android và iOS.
  - Giảm lượng RAM khi mở Cài đặt trên Windows/macOS và khi sử dụng ngoại tuyến lâu ngày.
  - Trên Android và iOS: giảm lượng RAM khi mở Cài đặt và khi ẩn bàn phím; cải thiện độ ổn định khi thiết bị thiếu bộ nhớ.
  - Thêm tuỳ chọn gói bộ gợi ý AI (**Đầy đủ** ~335 MB RAM và **Gọn nhẹ** ~95 MB RAM) kèm mức RAM dự kiến ngay trong cài đặt trên Windows, macOS và Android.
  - Trên iOS: dùng gói bộ gợi ý AI gọn nhẹ riêng cho bàn phím (~40 MB RAM) để hoạt động ổn định trong giới hạn bộ nhớ của tiện ích bàn phím.

## 3.3.2 (2026-12-13)

- Sửa lỗi trên iOS khiến VIMEK có thể báo lỗi 2 khi giải nén bộ gợi ý hợp lệ sau khi tải xong. Nếu gặp lỗi giải nén, ứng dụng hiển thị lý do bằng tiếng Việt.

## 3.3.1 (2026-12-13)

- Trên iOS, mục Gợi ý AI nhận diện bộ gợi ý đã cài khi tải xong và khi mở lại ứng dụng. Nếu cài đặt thất bại, ứng dụng hiển thị lỗi sau khi đóng bảng tiến trình.
- Trên Android và iOS, ứng dụng hỗ trợ tải bộ gợi ý AI phù hợp với phiên bản đang dùng qua Cloudflare R2.

## 3.3.0 (2026-12-12)

- Cải thiện gợi ý tiếng Việt khi gõ liền không dấu, giữ thêm các cách hiểu phổ biến và học từ cụm đã gõ có dấu khi bật cá nhân hoá.
- Sửa lỗi các gợi ý chỉ khác vị trí dấu thanh xuất hiện trùng nhau. Gợi ý dùng kiểu đặt dấu đã chọn trong cài đặt.

- Sửa (iOS): liên kết quyền riêng tư mở chính sách riêng cho iOS/iPadOS, tránh nhầm với chính sách chia sẻ dữ liệu tuỳ chọn của Windows.
- Sửa (iOS): giữ chế độ VI/EN trong phiên bàn phím khi tắt Truy cập đầy đủ; các bảng chức năng giữ màu chữ dễ đọc khi đổi giao diện Sáng/Tối.
- Cải thiện (iOS): VoiceOver có thể đọc và kích hoạt các phím gõ, cùng các nút công cụ có nhãn rõ ràng.
- Sửa (iOS): nút cài đặt trên bàn phím hiển thị hướng dẫn ngay trong bàn phím; các bảng chức năng đều có nút chuyển sang bàn phím tiếp theo và quay lại gõ.
- Bổ sung (iOS): thông tin quyền riêng tư, liên kết chính sách và hỗ trợ; hướng dẫn rõ Truy cập đầy đủ là tuỳ chọn và cách xoá dữ liệu trên máy.
- Sửa (iOS): hướng dẫn bật bàn phím không còn báo trạng thái dựa trên thông tin hệ thống không được hỗ trợ.

## 3.2.1 (2026-12-12)

- Sửa (macOS): định vị bảng gợi ý AI đúng ngay dưới vị trí gõ trong ứng dụng và trình duyệt thay vì hiện tại vị trí con trỏ chuột.
- Sửa (macOS): nguồn nhập liệu VIMEK nay hiển thị và bật được trong Cài đặt hệ thống > Bàn phím > Nguồn nhập liệu.
- Sửa (macOS): biểu tượng V/E trên thanh menu tự đổi màu theo giao diện Sáng/Tối.
- Ngừng phát hành gói Windows x86 (32-bit); VIMEK trên Windows chỉ còn gói 64-bit (x64).
- Sửa (Windows): bấm Backspace lùi về chữ vừa gõ thì bảng gợi ý AI phải chờ một lúc mới hiện lại. Giờ VIMEK nhớ gợi ý của những bước vừa gõ trong cùng ô, nên lùi về là hiện ngay.
- Sửa (iOS): bàn phím bị treo, không nhận phím và chiếm bộ nhớ ngày càng nhiều khi thanh gợi ý hiện một số danh sách gợi ý tiếng Nhật/Trung (ví dụ gõ `konichiwa` khi bật gợi ý Tiếng Nhật). Giờ `konichiwa` → `こんにちは` hiện ngay.
- Sửa (iOS): cài đặt chỉnh trong ứng dụng VIMEK (như bật gợi ý Tiếng Trung, Tiếng Nhật) và bộ gợi ý AI đã tải có thể không đến được bàn phím.

## 3.2.0 (2026-12-12)

- Thêm tuỳ chọn **Chỉnh dấu tự do** (Windows và Android, mặc định tắt): đưa con trỏ về ngay sau một chữ đã gõ trong câu rồi gõ phím dấu để thêm, sửa hay xoá dấu (`tuy la`, lùi về sau `tuy`, gõ `f` → `tùy la`). Trên Windows dùng phím ← →; khi dùng chế độ tích hợp IME, nhấp chuột đặt con trỏ cũng được (cần bấm **Cập nhật IME** một lần sau khi cập nhật VIMEK). Trên Android, chạm đặt con trỏ vào chỗ cần sửa.
- Thêm tuỳ chọn **Backspace trả lại chữ vừa bị khôi phục** (Windows và Android, mặc định tắt): khi lỡ gõ thêm một phím làm chữ thành không hợp lệ và VIMEK trả về đúng các phím đã gõ (`tuyfb`), bấm Backspace sẽ lấy lại chữ trước đó (`tùy`) thay vì chỉ xoá một ký tự (`tuyf`).

## 3.1.0 (2026-12-11)

- Thêm **VIMEK cho Android** (Android 8.0 trở lên): bàn phím gõ Telex, VNI, Simple Telex với kiểm tra chính tả, gõ tắt (nhập được tệp gõ tắt từ EVKey, UniKey, OpenKey…) và gợi ý AI Việt · Trung · Nhật trên thanh gợi ý (`xinchao` → `xin chào`, `nihao` → `你好`). Gợi ý chạy ngay trên máy, không gửi gì ra ngoài; bộ gợi ý AI (~190 MB) được tải về khi bạn bật lần đầu hoặc cài từ tệp. Có hàng số, phóng to phím khi chạm, rung và tiếng gõ chỉnh được, chỉnh chiều cao bàn phím; ô mật khẩu không được gợi ý hay ghi nhớ.
- Sửa (Windows, tích hợp IME): sau khi chọn gợi ý bằng phím số, nếu phím tiếp theo đi sang cửa sổ khác, ô không gõ được hoặc lúc đã tắt tiếng Việt, VIMEK không còn có thể xoá nhầm chữ ở lần gõ sau.

## 3.0.0 (2026-12-10)

- Cập nhật giấy phép phát hành sang **Giấy phép Phần mềm VIMEK 1.0** (`LICENSE.md`) và **Giấy phép Model VIMEK 2.0** (`suggest/licenses/vimek-models.txt`): miễn phí cho cá nhân (phi thương mại) và giáo dục, nghiên cứu phi lợi nhuận; doanh nghiệp và mục đích thương mại cần liên hệ `grazt@vimek.vn`; nghiêm cấm dịch ngược, giải mã hay trích xuất phần mềm và model (các bản phát hành từ 2.0.2 trở về trước vẫn giữ giấy phép cũ).
- Mã nguồn VIMEK không còn được công bố: kho GitHub chỉ còn gói cài, trang web và tài liệu cho người dùng. Cách cài đặt và tự cập nhật không đổi.
- Cập nhật liên kết trang chủ và chính sách quyền riêng tư trong ứng dụng sang tên miền https://vimek.vn.
- Thêm **gợi ý đa ngôn ngữ Việt · Trung · Nhật** trực tiếp từ phím gõ Latin khi bật gợi ý AI (ví dụ: `xinchao` → `xin chào`, `nihao` → `你好`, `konichiha` / `konnichiwa` → `こんにちは`, `watashiwa` → `私は`), vẫn hoạt động ổn định cả khi đang bật Telex/VNI mà không bị biến dạng phím gốc.
- Thêm tuỳ chọn bật/tắt từng ngôn ngữ gợi ý (Tiếng Việt, Tiếng Trung, Tiếng Nhật) và chế độ chữ Trung (**Giản thể**, **Phồn thể (Đài Loan)**, **Phồn thể (Hồng Kông)**) trong mục Gợi ý đa ngôn ngữ bằng AI (mặc định chỉ bật Tiếng Việt để giữ nguyên cách gõ hiện có); tự nhớ dạng chữ bạn hay chọn trên máy qua từng ngữ cảnh.
- Hỗ trợ chọn nhanh cụm từ đầu đối với chuỗi tiếng Trung hoặc tiếng Nhật dài để gõ nối phần còn lại, tự động không chèn dấu cách thừa sau chữ Hán/Kana, và nâng cỡ chữ popup cùng phông dự phòng hiển thị chữ Trung/Nhật.
- Mục Gợi ý đa ngôn ngữ bằng AI trong Bảng điều khiển không còn ghi "thử nghiệm".
- Gõ số liền sau chữ khi đang có gợi ý AI (như `dinhgia2106`) không còn bị phím số chọn mất gợi ý: nếu ngay sau phím số vừa chọn gợi ý bạn gõ tiếp một chữ số (không giới hạn thời gian chờ), VIMEK hoàn tác lựa chọn, trả lại đúng chữ đã gõ kèm cả hai chữ số và gõ số bình thường trong cụm đó; còn nếu bấm nhầm một phím số, bấm `Backspace` ngay sau đó để lấy lại chữ vừa gõ cùng danh sách gợi ý để chọn lại.
- Sửa: bấm đúp biểu tượng VIMEK trên khay hệ thống giờ mở Bảng điều khiển (bấm một lần vẫn đổi Việt/Anh).
- Sửa: đổi ngôn ngữ không phát âm thanh trên nhiều máy vì VIMEK dùng âm "beep" của Windows, vốn hay bị tắt. Giờ VIMEK phát âm riêng: tiếng cao khi sang Tiếng Việt, tiếng trầm khi sang English.
- Sửa: trong Bảng điều khiển, các nút và ô chọn rộng (như chọn ngôn ngữ gợi ý, trạng thái IME) bị vẽ đè lên dòng mô tả. Giờ phần mô tả tự chừa đủ chỗ, và khi cửa sổ hẹp thì nút chuyển xuống dòng dưới. Các ô chọn ngôn ngữ gợi ý cũng hiện đúng thứ tự Tiếng Việt, Tiếng Trung, Tiếng Nhật.
- Sửa: phím đổi ngôn ngữ (như Ctrl+Alt) đôi khi không còn tác dụng, phải bấm phím Windows mới dùng lại được. Xảy ra khi một phím bổ trợ được nhả ở nơi VIMEK không thấy (màn hình khoá, hộp thoại UAC, cửa sổ chạy quyền admin).

## 2.0.2 (2026-12-09)

- Sửa gõ nhanh bị lag khi bật gợi ý AI, và đôi khi chữ gõ lúc lag bị bỏ qua (không thành tiếng Việt, gợi ý AI thiếu chữ so với chữ trên màn hình): trong lúc tính gợi ý, VIMEK khoá cài đặt dùng chung khiến bộ gõ phải chờ ở mỗi phím. Giờ bộ gõ không còn phải chờ gợi ý.

## 2.0.1 (2026-12-09)

- Sửa: gói Windows x64 của bản 2.0.0 nặng ~261 MB thay vì ~193 MB như bản 1.18.1; nay về lại ~190 MB. Gợi ý AI, tốc độ và cách gõ không đổi.

## 2.0.0 (2026-12-09)

- Model gợi ý AI chuyển sang **Giấy phép Model VIMEK 1.0** (`suggest/licenses/vimek-models.txt`): chỉ dùng bên trong gói VIMEK chính thức không sửa đổi, cho mục đích phi thương mại; cấm giải mã, trích xuất hay dịch ngược model. Mã nguồn VIMEK vẫn dùng PolyForm Noncommercial 1.0.0; bản model nhận được trước đây vẫn giữ giấy phép cũ.
- Bộ gợi ý AI không còn nằm trong mã nguồn công khai: VIMEK tự build từ mã nguồn vẫn gõ đầy đủ Telex, VNI, kiểm tra chính tả, gõ tắt và mọi tính năng khác nhưng không có gợi ý AI. Gói chính thức (Windows x64) vẫn có gợi ý AI như trước.

## 1.18.1 (2026-12-08)

- Sửa gợi ý AI gây lag khi gõ Telex nhanh trên máy đã cập nhật từ bản cũ: trình cập nhật để lại trong `suggest/models` các tệp mô hình của bản 1.16 không còn dùng tới, và lõi gợi ý vẫn nạp rồi chạy chúng ở mỗi lần gõ phím. Giờ lõi gợi ý chỉ nạp những mô hình gói hiện tại thực sự dùng, và khi cập nhật, mỗi thư mục mô hình trong `suggest/models` được thay trọn bộ (tệp cũ không còn trong gói mới được dọn đi). Trên thư mục cài đặt có tệp sót lại, độ trễ gợi ý mỗi phím giảm từ trung bình ~130 ms (p90 ~246 ms) xuống ~21 ms (p90 ~34 ms) và tiến trình không còn nạp thêm ~430 MB mô hình.

## 1.18.0 (2026-12-08)

- Gợi ý AI **OmniIME v9** nhẹ và nhanh hơn: gói model ~192 MB thay vì ~266 MB, độ trễ gợi ý mỗi phím giảm thêm ~38% (trung bình `36` → `22` ms, p90 `60` → `37` ms, p99 `108` → `69` ms, CPU 4 luồng), độ chính xác không giảm. Khoảng 24% số lần gõ phím trả kết quả ngay.

## 1.17.0 (2026-12-07)

- Gợi ý AI **OmniIME v9** phản hồi nhanh hơn khi gõ: độ trễ gợi ý trung bình giảm ~30–40% trên CPU (p90 ~36%), ứng viên đứng đầu không đổi, RAM và dung lượng gói không tăng; một phần lần gõ phím được trả kết quả ngay khi bộ gợi ý đã đủ chắc chắn. Gói model cũ vẫn dùng được.
- Luồng gợi ý trên Windows mượt hơn khi gõ: bỏ qua mọi truy vấn UI Automation sang ứng dụng đang gõ với phím Telex thông thường không cần gợi ý, đọc thuộc tính UIA đã lưu sẵn để giảm lời gọi liên tiến trình, không chiếm ưu tiên của bộ gõ Telex và giao diện ứng dụng, ẩn cửa sổ gợi ý ổn định hơn; khi không xác minh được ô mật khẩu hay terminal thì coi như ô cần bảo vệ và không gửi gợi ý.

## 1.16.1 (2026-12-07)

- Tối ưu dung lượng, bộ nhớ và tốc độ cho bộ gợi ý AI **OmniIME v9**:
  - **Gói model nhẹ hơn ~3,2 lần và giảm ~70% RAM**: gói tải từ `~820 MB` xuống `~253 MB`.
  - **Gợi ý trên CPU nhanh hơn ~9–16 lần và không trễ khi gõ nhanh**: độ trễ trung vị còn `~25 ms` cho `xinchao`, `~39 ms` cho `nh`, `~58–67 ms` cho `homnaytroidepqua` / `xccb` / `datopho` và `~114 ms` cho câu dài 38 ký tự pha tiếng Anh (so với `220–1.910 ms` ở `1.16.0`); gộp chuỗi phím gõ nhanh `16 ms` và tự cân đối số luồng CPU trên Windows & macOS.
  - Giữ nguyên chất lượng gợi ý: hội thoại đời thường (`datopho` → `đá tô phở`, `dabanhmi` → `đá bánh mì`), danh từ chỉ định (`conga` → `con gà` / `cổng A`, `congacanhcongb` → `cổng A cạnh cổng B`), câu dài pha tiếng Anh và gõ viết tắt chữ cái đầu (`nh`, `xccb`, `xinccb`, `cmnm?`, `bhyt`, `ubnd`...).

## 1.16.0 (2026-12-07)

- Nâng cấp bộ gợi ý AI lên **OmniIME v9**:
  - Khôi phục cả câu gõ không dấu, không cách chính xác hơn rõ rệt, kể cả hội thoại đời thường (`datopho` → `đá tô phở`, `dabatpho` → `đá bát phở`, `dabanhmi` → `đá bánh mì`), danh từ chỉ định và câu dài pha tiếng Anh.
  - Thêm **gõ viết tắt chữ cái đầu**: gõ chuỗi chữ cái đầu (`nh` → `ngân hàng` / `nhà hàng`, `trch` → `trò chuyện` / `trò chơi`, `bhyt` → `bảo hiểm y tế`, `xccb` → `xin chào các bạn` / `xin chào các bác`, `cmnm?` → `chúc mừng năm mới?`) hoặc gõ lai âm tiết đầy đủ với chữ cái đầu (`xinccb` → `xin chào các bạn`), có xét ngữ cảnh từ đứng trước.

## 1.15.0 (2026-12-05)

- Gợi ý AI học từ cách bạn sửa ngay trên máy:
  - Học sau một lần chọn và tự sửa khi bạn bỏ qua hoặc sửa lại gợi ý; nhận cả từ mới chưa có trong từ điển của model; giữ nguyên dấu câu cuối cụm.
  - Nâng cấp thống kê ẩn danh **Schema 2** (`vimek-insights` + `vimek-windows`, `TERMS_VERSION = 2`): thêm nhóm ghi nhận ca sửa/bỏ qua gợi ý; người dùng đã bật chia sẻ ở phiên bản trước sẽ được hỏi đồng ý lại trước khi gửi gói Schema 2.

## 1.14.0 (2026-12-05)

- Nâng cấp bộ gợi ý AI lên **OmniIME v8**:
  - Bao phủ tự nhiên cụm danh/động từ đời thường, câu hỏi cảm thán ngắn kèm dấu câu cuối cụm (`muitoi?` → `múi tỏi?`, `toichua?` → `tội chưa?`), cụm đa nghĩa (`daden` → `đã đến` / `da đen`, `cungco` → `củng cố`), danh từ chỉ định (`conga` → `cổng a`, `congacanhcongb` → `cổng a cạnh cổng b`) và câu dài pha tiếng Anh (`vietiep` → `viết tiếp`, `captionayduocvietmakhongcantelexhayvni` → `caption này được viết mà không cần telex hay vni`).
  - Học thói quen gõ trên máy khớp tốt hơn với một phần cụm đã gõ.

## 1.13.0 (2026-12-05)

- Nâng cấp bộ gợi ý AI lên **OmniIME v7**: xử lý cụm đa nghĩa theo ngữ cảnh (`daden` → `đã đến`, `camonvidaden` → `cảm ơn vì đã đến`, `cungco` → `củng cố`), viết hoa chữ cái sau danh từ chỉ định (`conga` → `cổng A`, `congacanhcongb` → `cổng A cạnh cổng B`), và câu dài pha tiếng Anh (`captionayduocvietmakhongcantelexhayvni` → `caption này được viết mà không cần telex hay vni`).

## 1.12.1 (2026-12-05)

- Sửa: cửa sổ Bảng điều khiển chỉ hiện một khung đen trên máy không có driver OpenGL dùng được (card màn hình chưa cài driver, máy ảo, Remote Desktop). Cửa sổ giờ vẽ bằng DirectX 12 (tự dùng bộ vẽ phần mềm của Windows khi không có GPU), lùi về OpenGL nếu DirectX 12 không chạy, và báo lỗi bằng hộp thoại thay vì thoát im lặng khi cả hai đều không được.

## 1.12.0 (2026-12-04)

- Nâng cấp bộ gợi ý AI lên **OmniIME v6** (gói ~83 MB):
  - Khôi phục tự nhiên từ ghép (`cungco` → `củng cố`, `phapphong` → `phấp phỏng`), cụm đối xứng (`congacanhcongb` → `cổng a cạnh cổng b`), câu dài pha tiếng Anh (`captionayduocvietmakhongcantelexhayvni` → `caption này được viết mà không cần telex hay vni`), từ vựng hội thoại, phương ngữ Nam Bộ (`zậy`, `trển`, `bển`), âm tiết `qu + y` (`quỳnh`, `quýt`) và viết tắt (`đc`, `đm`, `sđt`).
  - Độ trễ gợi ý CPU trung vị còn ~11–15 ms trên 4 luồng.
- Sửa: giữ nguyên các từ viết tắt chỉ có phụ âm bắt đầu bằng `đ` hoặc có dấu phụ âm (như `ddc` → `đc`, `ddk` → `đk`, `ddt` → `đt`, `dds` → `đs`) khi đang bật kiểm tra chính tả thay vì tự khôi phục về dạng gốc; từ sai chính tả có nguyên âm vẫn khôi phục bình thường.
- Sửa: khắc phục trường hợp thanh địa chỉ trình duyệt vẫn lặp chữ (`mú` → `muú`, `mussic` → `muusic`) khi UIA thiếu `TextPattern`/đang rỗng hoặc tiêu điểm mới chuyển vào thanh địa chỉ sau khi bấm chuột, Alt+Tab, mở tab mới hay nhấn `Ctrl+L`.

## 1.11.0 (2026-12-04)

- Thêm bản **VIMEK đầy đủ tính năng cho macOS** chia sẻ chung lõi gõ, gợi ý AI, thống kê ẩn danh và Bảng điều khiển 6 trang với Windows:
  - Hỗ trợ song song hai chế độ: móc phím toàn cục `CGEventTap` làm mặc định (biểu tượng V/E trên thanh menu, phím chuyển `Control + Option` / `Control + Shift` / tuỳ chỉnh, chế độ Game, nhớ chế độ theo ứng dụng, danh sách ứng dụng luôn gõ tiếng Anh có chọn trực tiếp `.app`, sửa lỗi tự hoàn thành thanh địa chỉ Safari/Chrome/Edge/Arc/Firefox và Spotlight/Raycast, chỉ gõ khi dùng bàn phím tiếng Anh) cùng tuỳ chọn tích hợp **InputMethodKit** chuẩn macOS (`VIMEK-IME.app` cài vào `~/Library/Input Methods/` không cần quyền quản trị, gạch chân từ đang gõ, lấy toạ độ con trỏ trực tiếp, tự lùi về móc phím).
  - Gợi ý dấu AI chạy cục bộ qua ONNX Runtime (`libonnxruntime.dylib`, kèm sẵn trên bản Apple Silicon `arm64`) với cửa sổ ứng viên nổi `NSPanel` không cướp tiêu điểm, hỗ trợ bấm chuột / `1–5` / `F1–F5` / `PgUp` / `PgDn` / `Esc`, học thói quen trên máy và chặn tuyệt đối ở ô mật khẩu (`IsSecureEventInputEnabled` + `AXSecureTextField`) cùng dấu nhắc mật khẩu trong terminal.
  - Khởi động cùng macOS qua LaunchAgent, chia sẻ thống kê ẩn danh mã hoá cục bộ bằng khoá Keychain + CommonCrypto, tự cập nhật từ GitHub Releases kiểm tra SHA-256, cùng script build/đóng gói `.dmg` & `.zip` tách riêng `arm64` và `x64` (tạm kích hoạt CI macOS thủ công qua `workflow_dispatch` trước khi phát hành gói macOS chính thức).

## 1.10.1 (2026-12-04)

- Sửa: củng cố cơ chế nhận diện thanh địa chỉ trình duyệt (giữ nguyên ngữ cảnh trang web khi dùng `Ctrl+L`/`Ctrl+E`/`Ctrl+K` trong trình soạn thảo, không xoá nhầm giữa URL khi thiếu thông tin con trỏ UIA, và tránh dò UIA thừa khi không bật sửa lỗi trình duyệt).
- Sửa: TSF IME (`VIMEK-IME64.dll` / `VIMEK-IME32.dll`) giờ chấp nhận kết nối Named Pipe từ các bản đóng gói `VIMEK64.exe` và `VIMEK32.exe` (thay vì chỉ `VIMEK.exe`), đồng thời loại trừ `VIMEK64.exe` / `VIMEK32.exe` cùng `VIMEK.exe` trong chia sẻ thống kê sử dụng ẩn danh.

## 1.10.0 (2026-12-04)

- Sửa: gõ trên thanh địa chỉ trình duyệt (Chrome, Edge, Brave, Firefox…) bị lặp chữ khi có gợi ý tự hoàn thành (như `dd` thành `dđ`), thay thế cách chèn ký tự ẩn trước đây bằng xoá phần gợi ý được chọn đúng ngữ cảnh thanh địa chỉ để không ảnh hưởng tới các ô nhập liệu trên trang web.
- Gói Windows x64 và quy trình đóng gói tự động giờ kèm sẵn bộ model gợi ý AI thế hệ mới **OmniIME v5 Max**: tách từ và đặt dấu chính xác hơn trên câu dài, cụm đa nghĩa (`dùng ở đây` / `đứng ở đấy`) và văn phong chat hàng ngày.

## 1.9.1 (2026-12-04)

- Sửa: nút **Chuyển sang VIMEK IME** báo lỗi `0x80070057` (`E_INVALIDARG`) khi kích hoạt hồ sơ TSF mà thiếu cờ phạm vi phiên (`TF_IPPMF_FORSESSION`).
- Sửa: tránh hiện lại bảng gợi ý AI cũ khi lật trang sau lúc bảng đã ẩn hoặc ngữ cảnh gõ đã thay đổi.

## 1.9.0 (2026-12-04)

- Thêm tuỳ chọn **Kiểu Telex** (`Telex`, `Telex đơn giản 1`, `Telex đơn giản 2`) ngay dưới mục Kiểu gõ trong **Cài đặt > Chung** và menu khay hệ thống khi đang chọn `Telex` hoặc `Telex + AI` (giữ nguyên biến thể đã chọn khi bật/tắt AI).
- Sửa: trong kiểu gõ Telex chuẩn, bấm hai lần liên tiếp phím ngoặc (`[[`, `]]`, `{{`, `}}`) giờ trả lại đúng một ký tự ngoặc gốc (`[`, `]`, `{`, `}`) thay vì xoá ký tự thừa, đồng thời hỗ trợ gõ tiếp bình thường (`[[[` → `[[`).
- Chuyển mã tệp: mục **Cài đặt > Chuyển mã** bổ sung chuyển mã trực tiếp tệp văn bản (`.txt`, `.rtf`, `.csv`, `.srt`, `.md`, `.html`…), hỗ trợ kéo thả tệp vào cửa sổ, nhận dạng UTF-8/UTF-16 và các bảng mã TCVN3, VNI Windows, CP1258, giữ nguyên định dạng RTF và cho phép lưu kết quả thành tệp.
- Gõ tắt: hỗ trợ nhập tệp gõ tắt từ **EVKey**, **UniKey**, **OpenKey**, **GoTiengViet** và danh sách `tắt=nội dung` (tự nhận dạng định dạng và mã hoá UTF-8/UTF-16), đồng thời mở rộng gõ tắt cho cả chữ tắt chứa ký tự đặc biệt và chữ số (như `/-`, `/wb`, `/in41`, `/cta1`).
- Nâng cấp toàn diện bộ gợi ý AI thế hệ mới (OmniIME v5) và thanh ứng viên co giãn thông minh:
  - Bộ model hội thoại mới học trên văn bản đa lĩnh vực và bình luận thực tế (giữ nguyên từ lóng, từ mượn và viết tắt chat như `ko`, `đc`, `vs`, `ok`, `ib`, `rep`...), hiểu cả ngữ cảnh đã có dấu.
  - Danh sách ứng viên co giãn động `0..32` ứng viên theo độ mơ hồ thực tế (tự động ẩn gợi ý rác khi câu đã rõ nghĩa như `xinchao` → chỉ hiện `xin chào`, ẩn hoàn toàn trên từ tiếng Anh/chuỗi vô nghĩa, và mở rộng nhiều trang cho các âm tiết/cụm đa nghĩa như `dung`, `dungoday`). Khi có nhiều hơn 5 gợi ý, dùng phím `PgDn` / `PgUp` để lật trang trực tiếp trên thanh gợi ý.
  - Học thói quen gõ liên tục ngay trên máy (**Cài đặt > Chung > Học thói quen gõ trên máy**, bật mặc định khi dùng gợi ý AI): kết hợp học mạnh khi chọn ứng viên (kèm hạ trọng số ứng viên đầu bị bỏ qua) và học nhẹ từ vựng/cụm 2–3 từ có dấu người dùng gõ xong, lưu cục bộ tại `%LOCALAPPDATA%\VIMEK\suggest-history.json` và tự động chặn tuyệt đối ở ô mật khẩu lẫn cửa sổ terminal.

## 1.8.0 (2026-12-04)

- Tuỳ chọn tích hợp **IME (Windows Text Services Framework — TSF)** trong **Cài đặt > Gõ phím > Tích hợp IME (TSF)** (`VIMEK-IME64.dll` và `VIMEK-IME32.dll` cho WOW64), vẫn giữ bộ gõ móc phím chuẩn làm mặc định:
  - Hỗ trợ soạn thảo trực tiếp tại con trỏ (gạch chân từ đang gõ tuỳ chọn) và giao tiếp qua Named Pipe theo phiên với `VIMEK.exe`.
  - Lấy chính xác vị trí ô gõ / con trỏ trong ứng dụng và khung chat game hỗ trợ IME/IMM32 (`GetTextExt`, `ImmGetCandidateWindow`, `ImmGetCompositionWindow`) để đặt và di chuyển bảng gợi ý AI bám sát ô nhập liệu.
  - Tự động nhường phím khi TSF đang gắn vào ứng dụng hiện tại và tự lùi về bộ gõ thường nếu ứng dụng UWP/AppContainer hoặc game anti-cheat chặn DLL chưa ký số (hiển thị trạng thái ký số và hướng dẫn rõ ràng trong Bảng điều khiển).
- Sửa: gợi ý AI vẫn hiện khi gõ mật khẩu trong terminal (như Windows Terminal, PowerShell, CMD hoặc terminal tích hợp trong IDE). VIMEK giờ nhận diện terminal qua UI Automation, chặn ngay khi thấy dấu nhắc mật khẩu (kể cả khi chữ gõ được hiển thị lại sau dấu nhắc như `Password: ...`), khi chữ bị ẩn/che thành `*`/`•` hoặc không đọc được từ terminal, đồng thời chỉ hiện gợi ý khi xác nhận được chữ vừa gõ thực sự hiển thị bình thường; chia sẻ dữ liệu ẩn danh cũng không thu thập trong terminal vì dấu nhắc mật khẩu có thể xuất hiện trễ sau khi bấm Enter.
- Trang web giới thiệu: dựng sẵn hai phiên bản tĩnh song ngữ (tiếng Việt tại `/` và tiếng Anh tại `/en/`, cùng trang quyền riêng tư tương ứng), bổ sung phần tính năng đầy đủ (chế độ Game W/A/S/D, kiểm tra chính tả, đa bảng mã, gõ tắt), mục hỏi đáp (FAQ) và siêu dữ liệu SEO (`sitemap.xml`, `robots.txt`, `llms.txt`, JSON-LD, ảnh xem trước Open Graph).

## 1.7.2 (2026-12-03)

- Sửa: trong game, thỉnh thoảng phím W bị "kẹt": bấm W ra `w` thay vì `ư`, khung chat bị coi là đã đóng, phải Alt+Tab ra vào mới hết. VIMEK giờ hỏi Windows xem phím có thật đang được giữ không, nên một lần nhả phím bị lỡ không còn làm kẹt phím đó nữa.
- Sửa: gợi ý AI trong game hiện chậm. VIMEK không còn hỏi game qua UI Automation (game trả lời rất chậm hoặc không trả lời), nên gợi ý hiện ngay khi model có kết quả.

## 1.7.1 (2026-12-03)

- Sửa: trên máy thiếu Microsoft Visual C++ Redistributable (x64) hoặc có bản quá cũ, gợi ý AI không bao giờ hiện dù bảng điều khiển vẫn báo "Sẵn sàng". Gói x64 giờ kèm sẵn các tệp Visual C++ mà ONNX Runtime cần (`msvcp140.dll`, `msvcp140_1.dll`, `vcruntime140.dll`, `vcruntime140_1.dll`) cạnh VIMEK, nên không phải tự cài nữa. Khi model vẫn không chạy được, mục "Trạng thái" hiện "Lỗi" kèm lý do thay vì "Sẵn sàng".

## 1.7.0 (2026-12-03)

- Kiểu gõ gộp lại thành năm lựa chọn, ở Cài đặt > Chung và menu khay: AI, Telex + AI, VNI + AI, Telex, VNI. Kiểu gõ "AI" mới cho gõ không dấu như bàn phím tiếng Anh, AI gợi ý chữ có dấu (`xinchao` → `xin chào`, phím 1-5 chọn). Công tắc "Gợi ý dấu bằng AI" riêng được bỏ vì đã nằm trong kiểu gõ; cài đặt cũ vẫn đọc được (đang bật gợi ý thì hiện là Telex + AI hoặc VNI + AI). Simple Telex 1 và 2 không còn trong danh sách; ai đang dùng vẫn gõ như cũ cho đến khi chọn kiểu khác.
- Sửa: trong League of Legends và các game MOBA, bấm chuột phải để di chuyển lúc đang chat làm VIMEK tưởng chat đã đóng, nên gợi ý AI không hiện và trạng thái chat bị đảo sau khi gửi tin. Giờ chỉ bấm chuột trái mới coi là rời khung chat.

## 1.6.0 (2026-12-03)

- Chế độ game (Cài đặt > Ứng dụng > Chế độ game): bật sẵn cho các game phổ biến (League of Legends, Valorant, CS2, Dota 2, PUBG, Fortnite, Genshin Impact, FC Online, Đột Kích, Roblox…; tắt được bằng công tắc "Tự nhận các game phổ biến"), game khác thì thêm tên tệp (ví dụ `game.exe`) vào danh sách. Trong game, phím chữ bạn bấm luôn đến thẳng game nên W/A/S/D di chuyển bình thường, còn VIMEK sửa chữ ngay sau phím nên khung chat trong game vẫn gõ tiếng Việt như cũ (`w` → `ư`, `dduwowngf` → `đường`). Giữ phím để chạy hay bấm Esc thì phím đi thẳng, không bị đổi chữ. Gợi ý AI chạy trong khung chat của game: VIMEK coi chat là đang mở sau khi bấm Enter (hoặc `/` như trong Roblox, Minecraft), và đóng khi bấm Enter gửi tin, Esc, bấm chuột hoặc giữ phím; lúc đang chơi không có gợi ý nên các phím số vẫn của game. Bảng gợi ý hiện cạnh con trỏ chuột; game chạy toàn màn hình độc quyền (Fullscreen) có thể che mất bảng, khi đó hãy chọn chế độ Không viền (Borderless) hoặc Cửa sổ.

## 1.5.0 (2026-12-03)

- Gợi ý AI hỗ trợ kiểu gõ VNI với bảng mã Unicode: F1–F5 chọn gợi ý, các phím số vẫn dùng để gõ dấu như bình thường. Bảng gợi ý hiển thị phím chọn tương ứng; Telex tiếp tục dùng phím 1–5.

## 1.4.0 (2026-12-03)

- Tự cập nhật: VIMEK kiểm tra GitHub mỗi ngày một lần, có bản mới thì báo ở khay hệ thống và trong Cài đặt > Thông tin. Bấm "Cập nhật ngay" là VIMEK tải gói, kiểm tra SHA-256, thay file rồi tự mở lại; có lỗi thì giữ nguyên bản cũ. Tắt việc kiểm tra bằng công tắc "Tự kiểm tra bản mới mỗi ngày".
- Model gợi ý AI chuyển sang giấy phép PolyForm Noncommercial 1.0.0 (chỉ dùng cho mục đích phi thương mại), giống mã nguồn VIMEK; kèm ghi nguồn dữ liệu huấn luyện WanJuan-Vietnamese (CC BY 4.0). Bản model đã nhận trước đây theo MIT vẫn giữ MIT. Tệp giấy phép trong gói đổi tên thành `suggest/licenses/vimek-models.txt`.

## 1.3.0 (2026-12-03)

- Chia sẻ dữ liệu ẩn danh (tự chọn) để cải thiện gợi ý AI. Khi bật gợi ý AI, VIMEK hỏi bạn có muốn chia sẻ không; mặc định là không. Nếu đồng ý, VIMEK đếm trên máy từ và cụm từ hay dùng, lỗi gõ hay sửa, gợi ý bạn chọn và thói quen gõ, rồi mỗi ngày gửi một gói thống kê. Không bao giờ gửi đoạn văn bạn gõ, mật khẩu, số, email, địa chỉ web hay tên ứng dụng. Trong Cài đặt > Chung có thêm mục "Chia sẻ dữ liệu ẩn danh" để bật hoặc tắt, xem gói sắp gửi và xoá dữ liệu đã gửi. Chi tiết: [docs/data-sharing.md](docs/data-sharing.md) và [chính sách quyền riêng tư](https://vimek.vn/privacy.html).

## 1.2.0 (2026-12-03)

- Gói x64 không còn kèm server gợi ý bằng Python: gợi ý chỉ chạy ngay trong VIMEK (Rust + ONNX Runtime). Gói nhỏ hơn, không còn Python, NumPy hay PyInstaller.
- Bảng điều khiển cho biết gợi ý AI có chạy được không: "Sẵn sàng", hoặc tên các tệp model/ONNX Runtime bị thiếu cạnh VIMEK; bản x86 ghi rõ là không kèm model.
- Gợi ý AI không chạy trong ô nhập mật khẩu: những gì gõ vào đó không được gửi cho model, không hiện gợi ý và không được ghi vào lịch sử học. Ô mật khẩu Win32 được nhận ra ngay khi gõ; ô mật khẩu trong trình duyệt và ứng dụng hiện đại được nhận ra qua UI Automation.

## 1.1.1 (2026-12-03)

- Gợi ý AI: dấu câu gõ liền trong cụm không còn làm mất cụm: `xinchao,toilaGia` → `xin chào, tôi là Gia` (model tự thêm dấu cách sau dấu câu và giữ chữ hoa).

## 1.1.0 (2026-12-03)

- Gợi ý AI: chọn một gợi ý xong VIMEK tự gõ thêm dấu cách để gõ tiếp; nếu phím ngay sau đó là dấu câu (`.` `,` `;` `:` `!` `?` `)`…) thì dấu câu thay vào chỗ dấu cách đó (`xin chào.` thay vì `xin chào .`). Lỡ bấm Space ngay sau khi chọn thì không bị thành hai dấu cách.
- Gợi ý AI: "Việt Nam" được viết hoa trong ô gợi ý và khi gõ vào (`yeuvietnam` → `yêu Việt Nam`).
- Gợi ý AI: sửa lỗi model nhận chữ `w` thành `ww`. Với Telex, `w` đứng đầu là `ư` nên muốn có chữ `w` phải gõ `ww`; nay model đọc đúng chữ trên màn hình khi cụm chưa có dấu.

## 1.0.0 (2026-12-03)

- Gợi ý dấu bằng AI chạy thẳng trong VIMEK (Rust + ONNX Runtime 1.24), không cần server Python: gõ liền không dấu, không cách (`xinchao` → `xin chào`, `homnaytroidepqua` → `hôm nay trời đẹp quá`), mỗi gợi ý vài chục mili giây. Bản x64 kèm ONNX Runtime và bộ model OmniIME mới; server Python đi kèm chỉ còn là đường dự phòng khi backend native không khởi động được.
- Bộ model gợi ý mới thay cho bộ cũ. Gói x64 lớn hơn vì model lớn hơn và có thêm ONNX Runtime.
- Phiên bản 1.0.0: từ bản này VIMEK tăng số theo SemVer cho bản ổn định (xem CONTRIBUTING).

## 0.3.0 (2026-12-02)

- Windows: VIMEK được viết lại hoàn toàn bằng Rust, độc lập, không còn dùng mã nguồn OpenKey. Engine gõ mới được viết từ quy tắc chính tả tiếng Việt và đặc tả hành vi riêng, không dịch từ mã nguồn khác.
- Windows: một tệp `VIMEK.exe` duy nhất. Phần chạy thường trú (hook bàn phím, khay hệ thống) rất nhẹ; bảng điều khiển là cửa sổ riêng, mở khi cần.
- Windows: bảng điều khiển mới, thống nhất, theo giao diện sáng/tối của hệ thống, gồm các trang Chung, Gõ phím, Gõ tắt, Chuyển mã, Ứng dụng, Thông tin. Bỏ các hộp thoại cũ Nâng cao, Gõ tắt, Chuyển mã, Giới thiệu.
- Gõ: Telex, VNI, Simple Telex 1 và 2; bỏ dấu tự do; kiểm tra chính tả và tự khôi phục phím khi gõ tiếng Anh (`windows`, `what`…); đặt dấu kiểu cũ hoặc mới; Quick Telex, phụ âm đầu/cuối nhanh; tự viết hoa đầu câu; Esc khôi phục chữ vừa gõ; Backspace qua dấu cách sửa tiếp được từ trước đó.
- Bảng mã: Unicode, Unicode tổ hợp, CP1258, TCVN3, VNI Windows; chuyển mã thêm VIQR, đổi hoa thường và bỏ dấu. Phím tắt chuyển mã clipboard.
- Gõ tắt với nhập/xuất tệp văn bản; danh sách ứng dụng luôn gõ tiếng Anh; nhớ chế độ theo ứng dụng; phím chuyển Ctrl+Alt, Ctrl+Shift hoặc tuỳ chỉnh.
- Cài đặt lưu ở `%APPDATA%\VIMEK\settings.json`. Tệp hỏng được giữ lại thành `settings.json.bak`. Cài đặt của bản 0.2 không được chuyển sang.
- VIMEK chỉ còn bản Windows: ngừng bản macOS và Linux, gỡ khỏi mã nguồn, CI và website.
- Toàn bộ dự án chuyển sang giấy phép PolyForm Noncommercial 1.0.0 (công khai mã nguồn, chỉ dùng cho mục đích phi thương mại); không còn mã OpenKey nên không còn GPL-3.0.

## 0.2.0 (2026-11-26)

- Windows x64: kèm sẵn server gợi ý dấu bằng AI (thư mục `suggest`). VIMEK tự chạy server khi bật Gợi ý dấu bằng AI và tắt khi tắt gợi ý hoặc thoát; không cần cài Python hay tự chạy server. Model chạy trên máy bằng onnxruntime. Nếu cổng 8765 đã có server, VIMEK dùng server đó. Bản x86 chưa có server kèm theo.
- Đánh số phiên bản theo SemVer thay cho chuỗi `0.1.0-alpha.N`: thêm tính năng tăng số giữa, chỉ sửa lỗi tăng số cuối (xem CONTRIBUTING).

## 0.1.0-alpha.13

- Space không còn tự nhận gợi ý số 1: chỉ gõ dấu cách; chọn gợi ý bằng phím 1-5.
- Gợi ý dấu bằng AI nhận cả cụm gõ liền không dấu cách (`homnaytroidepqua` -> `hôm nay trời đẹp quá`): server trả về cả cụm có dấu và dấu cách, phím số thay cả cụm. VIMEK gửi kèm các phím đã bấm vì engine Telex có thể hiểu nhầm chữ trong cụm gõ liền là dấu.

## 0.1.0-alpha.12

- Gợi ý dấu bằng AI chỉ áp dụng cho từ đang gõ (từ đầu câu hoặc sau dấu cách); các từ trước không bị sửa, và từ đã gõ dấu bằng Telex không được gợi ý.
- Ô gợi ý tìm vị trí con trỏ qua UI Automation trước (trình duyệt, Office), việc tìm chạy ở luồng nền.

## 0.1.0-alpha.11

- Windows: thêm nút bật/tắt Gợi ý dấu bằng AI (thử nghiệm) ngay trên bảng điều khiển, dưới Phím chuyển Việt/Anh; vẫn có trong menu tray.
- Website: ảnh bảng điều khiển mới và giới thiệu gợi ý dấu bằng AI.

## 0.1.0-alpha.10

- Windows: thêm gợi ý dấu bằng AI (thử nghiệm, tắt mặc định), chạy song song với Telex: Space nhận gợi ý 1, phím 1-5 chọn gợi ý, Esc giữ chữ đã gõ. Model chạy ở server gợi ý cục bộ.

## 0.1.0-alpha.9

- Tăng chiều cao chữ V/E ở tray Windows khoảng 42%, giữ viền trắng và nền trong suốt.
- Mặc định dùng một chế độ Việt/Anh chung cho các ứng dụng trên Windows; vẫn có thể bật nhớ chế độ riêng trong Nâng cao.
- Thêm chế độ chẩn đoán trạng thái gõ và cập nhật tray, không ghi nội dung phím gõ.

## 0.1.0-alpha.8

- Giới hạn thời gian chờ IME trên Windows; xử lý phím chuyển Việt/Anh trước khi hỏi trạng thái IME của ứng dụng.
- Đưa cập nhật cửa sổ và lưu chế độ ra khỏi callback bàn phím; gộp các yêu cầu cập nhật tray liên tiếp và gửi lại trạng thái sau khi đổi chế độ.
- Không áp dụng mẹo sửa gợi ý trình duyệt cho cửa sổ Unity, gồm Goose Goose Duck.
- Xử lý phím thật có thông tin bổ sung từ driver bàn phím; bỏ qua các sự kiện phím được phần mềm gửi vào.

## 0.1.0-alpha.7

- Sửa đồng bộ chế độ Việt/Anh và biểu tượng tray trên Windows; thử lại khi Shell chưa sẵn sàng và khôi phục từ trạng thái hiện tại khi Explorer khởi động lại.
- Đưa cập nhật tray ra khỏi callback bàn phím để phím chuyển không phải chờ Explorer.
- Sửa nhớ chế độ theo ứng dụng lấy nhầm bit bảng mã; giữ chế độ khi taskbar hoặc cửa sổ VIMEK nhận focus.

## 0.1.0-alpha.6

- Thêm bản Linux với engine IBus, Unicode, Telex, VNI và hai biến thể Simple Telex.
- Giao diện cài đặt GTK theo sáng/tối hệ thống, biểu tượng V/E viền mảnh, lựa chọn Ctrl+Alt hoặc Ctrl+Shift và âm thanh khi chuyển chế độ.
- Giữ riêng trạng thái ô nhập liệu, xử lý preedit và Backspace, giữ chữ khi đổi focus và bỏ qua trường mật khẩu.
- Thêm gói `.deb` amd64, hướng dẫn Linux, kiểm thử IBus/GTK và nút tải trên website.

## 0.1.0-alpha.5

- Thu gọn bảng điều khiển trên Windows và macOS: bỏ tên ngôn ngữ lặp lại ở đầu cửa sổ, đưa biểu tượng V/E viền mảnh sang bên phải, cùng hàng với VIMEK.

## 0.1.0-alpha.4

- Bấm nút phím chuyển trên Windows để đổi giữa Ctrl+Alt và Ctrl+Shift, áp dụng ngay và giữ lựa chọn âm thanh.
- Thay hai tùy chọn chính tả và nhớ chế độ theo ứng dụng trong bảng điều khiển bằng Chạy với quyền Admin và Khởi động cùng Windows. Hai tùy chọn cũ vẫn có trong Nâng cao.
- Dùng chung cấu hình hệ thống giữa bảng điều khiển và Nâng cao; hủy UAC không đóng VIMEK.
- Sửa khởi động cùng Windows với đường dẫn chứa dấu cách hoặc ký tự tiếng Việt.

## 0.1.0-alpha.3

- Sửa tab Thông tin bị cắt nội dung và nút Giấy phép & nguồn gốc do dùng đơn vị kích thước khác với cửa sổ Nâng cao.
- Hiển thị đầy đủ tên nút và giữ các tùy chọn trong tab nằm trong vùng hiển thị.

## 0.1.0-alpha.2

- Sửa vùng Điều khiển trong Nâng cao bị trắng và che các tùy chọn kiểu gõ, bảng mã, phím chuyển, âm thanh và chế độ Việt/Anh.
- Sửa khung nhóm tùy chọn trong Chuyển mã, kể cả sau khi cửa sổ vẽ lại hoặc đổi giao diện sáng/tối.
- README tiếng Anh và tiếng Việt; landing page có nút tải cho Windows và macOS.
- Sửa hiển thị dấu tiếng Việt trên website bằng font đi kèm.

## 0.1.0 — Alpha

- Telex, VNI và hai biến thể Simple Telex.
- Bảng điều khiển tự theo chế độ sáng/tối của hệ điều hành.
- Cửa sổ Nâng cao, Gõ tắt, Chuyển mã và Giới thiệu dùng cùng chế độ sáng/tối.
- Sửa lỗi các tùy chọn trong Nâng cao bị mất sau khi chuyển tab hoặc vẽ lại cửa sổ.
- Biểu tượng V/E trong suốt, hỗ trợ DPI cao và Retina.
- Phím chuyển Ctrl+Alt trên Windows, Control+Option trên macOS.
- Giữ một phím và bấm phím còn lại để chuyển Việt/Anh nhiều lần.
- Âm thanh hệ thống khi chuyển thủ công, với tùy chọn tắt âm thanh.
- Kiểm tra chính tả, gõ tắt, nhớ chế độ theo ứng dụng và chuyển mã văn bản.
