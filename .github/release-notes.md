VIMEK là bộ gõ tiếng Việt do GrazT phát triển, viết bằng Rust.

**Bản này (1.15.0): tích hợp Continual Evolution v2, định dạng bảng từ `VMCL v4`, học 1-shot và tự sửa sai cục bộ trên máy, cùng nâng cấp thống kê ẩn danh Schema 2.**

- Nâng cấp lõi suy luận `vimek-onnx` hỗ trợ định dạng **`VMCL v4`** (`collocations.bin` đồng bộ hoàn toàn với `OmniIME v8` `suggest-models-7` `VMCL v3` và `v1/v2`, bảo toàn bảng xác suất Kneser-Ney / `b_prior` / `plain_hash_stats`, đồng thời mở rộng bảng ID ảo OOV `ext_vocab` để tiếp nhận từ vựng mới ngoài kho chuẩn mà không phải huấn luyện lại từ đầu).
- Học 1-shot và tự sửa sai ngay trên máy trong `vimek-core` & `vimek-onnx` (`record_override`, `retract_choice`, đồng bộ từ vựng OOV chuẩn hóa NFC qua hỗn hợp Dirichlet, tiêm ứng viên ghim trước beam tìm kiếm mà giữ nguyên dấu câu cuối cụm).
- Nâng cấp chia sẻ thống kê ẩn danh **Schema 2** (`TERMS_VERSION = 2` trong `vimek-insights` & `vimek-windows`), bổ sung nhóm `overrides` ghi nhận ca sửa/bỏ qua gợi ý và tiêu chí đa dạng người dùng `N_eff ≥ 3,5` chống nhiễu/sybil phía máy chủ; người dùng đã bật chia sẻ ở phiên bản trước sẽ được hỏi đồng ý lại trước khi gửi gói Schema 2.

**Từ 1.14.0: bộ gợi ý AI OmniIME v8 (`suggest-models-7`) với bảng thống kê đa tầng `VMCL v3`, giải mã mạng âm tiết cực đại biên + `A*` và hỗ trợ dấu câu cuối cụm.**

- Nâng cấp gói gợi ý AI đi kèm bản Windows `x64` (và macOS `arm64`) lên **OmniIME v8** (`suggest-models-7`: `ds-boundary-v5` gỡ ràng buộc âm đầu giả `gi-` và chặn tách nhầm nguyên âm đôi, `ds-tagger-v8-sfcrf` 12 tầng kết hợp `SF-CRF` `sf_rank=16` + curriculum 5 góc nhìn cho cụm ngắn `short_span`, và `ds-syllable-lm-v8` 6 tầng / `max_len=128` / 32k từ vựng kèm bảng nhị phân `collocations.bin` thế hệ `VMCL v3` tích hợp xác suất Kneser-Ney + cân bằng đa miền `b_prior`, đóng gói INT8 ~92 MB) đồng bộ `1:1` trong lõi `vimek-onnx` hoàn toàn không gắn cứng danh sách từ:
  - Bao phủ tự nhiên cả cụm danh/động từ cụ thể đời thường, phát ngôn ngắn kèm dấu câu cuối (`muitoi?` → `múi tỏi?`, `toichua?` → `tội chưa?`), các phương án đa nghĩa mạch lạc (`daden` → `đã đến` / `da đen`, `camonvidaden` → `cảm ơn vì đã đến` / `cảm ơn vì da đen`, `cungco` → `củng cố`), danh từ chỉ định đơn và đối xứng (`conga` → `cổng a`, `divaoconga` → `đi vào cổng a`, `congacanhcongb` → `cổng a cạnh cổng b`), cùng câu dài pha tiếng Anh hoặc nuốt phụ âm ranh giới (`vietiep` → `viết tiếp`, `captionayduocvietmakhongcantelexhayvni` → `caption này được viết mà không cần telex hay vni`).
  - Đạt bước nhảy vọt trên tập văn bản ngoài miền `external` (`14,000` câu: `EM@1 = 68.41%`, tăng `+4.33%` so với 1.13.0; `EM@3 = 75.41%`; `word_acc = 97.84%`, `CER = 0.77%`), `EM@1 = 84.8%` (`elastic_recall = 92.4%`) trên luồng gõ cụm có ngữ cảnh, và nâng cấp học thói quen cục bộ theo tiền tố/hậu tố con.

**Từ 1.13.0: kiến trúc `SF-CRF` cấp âm tiết và bảng kết hợp từ nhị phân.**

- Bổ sung trường ngẫu nhiên song tuyến cấp âm tiết `SF-CRF` `sf_rank=16`, đầu dự đoán viết hoa danh từ chỉ định hậu tố và suy luận batch đơn lần trong `vimek-onnx`.

