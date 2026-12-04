// Copyright (C) 2026 GrazT. SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
(() => {
  "use strict";
  const translations = {
    en: {
      title: "VIMEK — A Vietnamese keyboard with AI assistance",
      skip: "Skip to content",
      navigation: "Main navigation",
      language: "Language",
      navAi: "AI suggestions",
      navDownload: "Download",
      headline: "A Vietnamese keyboard with lightweight AI.",
      lead: "Type without accents or spaces. Get suggestions as you type, on a regular PC. Type xinchao, press 1, and get xin chào.",
      downloadWindows: "Download for Windows",
      seeHow: "See an example",
      heroFine: "Windows 10 and 11 · Free for noncommercial use",
      demoLabel: "Typing demo",
      demoTitle: "Untitled — Notepad",
      demoKeys: "<kbd>1</kbd>–<kbd>5</kbd> pick a suggestion · <kbd>Esc</kbd> keep what you typed · <kbd>Space</kbd> is just a space",
      aiTitle: "Type without accents. Pick the right words.",
      aiLead: "AI adds accents and spaces to your suggestions. Press a number to use one.",
      step1Title: "Type without accents",
      step1Body: "You can type several words together, without spaces.",
      step2Title: "See the suggestions",
      step2Body: "VIMEK suggests accented text next to what you are typing.",
      step3Title: "Press a number to choose",
      step3Body: "Press 1–5 to use a suggestion. Esc keeps your text; Space inserts a space.",
      factLight: "Lightweight AI",
      factLightBody: "Runs on a regular PC. No dedicated graphics card needed.",
      factRealtime: "Suggestions as you type",
      factRealtimeBody: "See suggestions while typing, without switching to another app.",
      factLocal: "No internet needed",
      factLocalBody: "The AI runs on your computer, without a server or account.",
      aiSetup: "To use AI, enable “Gợi ý dấu và tách từ” in settings. Requires Windows x64, Telex and Unicode. You can turn it off at any time.",
      familiar: "Telex, VNI, text expansion and Ctrl+Alt switching are still there.",
      downloadTitle: "Download VIMEK",
      downloadLead: "Choose x64 for AI suggestions. Unzip the whole folder and run VIMEK.exe.",
      releaseNotes: "Release notes",
      withAi: "With AI suggestions",
      withoutAi: "Without AI suggestions",
      x64Body: "For 64-bit Windows. Everything needed for AI suggestions is included.",
      x86Body: "For 32-bit Windows. Supports Telex and VNI, without AI suggestions.",
      downloadX64: "Download x64",
      downloadX86: "Download x86",
      signingNote: "VIMEK is not code-signed yet, so Windows may show a security warning. Check that the download comes from this site or GitHub before running it.",
      setupNote: "Select the ENG keyboard and turn off other Vietnamese input methods to avoid conflicts.",
      privacyNote: "Anonymous data sharing is optional and off by default.",
      privacy: "Privacy policy",
      sourceCode: "Source code",
      checksums: "SHA-256 checksums",
      madeBy: "Made by",
      supportTitle: "Buy me a banh mi",
      supportSave: "Save QR code",
      supportQrAlt: "Transfer QR code for Techcombank account 11122233344401",
      credits: "Credits",
      feedback: "Report an issue",
      themeDark: "Switch to dark mode",
      themeLight: "Switch to light mode",
    },
    vi: {
      title: "VIMEK — Bộ gõ tiếng Việt có AI hỗ trợ",
      skip: "Đi đến nội dung",
      navigation: "Điều hướng chính",
      language: "Ngôn ngữ",
      navAi: "Gợi ý AI",
      navDownload: "Tải về",
      headline: "Bộ gõ tiếng Việt với AI gọn nhẹ.",
      lead: "Gõ liền không dấu, nhận gợi ý ngay khi gõ. Không cần máy cấu hình cao. Gõ xinchao, bấm 1, được xin chào.",
      downloadWindows: "Tải cho Windows",
      seeHow: "Xem ví dụ",
      heroFine: "Windows 10 và 11 · Miễn phí cho mục đích phi thương mại",
      demoLabel: "Minh hoạ gõ",
      demoTitle: "Không tên — Notepad",
      demoKeys: "<kbd>1</kbd>–<kbd>5</kbd> chọn gợi ý · <kbd>Esc</kbd> giữ chữ đã gõ · <kbd>Space</kbd> vẫn là dấu cách",
      aiTitle: "Gõ không dấu, chọn câu có dấu.",
      aiLead: "VIMEK gợi ý thêm dấu và dấu cách. Bấm số để lấy cách viết bạn muốn.",
      step1Title: "Gõ không dấu",
      step1Body: "Bạn có thể gõ liền nhiều từ, không cần dấu cách.",
      step2Title: "Xem gợi ý có dấu",
      step2Body: "VIMEK hiện các cách viết có dấu ngay cạnh chữ bạn đang gõ.",
      step3Title: "Bấm số để chọn",
      step3Body: "Bấm 1–5 để chọn gợi ý. Esc giữ chữ đã gõ, Space gõ dấu cách.",
      factLight: "Model AI gọn nhẹ",
      factLightBody: "Chạy trên máy tính phổ thông, không cần card đồ hoạ rời.",
      factRealtime: "Gợi ý ngay khi gõ",
      factRealtimeBody: "Gợi ý hiện trong lúc bạn gõ, không phải chuyển sang ứng dụng khác.",
      factLocal: "Không cần mạng",
      factLocalBody: "AI chạy trên máy bạn, không cần máy chủ hay tài khoản.",
      aiSetup: "Để dùng AI, bật “Gợi ý dấu và tách từ” trong cài đặt. Cần Windows x64, kiểu gõ Telex và bảng mã Unicode. Có thể tắt bất cứ lúc nào.",
      familiar: "Vẫn có Telex, VNI, gõ tắt và Ctrl+Alt để chuyển Việt/Anh.",
      downloadTitle: "Tải VIMEK",
      downloadLead: "Chọn bản x64 để dùng AI. Giải nén cả thư mục rồi chạy VIMEK.exe.",
      releaseNotes: "Thông tin bản phát hành",
      withAi: "Có gợi ý AI",
      withoutAi: "Không có gợi ý AI",
      x64Body: "Cho Windows 64-bit. Đã có sẵn mọi thứ để dùng gợi ý AI.",
      x86Body: "Cho Windows 32-bit. Gõ Telex, VNI bình thường, không có gợi ý AI.",
      downloadX64: "Tải bản x64",
      downloadX86: "Tải bản x86",
      signingNote: "VIMEK chưa có chữ ký số nên Windows có thể hiện cảnh báo bảo mật. Hãy chắc rằng bạn tải từ trang này hoặc GitHub trước khi chạy.",
      setupNote: "Chọn bàn phím ENG và tắt các bộ gõ tiếng Việt khác để tránh xung đột.",
      privacyNote: "Chia sẻ dữ liệu ẩn danh là tuỳ chọn, mặc định tắt.",
      privacy: "Chính sách quyền riêng tư",
      sourceCode: "Mã nguồn",
      checksums: "Mã kiểm tra SHA-256",
      madeBy: "Phát triển bởi",
      supportTitle: "Mời mình một ổ bánh mì",
      supportSave: "Lưu mã QR",
      supportQrAlt: "Mã QR chuyển khoản Techcombank, số tài khoản 11122233344401",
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
    { before: "Tôi ", typed: "yeuVietNam", candidates: ["yêu Việt Nam", "yêu VietNam", "yếu Việt Nam", "yêu Viêt Nam", "yêu ViệtNam"] },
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
