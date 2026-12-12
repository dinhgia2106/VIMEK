// Copyright (C) 2026 GrazT. All rights reserved.
(() => {
  "use strict";

  const params = new URLSearchParams(location.search);
  const currentLang = document.documentElement.lang === "en" ? "en" : "vi";
  const requestedLang = params.get("lang");

  // Only honor an explicit legacy ?lang= query parameter; never redirect on navigator.language
  // or localStorage so search engine crawlers always index each static URL cleanly.
  if ((requestedLang === "vi" || requestedLang === "en") && !params.has("still")) {
    const isPrivacy = /(?:^|\/)privacy\.html$/i.test(location.pathname);
    if (requestedLang !== currentLang) {
      const targetPath =
        requestedLang === "en"
          ? isPrivacy
            ? "en/privacy.html"
            : "en/"
          : isPrivacy
            ? "../privacy.html"
            : "../";
      const target = new URL(targetPath, location.href);
      target.hash = location.hash;
      location.replace(target.href);
      return;
    }
    const cleaned = new URL(location.href);
    cleaned.searchParams.delete("lang");
    history.replaceState(null, "", cleaned);
  }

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
  let chosenTheme = getPreference("vimek-theme");
  if (!["dark", "light"].includes(chosenTheme)) chosenTheme = null;
  const isDark = () => (chosenTheme ? chosenTheme === "dark" : scheme.matches);

  function refreshTheme() {
    if (chosenTheme) document.documentElement.dataset.theme = chosenTheme;
    else delete document.documentElement.dataset.theme;
    const dark = isDark();
    if (themeButton) {
      const label = dark
        ? themeButton.dataset.labelLight || "Switch to light mode"
        : themeButton.dataset.labelDark || "Switch to dark mode";
      themeButton.setAttribute("aria-label", label);
      themeButton.title = label;
    }
    const themeMeta = document.querySelector('meta[name="theme-color"]');
    if (themeMeta) themeMeta.content = dark ? "#111317" : "#fbfbfa";
  }

  if (themeButton) {
    themeButton.addEventListener("click", () => {
      chosenTheme = isDark() ? "light" : "dark";
      savePreference("vimek-theme", chosenTheme);
      refreshTheme();
    });
  }
  scheme.addEventListener("change", refreshTheme);
  refreshTheme();

  // The typing demo on the landing page.
  const before = document.querySelector(".demo-before");
  const chunk = document.querySelector(".demo-chunk");
  const popup = document.querySelector(".demo-popup");
  if (!before || !chunk || !popup) return;

  // Illustrative typing examples; this page does not run the desktop input app.
  const examples = [
    { before: "", typed: "xinchao", candidates: ["xin chào", "xín chào", "xìn chào", "xin cha ở", "xin cháo"] },
    {
      before: "",
      typed: "homnaytroidepqua",
      candidates: [
        "hôm nay trời đẹp quá",
        "hôm nay trời đẹp qua",
        "hôm này trời đẹp quá",
        "hôm nay trôi đẹp quá",
        "hôm nay trời dẹp quá",
      ],
    },
    { before: "Tôi ", typed: "yeuVietNam", candidates: ["yêu Việt Nam", "yêu VietNam", "yếu Việt Nam", "yêu Viêt Nam", "yêu ViệtNam"] },
    { before: "", typed: "nihao", candidates: ["你好"], suffix: "" },
    { before: "", typed: "konichiwa", candidates: ["こんにちは"], suffix: "" },
    { before: "", typed: "watashiwa", candidates: ["私は"], suffix: "" },
  ];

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
      chunk.textContent = example.candidates[0] + (example.suffix ?? " ");
      await wait(2300);
    }
  }

  if (still) showStill(examples[1]);
  else play();
})();
