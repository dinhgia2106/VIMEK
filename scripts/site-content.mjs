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
      checkCompat: "Kiểm tra máy có chạy được không",
      fine: "Windows 10 và 11 · Viết bằng Rust · Miễn phí cho mục đích phi thương mại",
      demoLabel: "Minh hoạ gõ tiếng Việt bằng AI",
      demoTitle: "Không tên — Notepad",
      demoKeysHtml:
        "<kbd>1</kbd>–<kbd>5</kbd> chọn gợi ý (Telex/AI) hoặc <kbd>F1</kbd>–<kbd>F5</kbd> (VNI + AI) · <kbd>Esc</kbd> giữ chữ đã gõ · <kbd>Space</kbd> vẫn là dấu cách",
    },
    compat: {
      title: "Kiểm tra máy có chạy được VIMEK không",
      subtitle:
        "Bước 1 kiểm tra hệ điều hành và cấu hình môi trường; bước 2 chạy benchmark giả lập mô hình AI thời gian thực ngay trên trình duyệt để đánh giá tốc độ và mức ảnh hưởng tới các ứng dụng khác.",
      rerunButton: "Kiểm tra lại",
      stopButton: "Dừng",
      closeButton: "Đóng",
      runBenchmarkAnyway: "Vẫn chạy benchmark CPU",
      step1Heading: "Bước 1 · Môi trường & hệ điều hành",
      step2Heading: "Bước 2 · Benchmark giả lập mô hình AI thời gian thực",
      statusWaiting: "Chờ bước 1",
      statusChecking: "Đang kiểm tra…",
      statusRunning: "Đang chạy benchmark…",
      statusDone: "Hoàn tất",
      statusSkipped: "Chưa cần chạy",
      statusStopped: "Đã dừng",
      statusPass: "Tương thích",
      statusWarn: "Có lưu ý",
      statusFail: "Không hỗ trợ",
      statusError: "Không thể chạy",
      labelOs: "Hệ điều hành",
      labelArch: "Kiến trúc CPU",
      labelCpu: "Luồng CPU",
      labelRam: "Bộ nhớ RAM",
      labelRealtime: "Đáp ứng mô hình AI thời gian thực",
      labelImpact: "Ảnh hưởng tới ứng dụng khác",
      methodologyNote:
        "Mô phỏng phép nhân ma trận INT8, cơ chế Attention và giải mã CRF 30×30 trên tối đa 4 luồng (tương ứng cấu trúc OmniIME v5 Max) ngay trong trình duyệt mà không tải gói model 150 MB. Số liệu mang tính ước lượng tham khảo, phụ thuộc vào ứng dụng đang chạy nền, chế độ tiết kiệm pin và giới hạn quyền riêng tư của trình duyệt.",
      runtime: {
        osNames: {
          windows_11: "Windows 11",
          windows_10: "Windows 10",
          windows_10_11: "Windows 10 / 11",
          windows_8_1: "Windows 8.1",
          windows_8: "Windows 8",
          windows_7: "Windows 7",
          windows_legacy: "Windows đời cũ",
          windows_unknown: "Windows",
          macos: "macOS",
          macos_version: "macOS {version}",
          linux: "Linux",
          chromeos: "ChromeOS",
          android: "Android",
          ios: "iOS / iPadOS",
          unknown: "Chưa xác định",
        },
        archNames: {
          x64: "64-bit (x64)",
          x86: "32-bit (x86)",
          arm64: "ARM64 (64-bit)",
          arm64_mac: "Apple Silicon (ARM64)",
          x64_mac: "Intel (x64)",
          unknown: "Trình duyệt không cung cấp",
        },
        cpuValue: "{cores} luồng logic",
        cpuUnknown: "Trình duyệt ẩn số luồng",
        ramCappedValue: "≥ {ram} GB (trình duyệt giới hạn báo cáo ở 8 GB)",
        ramValue: "{ram} GB",
        ramUnknown: "Trình duyệt không cung cấp (khuyến nghị ≥ 4 GB)",
        platformNotes: {
          full_windows_x64:
            "Đáp ứng đầy đủ yêu cầu cho gói VIMEK Windows x64 (tích hợp sẵn ONNX Runtime và model AI cục bộ).",
          windows_arm64:
            "Windows ARM64 có thể chạy gói VIMEK Windows x64 qua lớp giả lập x64 của Windows; hiệu năng AI sẽ thấp hơn máy x64 gốc một chút.",
          windows_unknown_arch:
            "Nhận diện là Windows 10/11 nhưng trình duyệt ẩn thông tin 64-bit/32-bit. Hầu hết máy Windows 10/11 hiện nay là 64-bit và chạy được bản x64 kèm AI.",
          windows_x86:
            "Windows 32-bit chỉ chạy được bản VIMEK x86 (đầy đủ Telex, VNI, chế độ Game), không kèm gợi ý AI.",
          windows_legacy:
            "VIMEK yêu cầu Windows 10 hoặc Windows 11. Windows 7 / 8 / 8.1 không được hỗ trợ chính thức.",
          macos_arm64:
            "VIMEK đã có mã nguồn hỗ trợ đầy đủ macOS Apple Silicon (gợi ý AI yêu cầu macOS 14+); hiện trang web này phát hành sẵn gói tải cho Windows, bản macOS có thể tự build theo docs/macos.md.",
          macos_x64:
            "VIMEK có mã nguồn hỗ trợ gõ tiếng Việt cho macOS Intel (Telex, VNI, chế độ Game) nhưng không kèm gợi ý AI vì ONNX Runtime 1.24+ đã ngừng hỗ trợ macOS Intel.",
          macos_legacy:
            "Gợi ý AI nội bộ trên macOS Apple Silicon yêu cầu macOS 14 trở lên (ONNX Runtime 1.24). Phiên bản macOS hiện tại vẫn tự build được bộ gõ thường (Telex, VNI, chế độ Game) theo docs/macos.md.",
          macos_unknown_arch:
            "Trình duyệt trên macOS đang ẩn thông tin chip Apple Silicon / Intel. VIMEK có mã nguồn cho macOS (build từ mã nguồn; gợi ý AI cần Apple Silicon + macOS 14+).",
          unsupported_os:
            "VIMEK là bộ gõ dành cho máy tính Windows (và có mã nguồn cho macOS), hiện chưa hỗ trợ hệ điều hành này.",
        },
        progress: {
          step1: "Đang đọc thông tin hệ điều hành, kiến trúc và phần cứng trình duyệt cung cấp…",
          initWorkers: "Khởi tạo {workers} luồng mô phỏng và vùng nhớ trọng số {mb} MB…",
          singleThread: "Đo hiệu năng tính toán đơn luồng (INT8 Transformer + CRF)…",
          baselineFrames: "Đo tốc độ khung hình chuẩn của trình duyệt khi rảnh…",
          parallelBurst: "Chạy mô phỏng {workers} luồng AI song song & đo độ mượt giao diện ({done}/{total})…",
          fallbackRun: "Trình duyệt hạn chế Web Worker — đang chạy mô phỏng 1 luồng dự phòng ({done}/{total})…",
        },
        skippedNote:
          "Hệ điều hành hiện tại không chạy gói gợi ý AI Windows x64, nên bỏ qua bước benchmark tự động. Bạn vẫn có thể bấm nút bên dưới để đo thử sức mạnh CPU của máy này.",
        stoppedNote:
          "Đã dừng benchmark theo yêu cầu. Bạn có thể bấm Kiểm tra lại hoặc chạy tiếp benchmark bên dưới bất cứ lúc nào.",
        readyNote:
          "Đã hoàn tất kiểm tra môi trường ở bước 1. Bấm nút bên dưới khi bạn sẵn sàng chạy benchmark giả lập mô hình AI.",
        realtimeTiers: {
          excellent: "Rất mượt (tức thì)",
          good: "Đáp ứng tốt realtime",
          borderline: "Chạy được, hơi trễ nhẹ",
          slow: "Chậm cho gõ realtime",
        },
        impactTiers: {
          low: "Rất ít ảnh hưởng",
          moderate: "Ảnh hưởng nhẹ",
          high: "Ảnh hưởng đáng kể",
        },
        metrics: {
          latencyPrimary: "Ước tính ~{ms} ms / lượt gợi ý",
          latencyDetail: "Độ trễ đỉnh (p95): ~{p95} ms · Mục tiêu realtime mượt: ≤ 145 ms",
          throughputDetail: "Tốc độ mô phỏng: {mops} MOPS ({workers} luồng · tăng tốc {speedup}× so với 1 luồng)",
          throughputFallbackDetail: "Tốc độ mô phỏng 1 luồng: {mops} MOPS (chế độ dự phòng không dùng Web Worker)",
          cpuPrimary: "Ước tính ~{cpu}% CPU khi đang gõ liên tục (0% khi nghỉ)",
          coresDetail: "Còn dư {free}/{total} luồng CPU cho ứng dụng khác khi AI chạy ({workers} luồng AI)",
          coresUnknownDetail: "VIMEK dùng tối đa {workers} luồng khi suy luận ngắn và trả tài nguyên ngay sau đó",
          frameSmoothDetail: "Độ mượt giao diện khi AI chạy nền: rớt {dropped}% khung hình (trễ thêm +{delay} ms ở p95)",
          frameUnavailableDetail: "Không đo trực tiếp độ rớt khung hình ở chế độ dự phòng 1 luồng",
          frameHiddenDetail: "Bạn vừa chuyển tab trong lúc đo nên số liệu rớt khung hình bị bỏ qua — hãy giữ tab mở và chạy lại để đo chính xác hơn",
          ramComfortable: "RAM ước tính cho AI (~400–550 MB) chiếm tỉ lệ rất nhỏ trên máy của bạn",
          ramModerate: "RAM 4 GB: AI dùng ~400–550 MB, vẫn chạy được nhưng có thể hơi chật khi mở nhiều tab trình duyệt hoặc game",
          ramTight: "RAM dưới 4 GB: AI dùng ~400–550 MB dễ gây tràn bộ nhớ sang ổ cứng; nên tắt AI và dùng bộ gõ thường (< 30 MB)",
          ramUnknown: "Ước tính bộ nhớ khi bật AI: ~400–550 MB RAM (khi chỉ gõ Telex/VNI thường: dưới 30 MB)",
        },
        verdicts: {
          optimal: {
            badge: "Đáp ứng rất tốt",
            title: "Máy của bạn chạy mượt VIMEK cùng gợi ý AI thời gian thực.",
            body: "CPU xử lý nhanh trong giới hạn realtime và vẫn còn đủ tài nguyên rảnh cho trình duyệt, ứng dụng văn phòng hoặc game đang mở song song.",
          },
          good_with_notes_win: {
            badge: "Chạy được · Có lưu ý nhỏ",
            title: "Máy có thể chạy VIMEK kèm gợi ý AI, phù hợp nhất cho làm việc và nhắn tin.",
            body: "Gợi ý AI vẫn đáp ứng khi gõ thường; nếu chơi game nặng hoặc mở rất nhiều ứng dụng cùng lúc, bạn có thể tắt nhanh gợi ý AI (chuyển sang Telex/VNI) ngay ở khay hệ thống để giữ 0% tải AI.",
          },
          good_with_notes_arm64: {
            badge: "Chạy được qua giả lập x64",
            title: "Windows ARM64 có thể chạy VIMEK x64 qua giả lập, hiệu năng ở mức đáp ứng được.",
            body: "Bản Windows x64 chạy qua lớp giả lập x64 của Windows nên độ trễ AI cao hơn máy x64 gốc. Nếu thấy trễ khi gõ nhanh, bạn có thể chuyển sang Telex/VNI thuần bất cứ lúc nào.",
          },
          good_with_notes_macos: {
            badge: "Hỗ trợ qua mã nguồn macOS",
            title: "Phần cứng máy Mac này đủ sức chạy mô hình AI thời gian thực của VIMEK.",
            body: "Trang web này hiện đóng gói sẵn bản Windows; bản VIMEK cho macOS (hỗ trợ gợi ý AI cục bộ trên Apple Silicon, macOS 14+) đã có sẵn trong mã nguồn để tự build.",
          },
          typing_only_perf: {
            badge: "Khuyên dùng bộ gõ thường (tắt AI)",
            title: "Máy chạy rất nhẹ bộ gõ Telex/VNI và chế độ Game, nhưng không nên bật gợi ý AI.",
            body: "Mô hình AI cục bộ cần nhiều năng lực CPU/RAM hơn mức máy đáp ứng thoải mái nên dễ gây trễ gợi ý hoặc làm chậm ứng dụng khác. Bạn vẫn dùng được đầy đủ bộ gõ Rust (< 30 MB RAM) bằng cách chọn kiểu gõ Telex hoặc VNI.",
          },
          typing_only_x86: {
            badge: "Dùng bản Windows x86",
            title: "Windows 32-bit chạy được đầy đủ VIMEK x86 (Telex, VNI, chế độ Game).",
            body: "Gợi ý AI cần hệ điều hành Windows 64-bit và ONNX Runtime x64. Bạn hãy tải bản VIMEK Windows x86 gọn nhẹ, không kèm model AI.",
          },
          typing_only_macos_intel: {
            badge: "macOS Intel (bộ gõ thường từ mã nguồn)",
            title: "macOS Intel hỗ trợ đầy đủ bộ gõ Rust của VIMEK từ mã nguồn (không kèm AI).",
            body: "ONNX Runtime 1.24+ đã ngừng hỗ trợ macOS x64 nên bản macOS Intel không đóng gói model AI cục bộ; các tính năng Telex, VNI, InputMethodKit và chế độ Game vẫn hoạt động đầy đủ khi tự build.",
          },
          typing_only_macos_legacy: {
            badge: "macOS cũ hơn 14 (bộ gõ thường từ mã nguồn)",
            title: "Phiên bản macOS hiện tại chưa đáp ứng yêu cầu macOS 14+ cho gợi ý AI cục bộ.",
            body: "ONNX Runtime trên macOS Apple Silicon yêu cầu macOS 14 trở lên. Bạn có thể nâng cấp macOS để dùng AI, hoặc tự build bộ gõ thường (Telex, VNI, InputMethodKit, chế độ Game) từ mã nguồn.",
          },
          unsupported_legacy_win: {
            badge: "Chưa hỗ trợ Windows đời cũ",
            title: "Hệ điều hành Windows hiện tại cũ hơn mức yêu cầu của VIMEK.",
            body: "VIMEK và ONNX Runtime 1.24 được xây dựng cho Windows 10 và Windows 11. Vui lòng nâng cấp lên Windows 10/11 64-bit để sử dụng đầy đủ tính năng.",
          },
          unsupported_os: {
            badge: "Chưa hỗ trợ hệ điều hành này",
            title: "Thiết bị này hiện chưa nằm trong danh sách hệ điều hành được VIMEK phát hành.",
            body: "VIMEK hiện phát hành gói cài cho Windows 10/11 (và có mã nguồn cho macOS). Hãy mở trang này trên máy tính Windows của bạn để kiểm tra và tải về.",
          },
        },
        cta: {
          windows_x64: "Tải bản Windows x64 (có AI)",
          windows_x64_no_ai: "Tải bản Windows x64 (dùng Telex/VNI)",
          windows_x86: "Tải bản Windows x86 (Telex/VNI)",
          macos_source: "Xem hướng dẫn build macOS",
          none: "Xem thông tin tải về",
        },
        errorRun: "Không thể hoàn tất benchmark trên trình duyệt này. Vui lòng thử lại hoặc tải trực tiếp bên dưới.",
      },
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
      checkCompat: "Check if your PC can run it",
      fine: "Windows 10 and 11 · Written in Rust · Free for noncommercial use",
      demoLabel: "AI Vietnamese typing demo",
      demoTitle: "Untitled — Notepad",
      demoKeysHtml:
        "<kbd>1</kbd>–<kbd>5</kbd> pick a suggestion (AI / Telex + AI) or <kbd>F1</kbd>–<kbd>F5</kbd> (VNI + AI) · <kbd>Esc</kbd> keep what you typed · <kbd>Space</kbd> is just a space",
    },
    compat: {
      title: "Check if your PC can run VIMEK",
      subtitle:
        "Step 1 inspects your OS and browser-exposed hardware specs; Step 2 runs an in-browser simulated AI benchmark to estimate realtime speed and multitasking impact on other apps.",
      rerunButton: "Run again",
      stopButton: "Stop",
      closeButton: "Close",
      runBenchmarkAnyway: "Run CPU benchmark anyway",
      step1Heading: "Step 1 · Environment & OS",
      step2Heading: "Step 2 · Simulated realtime AI benchmark",
      statusWaiting: "Waiting for Step 1",
      statusChecking: "Checking…",
      statusRunning: "Running benchmark…",
      statusDone: "Completed",
      statusSkipped: "Skipped",
      statusStopped: "Stopped",
      statusPass: "Compatible",
      statusWarn: "Note",
      statusFail: "Unsupported",
      statusError: "Unable to run",
      labelOs: "Operating system",
      labelArch: "CPU architecture",
      labelCpu: "CPU threads",
      labelRam: "Memory (RAM)",
      labelRealtime: "Realtime AI model readiness",
      labelImpact: "Impact on other apps",
      methodologyNote:
        "Simulates INT8 matrix projections, multi-head Attention, and 30×30 CRF decoding across up to 4 threads (modeled on OmniIME v5 Max) right in your browser without downloading the 150 MB model files. Results are reference estimates affected by background apps, power-saving mode, and browser privacy limits.",
      runtime: {
        osNames: {
          windows_11: "Windows 11",
          windows_10: "Windows 10",
          windows_10_11: "Windows 10 / 11",
          windows_8_1: "Windows 8.1",
          windows_8: "Windows 8",
          windows_7: "Windows 7",
          windows_legacy: "Older Windows",
          windows_unknown: "Windows",
          macos: "macOS",
          macos_version: "macOS {version}",
          linux: "Linux",
          chromeos: "ChromeOS",
          android: "Android",
          ios: "iOS / iPadOS",
          unknown: "Unknown",
        },
        archNames: {
          x64: "64-bit (x64)",
          x86: "32-bit (x86)",
          arm64: "ARM64 (64-bit)",
          arm64_mac: "Apple Silicon (ARM64)",
          x64_mac: "Intel (x64)",
          unknown: "Not exposed by browser",
        },
        cpuValue: "{cores} logical threads",
        cpuUnknown: "Hidden by browser",
        ramCappedValue: "≥ {ram} GB (browser caps reported RAM at 8 GB)",
        ramValue: "{ram} GB",
        ramUnknown: "Not exposed by browser (≥ 4 GB recommended)",
        platformNotes: {
          full_windows_x64:
            "Fully compatible with the official VIMEK Windows x64 package (includes ONNX Runtime and bundled local AI models).",
          windows_arm64:
            "Windows ARM64 can run VIMEK Windows x64 via Windows x64 emulation, with slightly higher AI latency than native x64.",
          windows_unknown_arch:
            "Detected Windows 10/11, though this browser hides 64-bit vs 32-bit details. Most modern Windows 10/11 PCs are 64-bit and run the x64 AI package.",
          windows_x86:
            "32-bit Windows supports VIMEK x86 (full Telex, VNI, and Game Mode), without bundled AI suggestions.",
          windows_legacy:
            "VIMEK requires Windows 10 or Windows 11. Windows 7, 8, and 8.1 are not officially supported.",
          macos_arm64:
            "VIMEK includes a full macOS Apple Silicon port in source (local ONNX AI requires macOS 14+); this page currently publishes Windows binaries while macOS can be built via docs/macos.md.",
          macos_x64:
            "VIMEK supports Vietnamese typing on Intel macOS from source (Telex, VNI, Game Mode), without bundled AI because ONNX Runtime 1.24+ dropped macOS x64.",
          macos_legacy:
            "Local ONNX AI on Apple Silicon requires macOS 14 or newer. Older macOS versions can still build VIMEK's core Rust typing engine (Telex, VNI, Game Mode) via docs/macos.md.",
          macos_unknown_arch:
            "This browser masks Apple Silicon vs Intel details on macOS. VIMEK has a macOS source port (AI requires Apple Silicon + macOS 14+).",
          unsupported_os:
            "VIMEK is a desktop keyboard for Windows (with a macOS source port) and does not currently support this operating system.",
        },
        progress: {
          step1: "Inspecting operating system, architecture, and browser-exposed hardware…",
          initWorkers: "Initializing {workers} simulation workers and {mb} MB weight slabs…",
          singleThread: "Measuring single-thread compute throughput (INT8 Transformer + CRF)…",
          baselineFrames: "Measuring idle browser frame cadence…",
          parallelBurst: "Running {workers}-thread simulated AI bursts & tracking UI smoothness ({done}/{total})…",
          fallbackRun: "Web Workers unavailable — running single-thread fallback simulation ({done}/{total})…",
        },
        skippedNote:
          "This platform does not run the Windows x64 AI package, so the automatic benchmark was skipped. You can still run the CPU simulation manually below.",
        stoppedNote:
          "Benchmark stopped. You can click Run again or start the CPU simulation below anytime.",
        readyNote:
          "Step 1 environment inspection is ready. Click below whenever you want to start the simulated AI benchmark.",
        realtimeTiers: {
          excellent: "Very smooth (instant)",
          good: "Good for realtime",
          borderline: "Usable, slight delay",
          slow: "Too slow for realtime",
        },
        impactTiers: {
          low: "Minimal impact",
          moderate: "Light impact",
          high: "Noticeable impact",
        },
        metrics: {
          latencyPrimary: "Est. ~{ms} ms per suggestion",
          latencyDetail: "Peak latency (p95): ~{p95} ms · Smooth realtime target: ≤ 145 ms",
          throughputDetail: "Simulated throughput: {mops} MOPS ({workers} threads · {speedup}× vs 1 thread)",
          throughputFallbackDetail: "Single-thread throughput: {mops} MOPS (fallback mode without Web Workers)",
          cpuPrimary: "Est. ~{cpu}% CPU during active typing (0% while idle)",
          coresDetail: "{free}/{total} CPU threads remain free for other apps during AI bursts ({workers} AI threads)",
          coresUnknownDetail: "VIMEK uses up to {workers} threads for brief inference bursts and releases them immediately",
          frameSmoothDetail: "UI smoothness under AI load: {dropped}% dropped frames (+{delay} ms p95 frame delay)",
          frameUnavailableDetail: "Direct frame-drop tracking is unavailable in single-thread fallback mode",
          frameHiddenDetail: "You switched tabs during the test so frame-drop data was omitted — keep this tab open and re-run for full accuracy",
          ramComfortable: "Estimated AI footprint (~400–550 MB RAM) leaves plenty of headroom on this system",
          ramModerate: "4 GB RAM: AI uses ~400–550 MB, workable for chat/office but tighter alongside heavy browser tabs or games",
          ramTight: "Under 4 GB RAM: ~400–550 MB for AI risks paging; recommend disabling AI and using core typing (< 30 MB)",
          ramUnknown: "Estimated AI memory footprint: ~400–550 MB RAM (core Telex/VNI without AI uses under 30 MB)",
        },
        verdicts: {
          optimal: {
            badge: "Great fit",
            title: "Your PC can smoothly run VIMEK with realtime AI suggestions.",
            body: "Your CPU clears realtime inference targets with comfortable headroom left over for browsers, office apps, or games running side by side.",
          },
          good_with_notes_win: {
            badge: "Compatible · Minor notes",
            title: "Your PC can run VIMEK with AI suggestions, best suited for everyday typing and chat.",
            body: "AI suggestions stay responsive during normal typing. When gaming heavily or running demanding apps, you can toggle AI off (Telex/VNI) in one click from the tray.",
          },
          good_with_notes_arm64: {
            badge: "Runs via x64 emulation",
            title: "Windows ARM64 can run VIMEK x64 under emulation with workable performance.",
            body: "Running the x64 package via Windows emulation adds some AI latency compared to native x64. You can switch to pure Telex or VNI anytime if you prefer instant zero-AI typing.",
          },
          good_with_notes_macos: {
            badge: "Supported via macOS source",
            title: "This Mac has plenty of headroom for VIMEK's realtime AI models.",
            body: "This page publishes Windows packages; VIMEK's native macOS port (with local ONNX AI on Apple Silicon, macOS 14+) is available in the repository to build from source.",
          },
          typing_only_perf: {
            badge: "Best with core typing (AI off)",
            title: "VIMEK's Rust Telex/VNI keyboard and Game Mode will run lightly, but AI is not recommended.",
            body: "Local AI inference would add noticeable delay or compete with other open apps on this CPU/RAM. You can still enjoy the full Rust keyboard (< 30 MB RAM) by selecting Telex or VNI mode.",
          },
          typing_only_x86: {
            badge: "Use Windows x86 build",
            title: "32-bit Windows runs VIMEK x86 with full Telex, VNI, and Game Mode.",
            body: "Bundled AI suggestions require 64-bit Windows and x64 ONNX Runtime. Download the lightweight Windows x86 package without AI models.",
          },
          typing_only_macos_intel: {
            badge: "Intel macOS (core typing from source)",
            title: "Intel macOS supports VIMEK's full Rust keyboard from source (without bundled AI).",
            body: "ONNX Runtime 1.24+ dropped macOS x64 support, so Intel builds do not bundle local AI. Telex, VNI, InputMethodKit, and Game Mode work when built from source.",
          },
          typing_only_macos_legacy: {
            badge: "macOS older than 14 (core typing from source)",
            title: "This macOS version is below the macOS 14+ requirement for local AI suggestions.",
            body: "Local ONNX Runtime on Apple Silicon requires macOS 14 or newer. Upgrade macOS for AI suggestions, or build the core Rust typing engine (Telex, VNI, InputMethodKit, Game Mode) from source.",
          },
          unsupported_legacy_win: {
            badge: "Older Windows not supported",
            title: "This Windows version is older than VIMEK's minimum requirement.",
            body: "VIMEK and ONNX Runtime 1.24 target Windows 10 and Windows 11. Upgrade to 64-bit Windows 10 or 11 for full support.",
          },
          unsupported_os: {
            badge: "OS not supported",
            title: "This device's operating system is not currently supported by VIMEK releases.",
            body: "VIMEK currently ships packages for Windows 10/11 (with a macOS source port). Open this page on your Windows PC to test hardware and download.",
          },
        },
        cta: {
          windows_x64: "Download Windows x64 (with AI)",
          windows_x64_no_ai: "Download Windows x64 (use Telex/VNI)",
          windows_x86: "Download Windows x86 (Telex/VNI)",
          macos_source: "Read macOS build guide",
          none: "View download options",
        },
        errorRun: "Could not finish the benchmark in this browser. Please try again or download directly below.",
      },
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
