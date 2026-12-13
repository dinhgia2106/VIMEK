// Copyright (C) 2026 GrazT. All rights reserved.
(() => {
  "use strict";

  const params = new URLSearchParams(location.search);
  const currentLang = document.documentElement.lang === "en" ? "en" : "vi";
  const requestedLang = params.get("lang");

  // Only honor an explicit legacy ?lang= query parameter; never redirect on navigator.language
  // or localStorage so search engine crawlers always index each static URL cleanly.
  if ((requestedLang === "vi" || requestedLang === "en") && !params.has("still")) {
    if (requestedLang !== currentLang) {
      const link = document.querySelector(`.language a[hreflang="${requestedLang}"]`);
      const policy = location.pathname.match(/(?:^|\/)(privacy(?:-ios)?\.html)$/i)?.[1] || "";
      const fallback = (requestedLang === "en" ? "en/" : "../") + policy;
      const target = new URL(link?.href || fallback, location.href);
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

  const menu = document.querySelector(".menu-toggle");
  if (menu) {
    menu.hidden = false;
    const isOpen = () => menu.getAttribute("aria-expanded") === "true";
    menu.addEventListener("click", () => menu.setAttribute("aria-expanded", String(!isOpen())));
    document.addEventListener("click", (event) => {
      if (!menu.contains(event.target)) menu.setAttribute("aria-expanded", "false");
    });
    document.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && isOpen()) {
        menu.setAttribute("aria-expanded", "false");
        menu.focus();
      }
    });
  }

  const siteNav = document.getElementById("site-nav");
  const workspace = document.querySelector(".workspace");
  if (siteNav && workspace) {
    const nav = [...siteNav.querySelectorAll("a")];
    const sections = nav.filter((link) => link.hash).map((link) => document.querySelector(link.hash)).filter(Boolean);
    let indicator = null;
    let lockedTargetTop = null;
    let lockTimer = 0;

    if (siteNav) {
      indicator = document.createElement("span");
      indicator.className = "nav-indicator";
      indicator.setAttribute("aria-hidden", "true");
      siteNav.prepend(indicator);
      siteNav.classList.add("has-indicator");
    }

    function positionIndicator(activeLink, animate = true) {
      if (!indicator) return;
      if (!activeLink || activeLink.offsetHeight === 0) {
        indicator.style.opacity = "0";
        return;
      }
      if (!animate) indicator.style.transition = "none";
      indicator.style.transform = `translateY(${activeLink.offsetTop}px)`;
      indicator.style.height = `${activeLink.offsetHeight}px`;
      indicator.style.opacity = "1";
      if (!animate) {
        indicator.getBoundingClientRect();
        indicator.style.transition = "";
      }
    }

    function setActiveLink(activeId, animate = true) {
      let current = null;
      for (const link of nav) {
        const match = link.pathname === location.pathname
          && (!link.hash || link.hash === "#" + activeId);
        if (match) {
          link.setAttribute("aria-current", "location");
          current = link;
        } else {
          link.removeAttribute("aria-current");
        }
      }
      positionIndicator(current, animate);
      return current;
    }

    function updateNav() {
      if (lockedTargetTop !== null) {
        if (Math.abs(workspace.scrollTop - lockedTargetTop) > 3) return;
        lockedTargetTop = null;
        clearTimeout(lockTimer);
      }
      const top = workspace.getBoundingClientRect().top;
      let active = sections.findLast((section) => section.getBoundingClientRect().top <= top + 50);
      if (workspace.scrollTop + workspace.clientHeight >= workspace.scrollHeight - 2 && sections.length > 1) {
        active = sections.at(-1);
      }
      setActiveLink(active?.id, true);
    }

    for (const link of nav) {
      link.addEventListener("click", () => {
        if (menu) menu.setAttribute("aria-expanded", "false");
        if (link.pathname === location.pathname && link.hash) {
          const target = document.querySelector(link.hash);
          if (target) {
            const maxScroll = Math.max(0, workspace.scrollHeight - workspace.clientHeight);
            const targetTop = Math.min(
              maxScroll,
              Math.max(0, workspace.scrollTop + target.getBoundingClientRect().top - workspace.getBoundingClientRect().top - 4),
            );
            setActiveLink(target.id, true);
            if (Math.abs(workspace.scrollTop - targetTop) >= 3) {
              lockedTargetTop = targetTop;
              clearTimeout(lockTimer);
              lockTimer = setTimeout(() => {
                lockedTargetTop = null;
                updateNav();
              }, 1200);
            } else {
              lockedTargetTop = null;
            }
          }
        } else {
          const current = siteNav?.querySelector('a[aria-current="location"]');
          if (current && current.offsetHeight > 0) {
            try {
              sessionStorage.setItem("vimek-nav-from", JSON.stringify({
                top: current.offsetTop,
                height: current.offsetHeight,
              }));
            } catch {
              /* Ignore storage errors. */
            }
          }
        }
      });
    }

    document.addEventListener("click", (event) => {
      const anchor = event.target.closest('a[href$="pro/"]');
      if (!anchor || (siteNav && siteNav.contains(anchor))) return;
      const current = siteNav?.querySelector('a[aria-current="location"]');
      if (current && current.offsetHeight > 0) {
        try {
          sessionStorage.setItem("vimek-nav-from", JSON.stringify({
            top: current.offsetTop,
            height: current.offsetHeight,
          }));
        } catch {
          /* Ignore storage errors. */
        }
      }
    });

    workspace.addEventListener("scroll", updateNav, { passive: true });
    workspace.addEventListener("scrollend", () => {
      if (lockedTargetTop === null) return;
      lockedTargetTop = null;
      clearTimeout(lockTimer);
      updateNav();
    }, { passive: true });
    window.addEventListener("resize", () => {
      positionIndicator(siteNav?.querySelector('a[aria-current="location"]'), false);
    });

    let navFrom = null;
    try {
      const rawFrom = sessionStorage.getItem("vimek-nav-from");
      if (rawFrom) {
        navFrom = JSON.parse(rawFrom);
        sessionStorage.removeItem("vimek-nav-from");
      }
    } catch {
      navFrom = null;
    }

    updateNav();
    if (navFrom && indicator && Number.isFinite(navFrom.top) && Number.isFinite(navFrom.height)) {
      const targetLink = siteNav?.querySelector('a[aria-current="location"]');
      if (targetLink && targetLink.offsetHeight > 0) {
        indicator.style.transition = "none";
        indicator.style.transform = `translateY(${navFrom.top}px)`;
        indicator.style.height = `${navFrom.height}px`;
        indicator.style.opacity = "1";
        indicator.getBoundingClientRect();
        indicator.style.transition = "";
        requestAnimationFrame(() => positionIndicator(targetLink, true));
      }
    }
  }

  const guideDialog = document.getElementById("guide-dialog");
  const guidePopupsData = document.getElementById("guide-popups");
  if (guideDialog && guidePopupsData) {
    let popups = {};
    try {
      popups = JSON.parse(guidePopupsData.textContent);
    } catch {
      popups = {};
    }
    const dialogTitle = document.getElementById("guide-dialog-title");
    const dialogLead = document.getElementById("guide-dialog-lead");
    const dialogExamples = document.getElementById("guide-dialog-examples");
    const dialogNote = document.getElementById("guide-dialog-note");
    const dialogSteps = document.getElementById("guide-dialog-steps");
    const dialogDownload = document.getElementById("guide-dialog-download");
    const dialogClose = document.getElementById("guide-dialog-close");
    const dialogBody = guideDialog.querySelector(".guide-dialog-body");

    const closeGuideDialog = () => {
      if (typeof guideDialog.close === "function" && guideDialog.open) guideDialog.close();
      else guideDialog.removeAttribute("open");
    };

    const openGuideDialog = (id) => {
      const guide = popups[id];
      if (!guide) return false;
      dialogTitle.textContent = guide.title;
      dialogLead.textContent = guide.lead;
      dialogNote.textContent = guide.note;
      dialogExamples.replaceChildren(...guide.examples.map(([input, output, language = "vi"]) => {
        const row = document.createElement("div");
        const code = document.createElement("code");
        code.textContent = input;
        const arrow = document.createElement("span");
        arrow.setAttribute("aria-hidden", "true");
        arrow.textContent = "→";
        const strong = document.createElement("strong");
        strong.lang = language;
        strong.textContent = output;
        row.append(code, " ", arrow, " ", strong);
        return row;
      }));
      dialogSteps.replaceChildren(...guide.steps.map(([heading, detail]) => {
        const section = document.createElement("section");
        const h3 = document.createElement("h3");
        h3.textContent = heading;
        const p = document.createElement("p");
        p.textContent = detail;
        section.append(h3, p);
        return section;
      }));
      if (dialogBody) dialogBody.scrollTop = 0;
      if (typeof guideDialog.showModal === "function") guideDialog.showModal();
      else guideDialog.setAttribute("open", "");
      return true;
    };

    for (const trigger of document.querySelectorAll("[data-guide-popup]")) {
      trigger.addEventListener("click", (event) => {
        if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
        if (openGuideDialog(trigger.dataset.guidePopup)) event.preventDefault();
      });
    }
    dialogClose?.addEventListener("click", closeGuideDialog);
    dialogDownload?.addEventListener("click", closeGuideDialog);
    guideDialog.addEventListener("click", (event) => {
      if (event.target === guideDialog) closeGuideDialog();
    });
  }

  // The typing demo on the landing page.
  const chunk = document.querySelector(".demo-chunk");
  const popup = document.querySelector(".demo-popup");
  if (!chunk || !popup) return;

  const pause = document.querySelector(".demo-pause");
  // Only playback speed is adjusted. Empty rows and candidate order come from the recording.
  const recording = JSON.parse(document.getElementById("demo-recording").textContent);
  const replay = [];
  for (let i = 0; i < recording.length; i++) {
    const frame = recording[i];
    const prev = recording[i - 1];
    const next = recording[i + 1];
    if (!frame.key && prev?.suggestions.length) {
      const pickedIndex = Math.max(0, prev.suggestions.findIndex((item) => frame.text.endsWith(item)));
      if (replay.length) replay[replay.length - 1].delay = 920;
      replay.push({
        key: String(pickedIndex + 1),
        text: prev.text,
        suggestions: prev.suggestions,
        picked: pickedIndex,
        delay: 320,
      });
    }
    let delay = frame.suggestions.length ? 325 : 150;
    if (!next) delay = 2600;
    else if (!next.key) delay = 1650;
    else if (!frame.key) delay = 550;
    else if (frame.key.trim() && !next.text.startsWith(frame.text)) delay = 850;
    else if (frame.suggestions.length && !next.suggestions.length) delay = 780;
    replay.push({ ...frame, picked: -1, delay });
  }

  const keyboard = document.querySelector(".keyboard");
  const keys = new Map();
  for (const letters of ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"]) {
    const row = document.createElement("div");
    for (const letter of letters) {
      const key = document.createElement("span");
      key.textContent = letter.toUpperCase();
      keys.set(letter, key);
      row.append(key);
    }
    keyboard.append(row);
  }
  function highlight(letter) {
    keyboard.querySelector(".pressed")?.classList.remove("pressed");
    keys.get(letter)?.classList.add("pressed");
  }

  let frameIndex = 0;
  let timer;
  let paused = params.has("still") || window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  function renderFrame() {
    const frame = replay[frameIndex];
    chunk.textContent = frame.text;
    highlight(frame.key);
    popup.hidden = !frame.suggestions.length;
    popup.replaceChildren(...frame.suggestions.map((suggestion, index) => {
      const item = document.createElement("span");
      if (index === frame.picked) item.className = "picked";
      const number = document.createElement("b");
      number.textContent = String(index + 1);
      item.append(number, suggestion);
      return item;
    }));
    pause.textContent = paused ? pause.dataset.play : pause.dataset.pause;
    if (!paused) {
      timer = setTimeout(() => {
        frameIndex = (frameIndex + 1) % replay.length;
        renderFrame();
      }, frame.delay);
    }
  }

  pause.addEventListener("click", () => {
    clearTimeout(timer);
    paused = !paused;
    renderFrame();
  });
  pause.hidden = false;
  if (paused) pause.textContent = pause.dataset.play;
  else renderFrame();
})();
