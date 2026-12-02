// Copyright (C) 2026 GrazT. SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
(() => {
  "use strict";
  const translations = {
    en: {
      title: "VIMEK — Vietnamese input with on-device AI",
      skip: "Skip to content",
      navigation: "Main navigation",
      language: "Language",
      navAi: "AI suggestions",
      navFeatures: "Features",
      navDownload: "Download",
      releaseNew: "— AI suggestions now run inside VIMEK",
      headline: "Type without accents or spaces. VIMEK puts them back.",
      lead: "A Vietnamese input method for Windows with an AI model that runs on your computer. Type xinchao, pick 1, get xin chào. Nothing you type leaves your machine.",
      downloadWindows: "Download for Windows",
      seeHow: "See how it works",
      heroFine: "Windows 10 and 11 · x64 with AI, x86 without · Free for noncommercial use",
      demoLabel: "Typing demo",
      demoTitle: "Untitled — Notepad",
      demoKeys: "<kbd>1</kbd>–<kbd>5</kbd> pick a suggestion · <kbd>Esc</kbd> keep what you typed · <kbd>Space</kbd> is just a space",
      aiTitle: "How the suggestions work",
      aiLead: "One chunk at a time: whatever you typed since the last space. Telex keeps working as usual; the model only steps in when a chunk has no accents.",
      step1Title: "Type the way you think",
      step1Body: "Run words together without accents or spaces: homnaytroidepqua. Words you already accent with Telex are left alone.",
      step2Title: "The model reads it",
      step2Body: "It finds the word boundaries, adds the accents and ranks the readings with a Vietnamese syllable language model, in tens of milliseconds.",
      step3Title: "You choose",
      step3Body: "Up to five readings appear next to the caret. A digit takes one, Esc keeps what you typed, Space types a space as always.",
      factLocal: "On your computer",
      factLocalBody: "The model runs inside VIMEK through ONNX Runtime. No account, no internet connection, nothing sent anywhere.",
      factFast: "Fast enough to keep typing",
      factFastBody: "Suggestions are computed off the keyboard path, in tens of milliseconds on an ordinary laptop.",
      factOff: "Off until you want it",
      factOffBody: "Turn on “Gợi ý dấu và tách từ” in the control panel. Telex and Unicode, x64 only.",
      featuresTitle: "Everything you expect from a Vietnamese keyboard",
      featuresLead: "The AI is optional. Underneath is a complete input method, written from scratch in Rust.",
      fMethods: "Telex, VNI, Simple Telex",
      fMethodsBody: "Accents anywhere in the word; old or modern tone placement (hòa / hoà).",
      fSpell: "English stays English",
      fSpellBody: "Spell checking puts back the keys of words that are not Vietnamese: windows, what, were.",
      fSwitch: "One switch",
      fSwitchBody: "Hold Ctrl and tap Alt, or choose your own shortcut. VIMEK can remember the mode per app.",
      fCharsets: "Every common charset",
      fCharsetsBody: "Unicode, combining, CP1258, TCVN3, VNI Windows; convert text and the clipboard, VIQR included.",
      fMacros: "Text expansion",
      fMacrosBody: "Short abbreviations for long phrases, with import and export.",
      fLight: "Small and quiet",
      fLightBody: "One program. The part that stays running is tiny; the control panel opens only when you need it.",
      screenshot: "The VIMEK control panel",
      downloadTitle: "Download VIMEK",
      downloadLead: "Unzip the whole folder and run VIMEK.",
      releaseNotes: "Release notes",
      withAi: "With AI suggestions",
      withoutAi: "Without AI suggestions",
      x64Body: "For almost every PC. Includes the AI model, ONNX Runtime and everything it needs.",
      x86Body: "For 32-bit Windows. The full input method, without the model.",
      downloadX64: "Download x64",
      downloadX86: "Download x86",
      signingNote: "VIMEK is not code-signed yet, so Windows may show a security warning. Check that the download comes from this site or GitHub before running it.",
      setupNote: "Select the ENG keyboard and turn off other Vietnamese input methods to avoid conflicts.",
      sourceCode: "Source code",
      checksums: "SHA-256 checksums",
      madeBy: "Made by",
      credits: "Credits",
      feedback: "Report an issue",
      themeDark: "Switch to dark mode",
      themeLight: "Switch to light mode",
    },
    vi: {
      title: "VIMEK — Bộ gõ tiếng Việt có gợi ý AI ngay trên máy",
      skip: "Đi đến nội dung",
      navigation: "Điều hướng chính",
      language: "Ngôn ngữ",
      navAi: "Gợi ý AI",
      navFeatures: "Tính năng",
      navDownload: "Tải về",
      releaseNew: "— gợi ý AI giờ chạy ngay trong VIMEK",
      headline: "Gõ liền, không dấu. VIMEK thêm dấu và tách từ.",
      lead: "Bộ gõ tiếng Việt cho Windows có model AI chạy ngay trên máy bạn. Gõ xinchao, bấm 1, được xin chào. Không có gì bạn gõ bị gửi ra ngoài.",
      downloadWindows: "Tải cho Windows",
      seeHow: "Xem cách hoạt động",
      heroFine: "Windows 10 và 11 · x64 có AI, x86 không có · Miễn phí cho mục đích phi thương mại",
      demoLabel: "Minh hoạ gõ",
      demoTitle: "Không tên — Notepad",
      demoKeys: "<kbd>1</kbd>–<kbd>5</kbd> chọn gợi ý · <kbd>Esc</kbd> giữ chữ đã gõ · <kbd>Space</kbd> vẫn là dấu cách",
      aiTitle: "Gợi ý hoạt động thế nào",
      aiLead: "Mỗi lần một cụm: những gì bạn gõ từ dấu cách gần nhất. Telex vẫn chạy như thường; model chỉ vào cuộc khi cụm chưa có dấu.",
      step1Title: "Gõ theo cách bạn nghĩ",
      step1Body: "Gõ liền các từ, không dấu, không cách: homnaytroidepqua. Từ bạn đã bỏ dấu bằng Telex được giữ nguyên.",
      step2Title: "Model đọc cụm đó",
      step2Body: "Tách ranh giới từ, thêm dấu và xếp hạng các cách đọc bằng mô hình ngôn ngữ âm tiết tiếng Việt, trong vài chục mili giây.",
      step3Title: "Bạn chọn",
      step3Body: "Tối đa năm cách đọc hiện cạnh con trỏ. Phím số chọn một, Esc giữ chữ đã gõ, Space vẫn gõ dấu cách như mọi khi.",
      factLocal: "Ngay trên máy bạn",
      factLocalBody: "Model chạy bên trong VIMEK qua ONNX Runtime. Không tài khoản, không cần mạng, không gửi gì đi đâu.",
      factFast: "Đủ nhanh để gõ tiếp",
      factFastBody: "Gợi ý được tính ngoài luồng xử lý phím, vài chục mili giây trên một laptop bình thường.",
      factOff: "Chỉ bật khi bạn muốn",
      factOffBody: "Bật “Gợi ý dấu và tách từ” trong bảng điều khiển. Dùng với Telex và Unicode, bản x64.",
      featuresTitle: "Đủ những gì bạn cần ở một bộ gõ tiếng Việt",
      featuresLead: "AI là tuỳ chọn. Bên dưới là một bộ gõ hoàn chỉnh, viết mới từ đầu bằng Rust.",
      fMethods: "Telex, VNI, Simple Telex",
      fMethodsBody: "Bỏ dấu ở bất kỳ đâu trong từ; đặt dấu kiểu cũ hoặc mới (hòa / hoà).",
      fSpell: "Tiếng Anh vẫn là tiếng Anh",
      fSpellBody: "Kiểm tra chính tả trả lại đúng phím đã gõ cho từ không phải tiếng Việt: windows, what, were.",
      fSwitch: "Một phím chuyển",
      fSwitchBody: "Giữ Ctrl, bấm Alt, hoặc tự chọn phím tắt. VIMEK có thể nhớ chế độ theo từng ứng dụng.",
      fCharsets: "Đủ các bảng mã",
      fCharsetsBody: "Unicode, tổ hợp, CP1258, TCVN3, VNI Windows; chuyển mã văn bản và clipboard, có cả VIQR.",
      fMacros: "Gõ tắt",
      fMacrosBody: "Chữ tắt ngắn cho cụm từ dài, nhập và xuất được.",
      fLight: "Nhỏ và yên lặng",
      fLightBody: "Một chương trình duy nhất. Phần chạy thường trú rất nhẹ; bảng điều khiển chỉ mở khi cần.",
      screenshot: "Bảng điều khiển VIMEK",
      downloadTitle: "Tải VIMEK",
      downloadLead: "Giải nén cả thư mục rồi chạy VIMEK.",
      releaseNotes: "Thông tin bản phát hành",
      withAi: "Có gợi ý AI",
      withoutAi: "Không có gợi ý AI",
      x64Body: "Cho hầu hết máy tính. Kèm model AI, ONNX Runtime và mọi thứ cần thiết.",
      x86Body: "Cho Windows 32-bit. Bộ gõ đầy đủ, không kèm model.",
      downloadX64: "Tải bản x64",
      downloadX86: "Tải bản x86",
      signingNote: "VIMEK chưa có chữ ký số nên Windows có thể hiện cảnh báo bảo mật. Hãy chắc rằng bạn tải từ trang này hoặc GitHub trước khi chạy.",
      setupNote: "Chọn bàn phím ENG và tắt các bộ gõ tiếng Việt khác để tránh xung đột.",
      sourceCode: "Mã nguồn",
      checksums: "Mã kiểm tra SHA-256",
      madeBy: "Phát triển bởi",
      credits: "Ghi nhận",
      feedback: "Báo lỗi",
      themeDark: "Chuyển sang giao diện tối",
      themeLight: "Chuyển sang giao diện sáng",
    },
  };

  // Real candidates from VIMEK's model for these inputs (k = 5), with proper nouns capitalised as
  // VIMEK shows and types them.
  const examples = [
    { before: "", typed: "xinchao", candidates: ["xin chào", "xín chào", "xìn chào", "xin cha ở", "xin cháo"] },
    {
      before: "",
      typed: "homnaytroidepqua",
      candidates: ["hôm nay trời đẹp quá", "hôm nay trời đẹp qua", "hôm này trời đẹp quá", "hôm nay trôi đẹp quá", "hôm nay trời dẹp quá"],
    },
    { before: "Tôi ", typed: "yeuvietnam", candidates: ["yêu Việt Nam", "yêu vietnam", "yêu viêt nam", "yếu Việt Nam", "yêu viết nam"] },
  ];

  const getPreference = (key) => {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  };
  const savePreference = (key, value) => {
    try {
      localStorage.setItem(key, value);
    } catch {
      /* Preferences are optional. */
    }
  };

  const scheme = window.matchMedia("(prefers-color-scheme: dark)");
  const themeButton = document.querySelector(".theme-button");
  let language = "en";
  let chosenTheme = getPreference("vimek-theme");
  if (!["dark", "light"].includes(chosenTheme)) chosenTheme = null;
  const dark = () => (chosenTheme ? chosenTheme === "dark" : scheme.matches);

  function refreshTheme() {
    if (chosenTheme) document.documentElement.dataset.theme = chosenTheme;
    else delete document.documentElement.dataset.theme;
    const label = translations[language][dark() ? "themeLight" : "themeDark"];
    themeButton.setAttribute("aria-label", label);
    themeButton.title = label;
    document.querySelector(".app-screenshot").src = `images/dashboard-${dark() ? "dark" : "light"}.png`;
    document.querySelector('meta[name="theme-color"]').content = dark() ? "#111317" : "#fbfbfa";
  }

  function setLanguage(value) {
    language = value === "vi" ? "vi" : "en";
    const copy = translations[language];
    document.documentElement.lang = language;
    document.title = copy.title;
    document.querySelectorAll("[data-i18n]").forEach((element) => {
      const key = element.dataset.i18n;
      if (key === "releaseChannel") element.textContent = document.body.dataset.releaseChannel;
      else if (copy[key]) element.textContent = copy[key];
    });
    // Static markup from the table above only (kbd tags).
    document.querySelectorAll("[data-i18n-html]").forEach((element) => {
      const html = copy[element.dataset.i18nHtml];
      if (html) element.innerHTML = html;
    });
    document.querySelectorAll("[data-i18n-aria]").forEach((element) => {
      const text = copy[element.dataset.i18nAria];
      if (text) element.setAttribute("aria-label", text);
    });
    document.querySelectorAll("[data-i18n-alt]").forEach((element) => {
      const text = copy[element.dataset.i18nAlt];
      if (text) element.setAttribute("alt", text);
    });
    document
      .querySelectorAll("[data-language]")
      .forEach((button) => button.setAttribute("aria-pressed", String(button.dataset.language === language)));
    refreshTheme();
  }

  document.querySelectorAll("[data-language]").forEach((button) =>
    button.addEventListener("click", () => {
      setLanguage(button.dataset.language);
      savePreference("vimek-language", language);
      const url = new URL(location.href);
      if (language === "vi") url.searchParams.set("lang", "vi");
      else url.searchParams.delete("lang");
      history.replaceState(null, "", url);
    }),
  );
  themeButton.addEventListener("click", () => {
    chosenTheme = dark() ? "light" : "dark";
    savePreference("vimek-theme", chosenTheme);
    refreshTheme();
  });
  scheme.addEventListener("change", refreshTheme);

  // The typing demo.
  const before = document.querySelector(".demo-before");
  const chunk = document.querySelector(".demo-chunk");
  const popup = document.querySelector(".demo-popup");
  const params = new URLSearchParams(location.search);
  const still = params.has("still") || window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  function showPopup(candidates) {
    popup.replaceChildren(
      ...candidates.map((text, i) => {
        const item = document.createElement("span");
        const number = document.createElement("b");
        number.textContent = String(i + 1);
        item.append(number, text);
        return item;
      }),
    );
    popup.hidden = false;
  }

  function showStill(example) {
    before.textContent = example.before;
    chunk.textContent = example.typed;
    chunk.classList.add("typed");
    showPopup(example.candidates);
  }

  async function play() {
    for (let round = 0; ; round = (round + 1) % examples.length) {
      const example = examples[round];
      before.textContent = example.before;
      chunk.textContent = "";
      chunk.classList.remove("typed");
      popup.hidden = true;
      await wait(500);
      for (const letter of example.typed) {
        chunk.textContent += letter;
        await wait(85 + Math.random() * 60);
      }
      chunk.classList.add("typed");
      await wait(260);
      showPopup(example.candidates);
      await wait(1500);
      popup.firstElementChild.classList.add("picked");
      await wait(450);
      popup.hidden = true;
      chunk.classList.remove("typed");
      // VIMEK types a space after the chosen text.
      chunk.textContent = example.candidates[0] + " ";
      await wait(2300);
    }
  }

  const initial =
    params.get("lang") ||
    getPreference("vimek-language") ||
    ((navigator.language || "").toLowerCase().startsWith("vi") ? "vi" : "en");
  setLanguage(initial);
  if (still) showStill(examples[1]);
  else play();
})();