**Từ 1.12.0 – 1.12.1: sửa khung đen Bảng điều khiển khi thiếu OpenGL (ưu tiên DirectX 12), giữ viết tắt có `đ` và sửa thanh địa chỉ trình duyệt.**

- Bảng điều khiển trên Windows giờ ưu tiên vẽ bằng DirectX 12 (tự dùng bộ vẽ phần mềm WARP trên máy ảo/Remote Desktop hoặc máy thiếu driver GPU) và lùi về OpenGL khi cần.
- Sửa lỗi giữ nguyên chữ viết tắt phụ âm có `đ` (`ddc` → `đc`, `ddk` → `đk`, `ddt` → `đt`, `dds` → `đs`) khi bật kiểm tra chính tả và xử lý triệt để hiện tượng lặp chữ trên thanh địa chỉ trình duyệt khi vừa chuyển tiêu điểm.

**Từ 1.11.0: bổ sung mã nguồn đầy đủ cho macOS và tách lớp giao diện/cài đặt dùng chung (`vimek-desktop`).**

- Thêm bộ gõ VIMEK cho macOS (`crates/vimek-macos`, `crates/vimek-macos-ime`) chia sẻ chung lõi gõ `vimek-core`, gợi ý AI `vimek-onnx`, thống kê ẩn danh `vimek-insights` và Bảng điều khiển 6 trang (`vimek-desktop`) với bản Windows (hỗ trợ song song móc phím `CGEventTap` và tuỳ chọn `InputMethodKit`, gợi ý AI cục bộ cho Apple Silicon, bảo vệ mật khẩu/terminal và script build `.dmg`/`.zip`). Gói cài đặt macOS dựng sẵn sẽ được phát hành ở đợt sau; bản phát hành này tiếp tục đóng gói sẵn Windows `x64` và `x86` kèm mã nguồn.

**Từ 1.10.0 – 1.10.1: bộ trọng số gợi ý AI OmniIME v5 Max và sửa lỗi thanh địa chỉ trình duyệt / TSF.**

- Gói Windows x64 giờ kèm sẵn bộ model **OmniIME v5 Max** (`suggest-models-4`: `ds-boundary-v3` hiểu ngữ cảnh có dấu và chữ viết tắt phổ biến, `ds-tagger-v3-crf` 12 tầng kèm CRF 30x30, và mô hình ngôn ngữ âm tiết `ds-syllable-lm-v5` 8 tầng / 32k từ vựng hội thoại đa lĩnh vực). Cải thiện rõ độ chính xác tách từ và đặt dấu trên câu dài, cụm nhập nhằng (`dùng ở đây` / `đứng ở đấy`) và văn phong trò chuyện hàng ngày (`ko`, `đc`, `vs`, `ib`...).

**Từ 1.9.0 – 1.9.1: gợi ý AI co giãn đa trang, học thói quen gõ trên máy, Telex đơn giản, chuyển mã tệp và nhập gõ tắt.**

- Danh sách gợi ý AI co giãn động `0..32` ứng viên theo độ mơ hồ (ẩn gợi ý rác khi câu đã rõ nghĩa hoặc gõ tiếng Anh, mở rộng nhiều trang cho từ đa nghĩa; dùng `PgDn` / `PgUp` để lật trang).
- Học thói quen gõ liên tục ngay trên máy (**Cài đặt > Chung > Học thói quen gõ trên máy**, lưu cục bộ tại `%LOCALAPPDATA%\VIMEK\suggest-history.json`, tự chặn tuyệt đối ở ô mật khẩu và cửa sổ terminal).
- Thêm tuỳ chọn **Kiểu Telex** (`Telex`, `Telex đơn giản 1`, `Telex đơn giản 2`), chuyển mã trực tiếp tệp văn bản (`.txt`, `.rtf`, `.csv`, `.srt`, `.md`, `.html`...), và nhập tệp gõ tắt từ **EVKey**, **UniKey**, **OpenKey**, **GoTiengViet**.

**Từ 1.8.0: tuỳ chọn tích hợp IME (TSF) và chặn gợi ý mật khẩu trong terminal.**

