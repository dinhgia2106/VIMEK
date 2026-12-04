// Copyright (C) 2026 GrazT. SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Localized static content for VIMEK website pages (Vietnamese at / and English at /en/).

export const SITE_CONTENT = {
  vi: {
    lang: "vi",
    locale: "vi_VN",
    alternateLocale: "en_US",
    ogImagePath: "assets/og-vi.png",
    ogImageAlt: "Giao diện minh hoạ VIMEK gợi ý thêm dấu và tách từ tiếng Việt bằng AI",
    meta: {
      title: "VIMEK — Bộ gõ tiếng Việt có AI gọn nhẹ cho Windows",
      description:
        "Tải VIMEK: bộ gõ tiếng Việt thế hệ mới viết bằng Rust cho Windows 10 và 11. Hỗ trợ AI gõ không dấu không cách offline, Telex, VNI, chế độ Game không lỗi W/A/S/D.",
      ogTitle: "VIMEK — Bộ gõ tiếng Việt có AI gọn nhẹ cho Windows",
      ogDescription:
        "Gõ liền không dấu, nhận gợi ý ngay trên máy không cần mạng. Đầy đủ Telex, VNI, kiểm tra chính tả giữ từ tiếng Anh và chế độ Game an toàn W/A/S/D.",
      keywords:
        "VIMEK, bộ gõ tiếng Việt, bộ gõ tiếng Việt AI, gõ tiếng Việt không dấu, bộ gõ tiếng Việt Windows 11, bộ gõ chơi game WASD, Telex, VNI, thay thế Unikey, Rust",
    },
    releaseChannel: {
      alpha: "Bản thử nghiệm (Alpha)",
      stable: "Bản ổn định",
    },
    nav: {
      skip: "Đi đến nội dung",
      navigationAria: "Điều hướng chính",
      languageAria: "Ngôn ngữ",
      navAi: "Gợi ý AI",
      navFeatures: "Tính năng",
      navDownload: "Tải về",
      navFaq: "Hỏi đáp",
      themeDark: "Chuyển sang giao diện tối",
      themeLight: "Chuyển sang giao diện sáng",
    },
    hero: {
      headline: "Bộ gõ tiếng Việt với AI gọn nhẹ cho Windows.",
      lead: "Gõ liền không dấu, nhận gợi ý có dấu và tách từ ngay khi gõ — chạy hoàn toàn offline trên máy tính phổ thông. Đầy đủ Telex, VNI, kiểm tra chính tả thông minh và chế độ Game không lỗi W/A/S/D.",
      downloadWindows: "Tải cho Windows",
      seeHow: "Xem ví dụ",
      fine: "Windows 10 và 11 · Viết bằng Rust · Miễn phí cho mục đích phi thương mại",
      demoLabel: "Minh hoạ gõ tiếng Việt bằng AI",
      demoTitle: "Không tên — Notepad",
      demoKeysHtml:
        "<kbd>1</kbd>–<kbd>5</kbd> chọn gợi ý (Telex/AI) hoặc <kbd>F1</kbd>–<kbd>F5</kbd> (VNI + AI) · <kbd>Esc</kbd> giữ chữ đã gõ · <kbd>Space</kbd> vẫn là dấu cách",
    },
    ai: {
      title: "Gõ không dấu, chọn câu có dấu.",
      lead: "Model AI tích hợp sẵn tự động thêm dấu và tách từ trong lúc bạn gõ. Chỉ cần bấm phím số để chọn phương án đúng.",
      steps: [
        {
          title: "Gõ không dấu",
          body: "Bạn có thể gõ liền nhiều từ như bàn phím tiếng Anh, không cần đặt dấu hay dấu cách.",
          sampleHtml: "homnaytroidepqua",
        },
        {
          title: "Xem gợi ý có dấu",
          body: "VIMEK tách từ và hiển thị các cách viết có dấu tiếng Việt ngay cạnh con trỏ.",
          sampleHtml: "hôm nay trời đẹp quá",
        },
        {
          title: "Bấm phím để chọn",
          body: "Dùng phím 1–5 (chế độ AI, Telex + AI) hoặc F1–F5 (VNI + AI). Esc giữ chữ gốc, Space gõ dấu cách.",
          sampleHtml: "<kbd>1</kbd> <kbd>2</kbd> <kbd>3</kbd> <kbd>4</kbd> <kbd>5</kbd>",
        },
      ],
      facts: [
        {
          title: "Model AI gọn nhẹ (Rust + ONNX)",
          body: "Chạy mượt trên CPU máy tính phổ thông trong vài chục mili giây, không cần card đồ hoạ rời.",
        },
        {
          title: "Gợi ý ngay khi đang gõ",
          body: "Hiện danh sách gợi ý trực tiếp trong trình duyệt, chat, Word hay khung chat game mà không cần chuyển cửa sổ.",
        },
        {
          title: "100% offline & bảo mật",
          body: "Model chạy ngay trên máy bạn, không cần mạng hay tài khoản; tự động tắt gợi ý ở ô mật khẩu và terminal.",
        },
      ],
      setup:
        "VIMEK cung cấp 5 kiểu gõ: AI (gõ không dấu hoàn toàn), Telex + AI, VNI + AI, Telex và VNI (bản Windows x64, bảng mã Unicode). Khi dùng VNI + AI, các phím F1–F5 dùng để chọn gợi ý để phím số 1–9 vẫn gõ dấu bình thường.",
      familiar:
        "Có thể chuyển đổi nhanh giữa 5 kiểu gõ hoặc tắt gợi ý AI bất cứ lúc nào từ Bảng điều khiển hoặc biểu tượng V/E ở khay hệ thống.",
    },
    features: {
      title: "Bộ gõ tiếng Việt đầy đủ cho công việc và chơi game.",
      lead: "Được viết mới hoàn toàn bằng Rust dựa trên quy tắc chính tả tiếng Việt, nhẹ tài nguyên và khắc phục các lỗi khó chịu của bộ gõ truyền thống.",
      items: [
        {
          title: "Chế độ Game an toàn W/A/S/D",
          body: "Bật sẵn cho các game phổ biến như League of Legends, Valorant, CS2, Dota 2, PUBG, Fortnite, Genshin Impact, Roblox và cho phép thêm file .exe tuỳ chọn. Phím chữ đi thẳng vào game để W/A/S/D di chuyển bình thường mà không bị kẹt phím, còn khung chat vẫn gõ tiếng Việt.",
        },
        {
          title: "Kiểm tra chính tả giữ nguyên tiếng Anh",
          body: "Tự nhận diện cấu trúc âm tiết tiếng Việt để không làm hỏng các từ tiếng Anh hoặc mã lệnh như windows, what, framework khi đang bật chế độ gõ tiếng Việt.",
        },
        {
          title: "Telex, VNI và bỏ dấu linh hoạt",
          body: "Bỏ dấu ở bất kỳ vị trí nào trong từ, hỗ trợ đặt dấu kiểu cũ hoặc kiểu mới (hòa / hoà), Quick Telex, gõ nhanh phụ âm đầu/cuối, tự viết hoa đầu câu và bấm Esc để khôi phục phím gốc.",
        },
        {
          title: "Đa bảng mã và chuyển mã clipboard",
          body: "Hỗ trợ Unicode dựng sẵn, Unicode tổ hợp, CP1258, TCVN3 (ABC) và VNI Windows; kèm công cụ chuyển mã văn bản (gồm VIQR), đổi chữ hoa/thường, bỏ dấu và phím tắt chuyển mã nhanh trên clipboard.",
        },
        {
          title: "Gõ tắt và nhớ chế độ theo ứng dụng",
          body: "Quản lý bảng gõ tắt (nhập/xuất tệp), tự nhớ trạng thái Việt/Anh riêng cho từng ứng dụng, danh sách ứng dụng luôn gõ tiếng Anh và phím chuyển nhanh Ctrl+Alt, Ctrl+Shift hoặc tự chọn.",
        },
        {
          title: "Gọn nhẹ, tự theo sáng/tối & cập nhật SHA-256",
          body: "Giao diện bảng điều khiển sắc nét trên màn hình DPI cao, tự đổi theo chế độ sáng/tối của Windows, tích hợp tuỳ chọn IME (TSF) và tự kiểm tra cập nhật hàng ngày có xác thực mã băm SHA-256.",
        },
      ],
    },
    download: {
      title: "Tải VIMEK cho Windows",
      lead: "Chọn bản x64 nếu muốn dùng gợi ý AI. Giải nén toàn bộ thư mục rồi chạy VIMEK.exe.",
      releaseNotes: "Ghi chú phát hành",
      withAi: "Có gợi ý AI",
      withoutAi: "Không có gợi ý AI",
      x64Body:
        "Dành cho Windows 64-bit (Windows 10 / 11). Đã đóng gói sẵn model AI, ONNX Runtime và thư viện Visual C++ cần thiết.",
      x86Body:
        "Dành cho Windows 32-bit. Hỗ trợ đầy đủ Telex, VNI, chế độ Game và các tính năng bộ gõ truyền thống (không kèm AI).",
      downloadX64: "Tải bản x64",
      downloadX86: "Tải bản x86",
      signingNote:
        "Bản thử nghiệm VIMEK chưa có chữ ký số nên Windows SmartScreen có thể hiện cảnh báo. Hãy kiểm tra đúng liên kết từ trang này hoặc kho GitHub chính thức và đối chiếu SHA-256 trước khi chạy.",
      setupNote:
        "Để tránh xung đột phím, hãy chọn bàn phím ENG (English) trên Windows và tắt các bộ gõ tiếng Việt khác trước khi sử dụng.",
      privacyNote: "Chia sẻ dữ liệu ẩn danh là tuỳ chọn (mặc định tắt hoàn toàn).",
      privacyLink: "Chính sách quyền riêng tư",
      sourceCode: "Mã nguồn",
      checksums: "Mã kiểm tra SHA-256",
    },
    faq: {
      title: "Câu hỏi thường gặp về VIMEK",
      lead: "Giải đáp nhanh những thắc mắc phổ biến khi chuyển sang dùng VIMEK trên Windows.",
      items: [
        {
          question: "VIMEK khác gì với các bộ gõ tiếng Việt truyền thống như UniKey hay EVKey?",
          answer:
            "Ngoài hỗ trợ đầy đủ Telex, VNI, bỏ dấu tự do và đa bảng mã như các bộ gõ quen thuộc, VIMEK được viết mới bằng Rust với 3 điểm khác biệt lớn: (1) có AI tích hợp gợi ý thêm dấu và tách từ khi gõ liền không dấu, (2) chế độ Game gửi thẳng phím vào game để không kẹt phím W/A/S/D, và (3) kiểm tra chính tả thông minh giúp gõ xen kẽ từ tiếng Anh tự nhiên hơn.",
        },
        {
          question: "Gợi ý AI của VIMEK có gửi nội dung tôi gõ lên mạng không?",
          answer:
            "Không. Toàn bộ model AI chạy 100% offline ngay trên máy tính của bạn thông qua ONNX Runtime, không cần kết nối Internet và không cần tài khoản. VIMEK cũng tự động vô hiệu hoá gợi ý trong các ô mật khẩu và cửa sổ terminal. Tính năng chia sẻ thống kê ẩn danh luôn tắt mặc định và chỉ hoạt động nếu bạn chủ động đồng ý.",
        },
        {
          question: "Máy tính không có card đồ hoạ rời có chạy được AI của VIMEK không?",
          answer:
            "Có. Model ngôn ngữ của VIMEK được tối ưu gọn nhẹ để chạy trực tiếp trên CPU máy tính Windows 64-bit phổ thông với độ trễ chỉ vài chục mili giây.",
        },
        {
          question: "Khi chơi game như Liên Minh, Valorant, CS2 hay Roblox bị lỗi phím W/A/S/D thì bật gì?",
          answer:
            "Bạn chỉ cần mở Cài đặt > Ứng dụng > Chế độ game. VIMEK đã bật sẵn cho các game phổ biến; nếu chơi tựa game khác, hãy thêm tên tệp .exe của game đó vào danh sách. Khi ở ngoài khung chat, phím chữ luôn đi thẳng vào game để di chuyển mượt mà; khi bấm Enter hoặc / để chat thì VIMEK vẫn gõ tiếng Việt bình thường.",
        },
        {
          question: "Tại sao Windows hiện cảnh báo SmartScreen khi mở VIMEK lần đầu?",
          answer:
            "Vì VIMEK là dự án độc lập đang ở giai đoạn alpha và chưa mua chứng chỉ ký số thương mại (Code Signing Certificate), Windows Defender SmartScreen sẽ hỏi xác nhận với tệp .exe mới. Bạn có thể tải trực tiếp từ GitHub Releases chính thức, kiểm tra mã SHA-256 trong tệp SHA256SUMS.txt hoặc tự build từ mã nguồn công khai.",
        },
      ],
    },
    footer: {
      madeBy: "Phát triển bởi",
      supportTitle: "Mời mình một ổ bánh mì",
      supportSave: "Lưu mã QR",
      supportQrAlt: "Mã QR chuyển khoản Techcombank, số tài khoản 11122233344401",
      license: "PolyForm Noncommercial",
      credits: "Ghi nhận",
      feedback: "Báo lỗi",
      privacy: "Quyền riêng tư",
    },
    privacyPage: {
      metaTitle: "Chính sách quyền riêng tư — VIMEK",
      metaDescription:
        "Chính sách quyền riêng tư của VIMEK: giải thích rõ dữ liệu nào không bao giờ thu thập, cách mã hoá DPAPI trên máy và cách xoá dữ liệu chia sẻ ẩn danh.",
      backHome: "← Trang chủ VIMEK",
      title: "Chính sách quyền riêng tư",
      subtitle:
        "Áp dụng cho tính năng “Chia sẻ dữ liệu ẩn danh” của VIMEK cho Windows, điều khoản phiên bản 1.",
      sections: [
        {
          heading: "Tóm tắt",
          items: [
            "Chia sẻ dữ liệu <strong>tắt cho đến khi bạn đồng ý</strong>. Gợi ý AI hoạt động như nhau dù bạn đồng ý hay không.",
            "VIMEK <strong>không bao giờ gửi đoạn văn bạn gõ</strong>. Chỉ gửi số liệu thống kê: từ và cụm tối đa ba từ cùng số lần dùng.",
            "Gợi ý AI chạy ngay trên máy bạn; chia sẻ dữ liệu là việc riêng, chỉ để cải thiện model cho các bản sau.",
            "Bạn tắt chia sẻ, xem gói dữ liệu sắp gửi và xoá dữ liệu đã gửi bất cứ lúc nào trong Cài đặt &gt; Chung.",
          ],
        },
        {
          heading: "Thu thập những gì",
          lead: "Chỉ khi đang gõ tiếng Việt, VIMEK đếm trên máy bạn:",
          items: [
            "<strong>Từ vựng:</strong> từ, cụm hai và ba từ liền nhau, kèm loại ứng dụng (chat, trình duyệt, văn phòng, lập trình, khác).",
            "<strong>Sửa lỗi:</strong> cặp “gõ sai → sửa thành” khi bạn xoá rồi gõ lại trong một từ.",
            "<strong>Gợi ý AI:</strong> chuỗi bạn gõ liền không dấu (tối đa 32 chữ cái), gợi ý bạn chọn, vị trí của nó, tối đa hai từ đứng trước; số lần bạn bỏ qua gợi ý.",
            "<strong>Thói quen gõ:</strong> số từ, số phím, số lần xoá, số lần đặt dấu giữa hay cuối từ, thời gian gõ, số gợi ý đã hiện.",
            "<strong>Cài đặt gõ:</strong> kiểu gõ, bảng mã, cách đặt dấu, kiểm tra chính tả, gõ tắt Telex, gợi ý AI bật hay tắt.",
          ],
        },
        {
          heading: "Không bao giờ thu thập",
          items: [
            "Những gì gõ trong ô mật khẩu, trong trình quản lý mật khẩu, phần mềm điều khiển từ xa, màn hình đăng nhập, cửa sổ terminal và trong các ứng dụng bạn loại trừ.",
            "Chuỗi có chữ số, <code>@</code>, địa chỉ web, hoặc dài hơn 16 ký tự (số điện thoại, email, mã OTP, mật khẩu lỡ gõ ra ngoài).",
            "Tên ứng dụng, tiêu đề cửa sổ, địa chỉ trang web, tên máy hay tài khoản Windows.",
            "Đoạn văn liền mạch: chuỗi cụm từ bị cắt ở dấu câu, Enter, Tab, cú nhấp chuột, khi đổi cửa sổ và khi ngừng gõ quá 30 giây.",
          ],
        },
        {
          heading: "Trên máy bạn",
          items: [
            "Số liệu chờ gửi được mã hoá bằng Windows (DPAPI) cho riêng tài khoản của bạn, tại <code>%LOCALAPPDATA%\\VIMEK\\insights</code>.",
            "Trước khi gửi, chỉ giữ những từ và cụm đếm được ít nhất 3 lần; tối đa 3.000 cụm mỗi gói.",
            "Mỗi ngày gửi một gói qua HTTPS. Gói không gửi được trong 7 ngày thì bị bỏ.",
            "Tắt chia sẻ là số liệu chưa gửi bị xoá ngay.",
          ],
        },
        {
          heading: "Mã cài đặt",
          paragraphs: [
            "Mỗi máy có một mã ngẫu nhiên và một khoá bí mật, tạo lúc gửi gói đầu tiên. Chúng không chứa gì về bạn; khoá chỉ dùng để chứng minh yêu cầu xoá dữ liệu đến từ đúng máy đó. Máy chủ chỉ lưu bản băm của khoá.",
          ],
        },
        {
          heading: "Trên máy chủ",
          items: [
            "Dữ liệu được lưu tại Supabase (khu vực châu Á – Thái Bình Dương), chỉ người phát triển VIMEK truy cập được.",
            "Gói gắn với mã cài đặt trong <strong>180 ngày</strong>. Sau đó mối liên kết bị xoá; gói trở thành ẩn danh và được giữ lại để huấn luyện model.",
            "Để huấn luyện, chỉ dùng những từ và cụm xuất hiện ở <strong>ít nhất 5 máy khác nhau</strong>, nên biệt danh, tên riêng hay câu chỉ một người dùng không lọt vào dữ liệu huấn luyện.",
            "Dữ liệu không được bán hay chia sẻ cho bên thứ ba.",
          ],
        },
        {
          heading: "Quyền của bạn",
          items: [
            "<strong>Xem:</strong> “Xem dữ liệu sẽ gửi” hiện đúng nội dung gói tiếp theo.",
            "<strong>Xoá:</strong> “Xoá dữ liệu đã gửi” xoá mã cài đặt và mọi gói còn gắn với nó trên máy chủ, cùng số liệu trên máy bạn. Gói đã quá 180 ngày là ẩn danh nên không còn xác định được để xoá.",
            "<strong>Rút lại đồng ý:</strong> tắt “Giúp cải thiện gợi ý AI” bất cứ lúc nào.",
          ],
        },
        {
          heading: "Kiểm tra bản mới",
          paragraphs: [
            "Tách biệt với chia sẻ dữ liệu: mỗi ngày một lần VIMEK hỏi GitHub (api.github.com) có bản phát hành mới không. Yêu cầu này không chứa gì về bạn hay những gì bạn gõ; GitHub chỉ thấy địa chỉ IP như với mọi trang web. Tắt bằng công tắc “Tự kiểm tra bản mới mỗi ngày” trong Cài đặt &gt; Thông tin.",
          ],
        },
        {
          heading: "Kiểm chứng",
          paragraphs: [
            'Mã nguồn VIMEK công khai. Định dạng chính xác của mỗi gói được mô tả trong <a href="https://github.com/dinhgia2106/VIMEK/blob/main/docs/data-sharing.md">docs/data-sharing.md</a>.',
          ],
        },
        {
          heading: "Thay đổi",
          paragraphs: [
            "Nếu chính sách thay đổi về những gì thu thập, VIMEK sẽ hỏi lại bạn trước khi gửi tiếp.",
          ],
        },
      ],
      contactHtml:
        'Liên hệ: mở issue tại <a href="https://github.com/dinhgia2106/VIMEK/issues">github.com/dinhgia2106/VIMEK</a>.',
    },
  },

  en: {
    lang: "en",
    locale: "en_US",
    alternateLocale: "vi_VN",
    ogImagePath: "assets/og-en.png",
    ogImageAlt: "VIMEK demo showing offline AI Vietnamese diacritic and word-splitting suggestions",
    meta: {
      title: "VIMEK — Vietnamese keyboard with lightweight offline AI for Windows",
      description:
        "Download VIMEK: a fast native Rust Vietnamese IME for Windows 10 and 11 with offline AI accent restoration, Telex, VNI, smart English spellcheck, and WASD-safe Game Mode.",
      ogTitle: "VIMEK — Vietnamese keyboard with lightweight AI for Windows",
      ogDescription:
        "Type without accents or spaces and get suggestions offline on a regular PC. Includes Telex, VNI, English-safe spellcheck, and WASD-safe Game Mode.",
      keywords:
        "VIMEK, Vietnamese keyboard, Vietnamese IME Windows 11, offline AI Vietnamese typing, Telex, VNI, Unikey alternative, Rust, WASD game mode",
    },
    releaseChannel: {
      alpha: "Alpha",
      stable: "Stable",
    },
    nav: {
      skip: "Skip to content",
      navigationAria: "Main navigation",
      languageAria: "Language",
      navAi: "AI suggestions",
      navFeatures: "Features",
      navDownload: "Download",
      navFaq: "FAQ",
      themeDark: "Switch to dark mode",
      themeLight: "Switch to light mode",
    },
    hero: {
      headline: "A Vietnamese keyboard with lightweight AI.",
      lead: "Type without accents or spaces and get suggestions offline on a regular PC. Written in Rust for Windows 10 and 11 with Telex, VNI, English-safe spellcheck, and WASD-safe Game Mode.",
      downloadWindows: "Download for Windows",
      seeHow: "See an example",
      fine: "Windows 10 and 11 · Written in Rust · Free for noncommercial use",
      demoLabel: "AI Vietnamese typing demo",
      demoTitle: "Untitled — Notepad",
      demoKeysHtml:
        "<kbd>1</kbd>–<kbd>5</kbd> pick a suggestion (AI / Telex + AI) or <kbd>F1</kbd>–<kbd>F5</kbd> (VNI + AI) · <kbd>Esc</kbd> keep what you typed · <kbd>Space</kbd> is just a space",
    },
    ai: {
      title: "Type without accents. Pick the right words.",
      lead: "Built-in AI adds Vietnamese accents and spaces to your suggestions as you type. Press a key to accept one.",
      steps: [
        {
          title: "Type without accents",
          body: "Type several Vietnamese words together like an English keyboard, without tone keys or spaces.",
          sampleHtml: "homnaytroidepqua",
        },
        {
          title: "See the suggestions",
          body: "VIMEK segments words and shows accented Vietnamese candidates right next to your caret.",
          sampleHtml: "hôm nay trời đẹp quá",
        },
        {
          title: "Press a key to choose",
          body: "Press 1–5 (AI or Telex + AI) or F1–F5 (VNI + AI). Esc keeps your raw text; Space inserts a space.",
          sampleHtml: "<kbd>1</kbd> <kbd>2</kbd> <kbd>3</kbd> <kbd>4</kbd> <kbd>5</kbd>",
        },
      ],
      facts: [
        {
          title: "Lightweight AI (Rust + ONNX)",
          body: "Runs in tens of milliseconds on a regular CPU. No dedicated graphics card needed.",
        },
        {
          title: "Suggestions as you type",
          body: "Shows candidates directly inside browsers, chat apps, editors, or game chat without switching windows.",
        },
        {
          title: "100% offline & private",
          body: "Everything runs locally on your PC without a server or account, and automatically disables in password fields and terminals.",
        },
      ],
      setup:
        "VIMEK offers five input modes in Settings > General and the tray menu: AI (unaccented typing), Telex + AI, VNI + AI, Telex, and VNI (Windows x64 with Unicode). Under VNI + AI, F1–F5 select suggestions so number keys stay free for typing tones.",
      familiar:
        "Switch between modes or turn off AI suggestions at any time from the control panel or the V/E system tray icon.",
    },
    features: {
      title: "Complete Vietnamese input for work and gaming.",
      lead: "Built from scratch in Rust from Vietnamese orthography rules, designed to stay fast and fix common pain points of legacy input methods.",
      items: [
        {
          title: "WASD-safe Game Mode",
          body: "Enabled out of the box for League of Legends, Valorant, CS2, Dota 2, PUBG, Fortnite, Genshin Impact, Roblox, and any .exe you add. Letter keys pass straight to the game so W/A/S/D never stick, while in-game chat still types Vietnamese.",
        },
        {
          title: "English-safe spell checking",
          body: "Recognizes valid Vietnamese syllable structure so English words and code identifiers like windows, what, or commit stay untouched while Vietnamese mode is active.",
        },
        {
          title: "Flexible Telex, VNI & tone rules",
          body: "Place tones anywhere in a word, choose old or modern tone placement (hòa / hoà), use Quick Telex, quick initial/final consonants, automatic sentence capitalization, and Esc key restoration.",
        },
        {
          title: "Multiple charsets & clipboard converter",
          body: "Supports Unicode, Unicode combining, CP1258, TCVN3 (ABC), and VNI Windows, plus text conversion (including VIQR), case changes, diacritic stripping, and a clipboard conversion shortcut.",
        },
        {
          title: "Text expansion & per-app memory",
          body: "Import and export text expansion snippets, remember Vietnamese/English state per application, exclude English-only apps, and toggle with Ctrl+Alt, Ctrl+Shift, or a custom shortcut.",
        },
        {
          title: "Compact Rust binary & SHA-256 updates",
          body: "High-DPI control panel that follows Windows light/dark mode, optional TSF IME integration for inline caret tracking, and daily updates verified with SHA-256 checksums.",
        },
      ],
    },
    download: {
      title: "Download VIMEK for Windows",
      lead: "Choose x64 for AI suggestions. Extract the entire ZIP folder and run VIMEK.exe.",
      releaseNotes: "Release notes",
      withAi: "With AI suggestions",
      withoutAi: "Without AI suggestions",
      x64Body:
        "For 64-bit Windows (Windows 10 / 11). Includes the bundled AI models, ONNX Runtime, and required Visual C++ runtime DLLs.",
      x86Body:
        "For 32-bit Windows. Full support for Telex, VNI, Game Mode, and traditional IME features without AI suggestions.",
      downloadX64: "Download x64",
      downloadX86: "Download x86",
      signingNote:
        "VIMEK alpha builds are not code-signed yet, so Windows SmartScreen may show a security prompt. Verify you are downloading from this site or GitHub Releases and check SHA-256 hashes before running.",
      setupNote:
        "Select the ENG Windows keyboard layout and turn off other Vietnamese input methods to avoid hook conflicts.",
      privacyNote: "Anonymous data sharing is strictly optional and off by default.",
      privacyLink: "Privacy policy",
      sourceCode: "Source code",
      checksums: "SHA-256 checksums",
    },
    faq: {
      title: "Frequently asked questions",
      lead: "Quick answers about how VIMEK works on Windows.",
      items: [
        {
          question: "How is VIMEK different from traditional Vietnamese keyboards like UniKey or EVKey?",
          answer:
            "Alongside full Telex, VNI, free tone placement, and legacy charsets, VIMEK is written independently in Rust with three major advantages: (1) built-in offline AI that adds accents and spaces from unaccented typing, (2) Game Mode that keeps W/A/S/D keys clean in games while letting you type Vietnamese in chat, and (3) English-aware spell checking.",
        },
        {
          question: "Does VIMEK send what I type to the internet for AI suggestions?",
          answer:
            "No. The AI suggestion engine runs 100% locally on your computer via ONNX Runtime, requiring no internet connection or account. Suggestions also disable automatically in password fields and terminals. Anonymous usage statistics are off by default and only enabled if you explicitly opt in.",
        },
        {
          question: "Do I need a dedicated GPU to use AI suggestions?",
          answer:
            "No. VIMEK's ONNX models are small and run directly on a regular 64-bit Windows CPU with tens-of-milliseconds latency.",
        },
        {
          question: "How does VIMEK prevent stuck or broken W/A/S/D keys in games?",
          answer:
            "Open Settings > Apps > Game mode. Popular titles are enabled automatically, and you can add any game .exe. While playing, letter keys go straight to the game for movement; pressing Enter or / to chat lets VIMEK compose Vietnamese normally.",
        },
        {
          question: "Why does Windows SmartScreen warn on first launch?",
          answer:
            "Because VIMEK is an independent alpha project without a commercial code-signing certificate yet, Windows SmartScreen warns on new executables. Always download from official GitHub Releases, verify SHA256SUMS.txt, or build directly from the public Rust source code.",
        },
      ],
    },
    footer: {
      madeBy: "Made by",
      supportTitle: "Buy me a banh mi",
      supportSave: "Save QR code",
      supportQrAlt: "Transfer QR code for Techcombank account 11122233344401",
      license: "PolyForm Noncommercial",
      credits: "Credits",
      feedback: "Report an issue",
      privacy: "Privacy policy",
    },
    privacyPage: {
      metaTitle: "Privacy policy — VIMEK",
      metaDescription:
        "VIMEK privacy policy: opt-in anonymous typing statistics, what is never collected, local Windows DPAPI encryption, and your right to view or delete data.",
      backHome: "← VIMEK Home",
      title: "Privacy policy",
      subtitle:
        "Applies to VIMEK for Windows “Anonymous data sharing”, terms version 1.",
      sections: [
        {
          heading: "Summary",
          items: [
            "Data sharing is <strong>off until you explicitly agree</strong>. AI suggestions work identically whether you opt in or not.",
            "VIMEK <strong>never sends running prose or sentences</strong>. It only counts individual words and short phrases up to three words.",
            "AI suggestions run locally on your device; data sharing is separate and only used to improve models for future releases.",
            "You can turn sharing off, inspect the next pending batch, or delete all uploaded data at any time under Settings &gt; General.",
          ],
        },
        {
          heading: "What is counted locally",
          lead: "Only while Vietnamese input mode is active, VIMEK counts on your PC:",
          items: [
            "<strong>Vocabulary:</strong> single words, bigrams, and trigrams alongside broad app category (chat, browser, office, code, other).",
            "<strong>Corrections:</strong> “typed → corrected” pairs when you backspace and retype inside a word.",
            "<strong>AI suggestions:</strong> unaccented typed chunk (up to 32 letters), chosen suggestion, rank, up to two preceding words, and dismissal counts.",
            "<strong>Typing habits:</strong> aggregate counts of words, keystrokes, backspaces, mid-word vs end-of-word tone placement, active typing seconds, and shown suggestions.",
            "<strong>Input settings:</strong> active input method, charset, tone style, spellcheck, Quick Telex, and whether AI suggestions are enabled.",
          ],
        },
        {
          heading: "Never collected",
          items: [
            "Anything typed inside password fields, password managers, remote desktop apps, Windows lock/login screens, terminal windows, or your excluded apps.",
            "Strings containing digits, <code>@</code>, URLs, or longer than 16 characters (phone numbers, emails, OTP codes, or passwords typed outside password fields).",
            "Application executable names, window titles, website URLs, machine names, or Windows account names.",
            "Continuous prose: n-gram chains are broken at punctuation, Enter, Tab, mouse clicks, focus switches, and pauses over 30 seconds.",
          ],
        },
        {
          heading: "On your device",
          items: [
            "Pending counts are encrypted with Windows DPAPI for your local user account at <code>%LOCALAPPDATA%\\VIMEK\\insights</code>.",
            "Before upload, only words and phrases counted at least 3 times are kept, capped at 3,000 n-grams per batch.",
            "At most one batch is sent per day over HTTPS. Unsent batches older than 7 days are discarded.",
            "Turning sharing off immediately deletes pending local data.",
          ],
        },
        {
          heading: "Install identity",
          paragraphs: [
            "Each installation generates a random install ID and secret token on first upload. They contain nothing about you; the token only proves deletion requests come from the same installation. The server stores only a cryptographic hash of the token.",
          ],
        },
        {
          heading: "On the server",
          items: [
            "Data is stored in Supabase (Asia-Pacific region), accessible only to the VIMEK developer.",
            "Batches stay linked to your install ID for <strong>180 days</strong>. After that, the link is deleted and batches become anonymous training statistics.",
            "Training only includes words and phrases seen across <strong>at least 5 distinct installations</strong>, preventing nicknames, personal names, or unique phrases from entering training data.",
            "Data is never sold or shared with third parties.",
          ],
        },
        {
          heading: "Your rights",
          items: [
            "<strong>Inspect:</strong> “Xem dữ liệu sẽ gửi” displays the exact contents of the next pending batch.",
            "<strong>Delete:</strong> “Xoá dữ liệu đã gửi” deletes your install ID and all linked server batches along with local counts. Batches older than 180 days are already anonymous and cannot be matched.",
            "<strong>Withdraw consent:</strong> turn off data sharing at any time in Settings.",
          ],
        },
        {
          heading: "Update checks",
          paragraphs: [
            "Separate from data sharing, VIMEK checks GitHub (api.github.com) once daily for new releases. This request contains nothing about you or what you type; GitHub only sees your IP address like any HTTPS request. Disable it anytime in Settings &gt; About.",
          ],
        },
        {
          heading: "Verification",
          paragraphs: [
            'VIMEK source code is public. The exact payload schema is documented in <a href="https://github.com/dinhgia2106/VIMEK/blob/main/docs/data-sharing.md">docs/data-sharing.md</a>.',
          ],
        },
        {
          heading: "Policy updates",
          paragraphs: [
            "If future versions change what is collected, VIMEK will ask for your consent again before sending new batches.",
          ],
        },
      ],
      contactHtml:
        'Contact: open an issue at <a href="https://github.com/dinhgia2106/VIMEK/issues">github.com/dinhgia2106/VIMEK</a>.',
    },
  },
};