- Tuỳ chọn mới trong Cài đặt > Gõ phím > "Tích hợp IME (TSF)" (`VIMEK-IME64.dll`, `VIMEK-IME32.dll`), bộ gõ móc phím chuẩn vẫn là mặc định: soạn thảo trực tiếp tại con trỏ (gạch chân tuỳ chọn) và lấy vị trí ô nhập liệu trong ứng dụng cũng như khung chat game hỗ trợ IME/IMM32 để bảng gợi ý AI bám sát chỗ đang gõ; tự lùi về bộ gõ thường với ứng dụng UWP hoặc game chặn DLL chưa ký số.
- Sửa lỗi gợi ý AI hiện khi gõ mật khẩu trong terminal (Windows Terminal, PowerShell, CMD, terminal trong IDE): chặn ngay khi thấy dấu nhắc mật khẩu hoặc chữ bị ẩn/không đọc được, và không thu thập chia sẻ dữ liệu ẩn danh trong terminal.
- Trang web giới thiệu mới song ngữ Việt/Anh tại [dinhgia2106.github.io/VIMEK](https://dinhgia2106.github.io/VIMEK/).

**Từ 1.7.0 – 1.7.2: năm kiểu gõ, có kiểu gõ không dấu để AI thêm dấu.**

- Kiểu gõ giờ có năm lựa chọn, ở Cài đặt > Chung và menu khay: AI, Telex + AI, VNI + AI, Telex, VNI.
- Kiểu "AI" mới: gõ không dấu như bàn phím tiếng Anh, AI gợi ý chữ có dấu (`xinchao` → `xin chào`), bấm 1–5 để chọn. Gõ tắt vẫn chạy.
- Công tắc "Gợi ý dấu bằng AI" riêng được gộp vào kiểu gõ. Cài đặt cũ vẫn giữ nguyên: đang bật gợi ý thì hiện là Telex + AI hoặc VNI + AI. Simple Telex không còn trong danh sách, nhưng ai đang dùng vẫn gõ như cũ cho đến khi chọn kiểu khác.
- Sửa lỗi League of Legends và các game MOBA: bấm chuột phải để di chuyển lúc đang chat không còn làm mất gợi ý AI hay đảo trạng thái khung chat.
- Bản x64 kèm sẵn các tệp Visual C++ Runtime mà ONNX Runtime cần, không phải tự cài thêm.
- Sửa lỗi thỉnh thoảng kẹt phím W và giúp gợi ý AI trong game hiện ngay không còn trễ.

**Từ 1.6.0: chơi game không còn bị cấn chữ ư.**

- Chế độ game: trong game, phím chữ bạn bấm luôn đến thẳng game nên W/A/S/D di chuyển bình thường, không còn bị biến thành `ư`. VIMEK sửa chữ ngay sau phím, nên khung chat trong game vẫn gõ tiếng Việt như cũ (`w` → `ư`, `dduwowngf` → `đường`). Giữ phím để chạy hay bấm Esc thì phím đi thẳng vào game.
- Bật sẵn cho các game phổ biến: League of Legends, Valorant, CS2, Dota 2, PUBG, Fortnite, Apex Legends, Overwatch, Genshin Impact, Honkai: Star Rail, FC Online, Đột Kích, Roblox, Minecraft (Windows), GTA V… Game khác thì thêm tên tệp trong Cài đặt > Ứng dụng > Chế độ game; tắt danh sách có sẵn bằng công tắc "Tự nhận các game phổ biến".
- Gợi ý AI chạy được trong khung chat của game: bấm Enter (hoặc Shift+Enter, hay `/` trong Roblox, Minecraft) để mở chat rồi gõ như bình thường. Lúc đang chơi không có gợi ý, nên các phím số vẫn dành cho game. Bảng gợi ý hiện cạnh con trỏ chuột; nếu game để Fullscreen che mất bảng, hãy chọn chế độ Borderless (Không viền) hoặc Cửa sổ.

**Từ 1.5.0: gợi ý AI cho kiểu gõ VNI.**

- Gợi ý AI hỗ trợ VNI với bảng mã Unicode. Dùng F1–F5 để chọn gợi ý; các phím số vẫn dùng để gõ dấu như bình thường. Telex tiếp tục chọn bằng phím 1–5.
- Bảng gợi ý hiển thị phím chọn tương ứng. Khi kết quả đang cập nhật hoặc không có mục tương ứng, phím F1–F5 không lọt xuống ứng dụng để mở trợ giúp hay tải lại trang.

**Từ 1.4.0: tự cập nhật.**

- VIMEK kiểm tra bản mới trên GitHub mỗi ngày một lần và báo ở khay hệ thống. Bấm "Cập nhật ngay" trong Cài đặt > Thông tin: VIMEK tải gói, kiểm tra SHA-256, thay file rồi tự mở lại; có lỗi thì giữ nguyên bản cũ. Tắt bằng công tắc "Tự kiểm tra bản mới mỗi ngày".
- Từ 1.3.0 trở về trước chưa có tính năng này: cập nhật lên 1.4.0 bằng tay một lần (tải gói, giải nén đè lên thư mục cũ), các bản sau VIMEK tự lo.
- Model gợi ý AI dùng giấy phép PolyForm Noncommercial 1.0.0 như mã nguồn VIMEK, kèm ghi nguồn dữ liệu huấn luyện WanJuan-Vietnamese (CC BY 4.0).

**Từ 1.3.0: cùng làm gợi ý AI tốt hơn (tự chọn).**

- Khi bật gợi ý AI, VIMEK hỏi bạn có muốn chia sẻ số liệu thống kê ẩn danh để cải thiện model không. Mặc định là không; gợi ý AI hoạt động như nhau dù bạn chọn gì.
- Nếu đồng ý, VIMEK chỉ gửi số đếm, mỗi ngày một lần: từ và cụm từ hay dùng, lỗi gõ hay sửa, gợi ý bạn chọn, thói quen gõ. Không bao giờ gửi đoạn văn bạn gõ, mật khẩu, số, email, địa chỉ web hay tên ứng dụng.
- Cài đặt > Chung > "Chia sẻ dữ liệu ẩn danh": bật hoặc tắt, xem đúng gói sắp gửi, xoá dữ liệu đã gửi. Chi tiết trong [chính sách quyền riêng tư](https://dinhgia2106.github.io/VIMEK/privacy.html).

**Từ 1.2.0: gọn hơn, an toàn hơn.**

- Gói x64 không còn kèm server Python: gợi ý chỉ chạy ngay trong VIMEK qua ONNX Runtime. Gói nhỏ hơn, không còn Python, NumPy hay PyInstaller.
- Bảng điều khiển cho biết gợi ý AI có sẵn sàng không, và nếu thiếu tệp thì thiếu tệp nào.
- Những gì gõ vào ô nhập mật khẩu không được gửi cho model, không hiện gợi ý và không được ghi vào lịch sử học. Ô mật khẩu Win32 được nhận ra ngay khi gõ; ô mật khẩu trong trình duyệt và ứng dụng hiện đại được nhận ra qua UI Automation. Gõ Telex trong ô mật khẩu vẫn như cũ.

**Từ 1.1.1: gõ liền cả dấu câu.**

- Gợi ý AI nhận cả dấu câu gõ liền trong cụm: `xinchao,toilaGia` → `xin chào, tôi là Gia`. Trước đây dấu phẩy làm mất phần đã gõ trước nó.

**Từ 1.1.0: chọn gợi ý rồi gõ tiếp, mượt hơn.**

- Chọn một gợi ý xong, VIMEK tự gõ thêm dấu cách để bạn gõ tiếp. Gõ dấu câu (`.` `,` `;` `:` `!` `?` `)`) ngay sau đó thì dấu câu thay vào chỗ dấu cách: `xin chào.` chứ không phải `xin chào .`. Lỡ bấm Space thì cũng không thành hai dấu cách.
- "Việt Nam" được viết hoa trong gợi ý và khi gõ vào: `yeuvietnam` → `yêu Việt Nam`.
- Sửa lỗi model đọc chữ `w` thành `ww` (với Telex, muốn có chữ `w` thì gõ `ww`); nay model đọc đúng chữ đang hiện trên màn hình.

**Gợi ý dấu bằng AI chạy ngay trong VIMEK** (từ 1.0.0):

- Gõ liền không dấu, không cách rồi chọn gợi ý bằng phím 1-5 (Telex) hoặc F1-F5 (VNI): `xinchao` → `xin chào`, `homnaytroidepqua` → `hôm nay trời đẹp quá`. Esc giữ chữ đã gõ.
- Model chạy thẳng trong VIMEK qua ONNX Runtime, mỗi gợi ý vài chục mili giây, không cần server hay Python và không gửi gì ra ngoài.
- Bộ model OmniIME mới: tách từ (boundary v2), gắn dấu (tagger large) và mô hình ngôn ngữ âm tiết.
- Bật trong bảng điều khiển, mục "Gợi ý dấu và tách từ" (tắt mặc định). Chỉ có ở bản x64.
- Vẫn đầy đủ những gì có từ 0.3.0: Telex, VNI, Simple Telex; kiểm tra chính tả giữ nguyên chữ tiếng Anh; 5 bảng mã và chuyển mã; gõ tắt; nhớ chế độ theo ứng dụng; bảng điều khiển sáng/tối.

Tải bản x64 hoặc x86 phù hợp với máy, giải nén **cả thư mục** (giữ thư mục `suggest`, `onnxruntime.dll`, `VIMEK-IME*.dll` và các file đi kèm cạnh VIMEK64.exe) rồi chạy VIMEK. Chọn bàn phím ENG và tắt các bộ gõ tiếng Việt khác trước khi dùng.

VIMEK hiện chưa có chữ ký số nên Windows có thể hiện cảnh báo bảo mật.

VIMEK dùng giấy phép PolyForm Noncommercial 1.0.0 (công khai mã nguồn, chỉ dùng cho mục đích phi thương mại). Gói x64 kèm giấy phép của ONNX Runtime, dữ liệu Unicode và bộ model. Mã nguồn tương ứng và SHA256SUMS được đính kèm.
