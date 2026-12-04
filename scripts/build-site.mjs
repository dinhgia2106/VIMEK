// Copyright (C) 2026 GrazT. SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
import { cp, mkdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { SITE_CONTENT } from "./site-content.mjs";

const DEFAULT_REPOSITORY = "dinhgia2106/VIMEK";
const DEFAULT_SITE_URL = "https://dinhgia2106.github.io/VIMEK";

function escapeHtml(value) {
  return String(value).replace(
    /[&<>"']/g,
    (char) =>
      ({
        "&": "&amp;",
        "<": "&lt;",
        ">": "&gt;",
        '"': "&quot;",
        "'": "&#39;",
      })[char],
  );
}

function escapeXml(value) {
  return escapeHtml(value);
}

function normalizeSiteUrl(rawUrl) {
  const value = (rawUrl || process.env.SITE_URL || DEFAULT_SITE_URL).trim();
  let parsed;
  try {
    parsed = new URL(value);
  } catch {
    throw new Error(`Invalid siteUrl: ${rawUrl}`);
  }
  if (
    !["https:", "http:"].includes(parsed.protocol) ||
    !parsed.hostname ||
    parsed.username ||
    parsed.password ||
    parsed.search ||
    parsed.hash
  ) {
    throw new Error(`Invalid siteUrl: ${rawUrl}`);
  }
  return `${parsed.origin}${parsed.pathname.replace(/\/+$/, "")}`;
}

function isValidGitHubRepoUrl(rawUrl, expectedPathPrefix, { allowQuery = false } = {}) {
  if (typeof rawUrl !== "string") return false;
  let parsed;
  try {
    parsed = new URL(rawUrl);
  } catch {
    return false;
  }
  if (
    parsed.protocol !== "https:" ||
    parsed.origin !== "https://github.com" ||
    parsed.username ||
    parsed.password ||
    parsed.hash ||
    (!allowQuery && parsed.search)
  ) {
    return false;
  }
  return parsed.pathname.startsWith(expectedPathPrefix);
}

function formatSize(item) {
  return item.size < 1048576
    ? `${Math.round(item.size / 1024)} KB`
    : `${(item.size / 1048576).toFixed(1)} MB`;
}

function formatDate(isoString) {
  const raw = String(isoString || "").slice(0, 10);
  return /^\d{4}-\d{2}-\d{2}$/.test(raw) ? raw : new Date().toISOString().slice(0, 10);
}

async function fetchLatestRelease(repository) {
  const headers = {
    Accept: "application/vnd.github+json",
    "User-Agent": "VIMEK-Pages",
    "X-GitHub-Api-Version": "2022-11-28",
  };
  if (process.env.GITHUB_TOKEN) {
    headers.Authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
  }
  const response = await fetch(
    `https://api.github.com/repos/${repository}/releases?per_page=100`,
    { headers, signal: AbortSignal.timeout(30000) },
  );
  if (!response.ok) {
    throw new Error(`GitHub release lookup failed: HTTP ${response.status}`);
  }
  const releases = (await response.json())
    // VIMEK releases only: other tags hold build inputs (suggest-models-*).
    .filter((item) => !item.draft && String(item.tag_name || "").startsWith("v"))
    .sort((a, b) => new Date(b.published_at) - new Date(a.published_at));
  const release = releases.find((item) => !item.prerelease) || releases[0];
  if (!release) {
    throw new Error("Publish a VIMEK release before deploying the download page.");
  }
  return release;
}

function pickRequiredAsset(release, repository, pattern) {
  const assets = Array.isArray(release.assets) ? release.assets : [];
  const item = assets.find((value) => pattern.test(value.name));
  if (
    !item ||
    !isValidGitHubRepoUrl(item.browser_download_url, `/${repository}/releases/download/`)
  ) {
    throw new Error(
      `Release ${release.tag_name} is missing a downloadable asset: ${pattern}`,
    );
  }
  return item;
}

function renderTemplate(template, tokens, rawKeys = new Set()) {
  return template.replace(/\{\{([A-Z0-9_]+)\}\}/g, (_, key) => {
    if (!(key in tokens)) {
      throw new Error(`Unknown page placeholder: ${key}`);
    }
    const value = tokens[key];
    return rawKeys.has(key) ? String(value) : escapeHtml(value);
  });
}

function renderStepsHtml(steps) {
  return steps
    .map(
      (step) =>
        `<li>\n` +
        `              <h3>${escapeHtml(step.title)}</h3>\n` +
        `              <p>${escapeHtml(step.body)}</p>\n` +
        `              <code class="sample">${step.sampleHtml}</code>\n` +
        `            </li>`,
    )
    .join("\n            ");
}

function renderFactsHtml(facts) {
  return facts
    .map(
      (fact) =>
        `<div>\n` +
        `              <strong>${escapeHtml(fact.title)}</strong>\n` +
        `              <span>${escapeHtml(fact.body)}</span>\n` +
        `            </div>`,
    )
    .join("\n            ");
}

function renderFeaturesHtml(items) {
  return items
    .map(
      (item) =>
        `<article class="feature-card">\n` +
        `              <h3>${escapeHtml(item.title)}</h3>\n` +
        `              <p>${escapeHtml(item.body)}</p>\n` +
        `            </article>`,
    )
    .join("\n            ");
}

function renderFaqHtml(items) {
  return items
    .map(
      (item) =>
        `<details class="faq-item">\n` +
        `              <summary>${escapeHtml(item.question)}</summary>\n` +
        `              <div class="faq-answer"><p>${escapeHtml(item.answer)}</p></div>\n` +
        `            </details>`,
    )
    .join("\n            ");
}

function renderPrivacySectionsHtml(sections) {
  return sections
    .map((section) => {
      const parts = [`<h2>${escapeHtml(section.heading)}</h2>`];
      if (section.lead) {
        parts.push(`<p>${escapeHtml(section.lead)}</p>`);
      }
      if (Array.isArray(section.paragraphs)) {
        for (const p of section.paragraphs) {
          parts.push(`<p>${p}</p>`);
        }
      }
      if (Array.isArray(section.items)) {
        const listItems = section.items.map((item) => `        <li>${item}</li>`).join("\n");
        parts.push(`<ul>\n${listItems}\n      </ul>`);
      }
      return parts.join("\n      ");
    })
    .join("\n\n      ");
}

function buildJsonLd({ content, siteUrl, pageUrl, ogImageUrl, releaseInfo, repository }) {
  const graph = {
    "@context": "https://schema.org",
    "@graph": [
      {
        "@type": "WebSite",
        "@id": `${siteUrl}/#website`,
        name: "VIMEK",
        url: `${siteUrl}/`,
        inLanguage: ["vi", "en"],
        publisher: {
          "@type": "Person",
          name: "GrazT",
          url: "https://github.com/dinhgia2106",
        },
      },
      {
        "@type": "SoftwareApplication",
        "@id": `${pageUrl}#software`,
        name: "VIMEK",
        applicationCategory: "UtilitiesApplication",
        operatingSystem: "Windows 10, Windows 11",
        inLanguage: ["vi", "en"],
        softwareVersion: releaseInfo.version,
        releaseNotes: releaseInfo.releaseUrl,
        downloadUrl: releaseInfo.windows64Url,
        screenshot: ogImageUrl,
        license: `https://github.com/${repository}/blob/main/LICENSE.md`,
        isAccessibleForFree: true,
        description: content.meta.description,
        author: {
          "@type": "Person",
          name: "GrazT",
          url: "https://github.com/dinhgia2106",
        },
        offers: {
          "@type": "Offer",
          price: "0",
          priceCurrency: "USD",
        },
      },
      {
        "@type": "FAQPage",
        "@id": `${pageUrl}#faq`,
        mainEntity: content.faq.items.map((item) => ({
          "@type": "Question",
          name: item.question,
          acceptedAnswer: {
            "@type": "Answer",
            text: item.answer,
          },
        })),
      },
    ],
  };

  return JSON.stringify(graph).replace(/</g, "\\u003c");
}

function buildSitemapXml(siteUrl, publishedDate) {
  const pairs = [
    {
      loc: `${siteUrl}/`,
      vi: `${siteUrl}/`,
      en: `${siteUrl}/en/`,
      priority: "1.0",
      changefreq: "weekly",
    },
    {
      loc: `${siteUrl}/en/`,
      vi: `${siteUrl}/`,
      en: `${siteUrl}/en/`,
      priority: "0.9",
      changefreq: "weekly",
    },
    {
      loc: `${siteUrl}/privacy.html`,
      vi: `${siteUrl}/privacy.html`,
      en: `${siteUrl}/en/privacy.html`,
      priority: "0.4",
      changefreq: "monthly",
    },
    {
      loc: `${siteUrl}/en/privacy.html`,
      vi: `${siteUrl}/privacy.html`,
      en: `${siteUrl}/en/privacy.html`,
      priority: "0.4",
      changefreq: "monthly",
    },
  ];

  const entries = pairs
    .map(
      (entry) =>
        `  <url>\n` +
        `    <loc>${escapeXml(entry.loc)}</loc>\n` +
        `    <xhtml:link rel="alternate" hreflang="vi" href="${escapeXml(entry.vi)}" />\n` +
        `    <xhtml:link rel="alternate" hreflang="en" href="${escapeXml(entry.en)}" />\n` +
        `    <xhtml:link rel="alternate" hreflang="x-default" href="${escapeXml(entry.en)}" />\n` +
        `    <lastmod>${escapeXml(publishedDate)}</lastmod>\n` +
        `    <changefreq>${entry.changefreq}</changefreq>\n` +
        `    <priority>${entry.priority}</priority>\n` +
        `  </url>`,
    )
    .join("\n");

  return (
    `<?xml version="1.0" encoding="UTF-8"?>\n` +
    `<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"\n` +
    `        xmlns:xhtml="http://www.w3.org/1999/xhtml">\n` +
    `${entries}\n` +
    `</urlset>\n`
  );
}

function buildRobotsTxt(siteUrl) {
  return `User-agent: *\nAllow: /\n\nSitemap: ${siteUrl}/sitemap.xml\n`;
}

function buildLlmsTxt(siteUrl, repository, releaseInfo) {
  return [
    "# VIMEK",
    "",
    "> VIMEK is a fast, native Rust Vietnamese keyboard (IME) for Windows 10 and 11 with offline AI accent restoration, Telex, VNI, English-safe spell checking, and WASD-safe Game Mode.",
    "",
    `Latest release: ${releaseInfo.tag} (${releaseInfo.prerelease ? "Alpha" : "Stable"})`,
    "",
    "## Key Pages",
    `- Vietnamese Homepage: ${siteUrl}/`,
    `- English Homepage: ${siteUrl}/en/`,
    `- Vietnamese Privacy Policy: ${siteUrl}/privacy.html`,
    `- English Privacy Policy: ${siteUrl}/en/privacy.html`,
    "",
    "## Highlights",
    "- Five input modes: AI (unaccented typing), Telex + AI, VNI + AI (F1-F5 selection), Telex, and VNI.",
    "- Local ONNX Runtime inference on x64 CPU: zero internet required, no account, auto-disabled in password fields and terminals.",
    "- Game Mode: passes letter keys straight to games (League of Legends, Valorant, CS2, Dota 2, Roblox, etc.) so W/A/S/D never stick while in-game chat still types Vietnamese.",
    "- Supports Unicode, Unicode combining, CP1258, TCVN3 (ABC), VNI Windows, VIQR conversion, clipboard conversion hotkey, text expansion, and per-app input memory.",
    "",
    "## Links",
    `- GitHub Repository: https://github.com/${repository}`,
    `- Releases: https://github.com/${repository}/releases`,
    `- Windows x64 Download: ${releaseInfo.windows64Url}`,
    `- Windows x86 Download: ${releaseInfo.windows86Url}`,
    "",
  ].join("\n");
}

function buildWebManifest() {
  return (
    JSON.stringify(
      {
        name: "VIMEK — Bộ gõ tiếng Việt có AI",
        short_name: "VIMEK",
        description: "Bộ gõ tiếng Việt viết bằng Rust với AI gợi ý dấu offline cho Windows.",
        start_url: "./",
        display: "browser",
        background_color: "#fbfbfa",
        theme_color: "#2563eb",
        icons: [
          {
            src: "assets/favicon-48.png",
            sizes: "48x48",
            type: "image/png",
          },
          {
            src: "assets/apple-touch-icon.png",
            sizes: "180x180",
            type: "image/png",
          },
          {
            src: "assets/icon-192.png",
            sizes: "192x192",
            type: "image/png",
          },
        ],
      },
      null,
      2,
    ) + "\n"
  );
}

export async function buildSite({
  rootDir = fileURLToPath(new URL("../", import.meta.url)),
  outputDir = path.join(rootDir, "build/site"),
  siteUrl,
  repository = DEFAULT_REPOSITORY,
  release,
} = {}) {
  const normalizedSiteUrl = normalizeSiteUrl(siteUrl);
  const resolvedRelease = release || (await fetchLatestRelease(repository));

  if (!isValidGitHubRepoUrl(resolvedRelease.html_url, `/${repository}/releases/`, { allowQuery: true })) {
    throw new Error(`Release ${resolvedRelease.tag_name} has an invalid release URL.`);
  }

  const windows64 = pickRequiredAsset(resolvedRelease, repository, /-Windows-x64\.zip$/i);
  const windows86 = pickRequiredAsset(resolvedRelease, repository, /-Windows-x86\.zip$/i);
  const source = pickRequiredAsset(resolvedRelease, repository, /-source\.zip$/i);
  const checksums = pickRequiredAsset(resolvedRelease, repository, /^SHA256SUMS\.txt$/i);

  const releaseInfo = {
    tag: String(resolvedRelease.tag_name),
    version: String(resolvedRelease.tag_name).replace(/^v/, ""),
    prerelease: Boolean(resolvedRelease.prerelease),
    releaseUrl: String(resolvedRelease.html_url),
    publishedAt: String(resolvedRelease.published_at || ""),
    publishedDate: formatDate(resolvedRelease.published_at),
    windows64Url: windows64.browser_download_url,
    windows86Url: windows86.browser_download_url,
    sourceUrl: source.browser_download_url,
    checksumUrl: checksums.browser_download_url,
    windows64Size: formatSize(windows64),
    windows86Size: formatSize(windows86),
  };

  const indexTemplate = await readFile(path.join(rootDir, "site/index.html"), "utf8");
  const privacyTemplate = await readFile(path.join(rootDir, "site/privacy.html"), "utf8");

  await mkdir(outputDir, { recursive: true });
  await cp(path.join(rootDir, "site"), outputDir, { recursive: true });

  const docsImagesDir = path.join(rootDir, "docs/images");
  try {
    const info = await stat(docsImagesDir);
    if (info.isDirectory()) {
      await cp(docsImagesDir, path.join(outputDir, "images"), { recursive: true });
    }
  } catch (err) {
    if (err && err.code !== "ENOENT") throw err;
  }

  await mkdir(path.join(outputDir, "en"), { recursive: true });

  const indexRawKeys = new Set([
    "JSON_LD",
    "COMPAT_I18N_JSON",
    "LANG_VI_CURRENT",
    "LANG_EN_CURRENT",
    "DEMO_KEYS_HTML",
    "AI_STEPS_HTML",
    "AI_FACTS_HTML",
    "FEATURES_HTML",
    "FAQ_HTML",
  ]);
  const privacyRawKeys = new Set([
    "LANG_VI_CURRENT",
    "LANG_EN_CURRENT",
    "SECTIONS_HTML",
    "CONTACT_HTML",
  ]);

  const indexVariants = [
    {
      langKey: "vi",
      outFile: path.join(outputDir, "index.html"),
      canonicalUrl: `${normalizedSiteUrl}/`,
      assetPrefix: "",
      langViHref: "./",
      langEnHref: "en/",
    },
    {
      langKey: "en",
      outFile: path.join(outputDir, "en/index.html"),
      canonicalUrl: `${normalizedSiteUrl}/en/`,
      assetPrefix: "../",
      langViHref: "../",
      langEnHref: "./",
    },
  ];

  for (const variant of indexVariants) {
    const c = SITE_CONTENT[variant.langKey];
    const ogImageUrl = `${normalizedSiteUrl}/${c.ogImagePath}`;
    const tokens = {
      LANG: c.lang,
      META_TITLE: c.meta.title,
      META_DESCRIPTION: c.meta.description,
      META_KEYWORDS: c.meta.keywords,
      OG_TITLE: c.meta.ogTitle,
      OG_DESCRIPTION: c.meta.ogDescription,
      OG_LOCALE: c.locale,
      OG_ALTERNATE_LOCALE: c.alternateLocale,
      OG_IMAGE_URL: ogImageUrl,
      OG_IMAGE_ALT: c.ogImageAlt,
      CANONICAL_URL: variant.canonicalUrl,
      VI_URL: `${normalizedSiteUrl}/`,
      EN_URL: `${normalizedSiteUrl}/en/`,
      X_DEFAULT_URL: `${normalizedSiteUrl}/en/`,
      ASSET_PREFIX: variant.assetPrefix,
      JSON_LD: buildJsonLd({
        content: c,
        siteUrl: normalizedSiteUrl,
        pageUrl: variant.canonicalUrl,
        ogImageUrl,
        releaseInfo,
        repository,
      }),
      SKIP_TEXT: c.nav.skip,
      NAV_ARIA: c.nav.navigationAria,
      LANG_ARIA: c.nav.languageAria,
      NAV_AI: c.nav.navAi,
      NAV_FEATURES: c.nav.navFeatures,
      NAV_DOWNLOAD: c.nav.navDownload,
      NAV_FAQ: c.nav.navFaq,
      LANG_VI_HREF: variant.langViHref,
      LANG_EN_HREF: variant.langEnHref,
      LANG_VI_CURRENT: variant.langKey === "vi" ? ' aria-current="page"' : "",
      LANG_EN_CURRENT: variant.langKey === "en" ? ' aria-current="page"' : "",
      THEME_DARK_LABEL: c.nav.themeDark,
      THEME_LIGHT_LABEL: c.nav.themeLight,
      VERSION: releaseInfo.version,
      RELEASE_URL: releaseInfo.releaseUrl,
      RELEASE_CHANNEL_LABEL: releaseInfo.prerelease
        ? c.releaseChannel.alpha
        : c.releaseChannel.stable,
      HERO_HEADLINE: c.hero.headline,
      HERO_LEAD: c.hero.lead,
      WINDOWS_X64_URL: releaseInfo.windows64Url,
      WINDOWS_X86_URL: releaseInfo.windows86Url,
      SOURCE_URL: releaseInfo.sourceUrl,
      CHECKSUM_URL: releaseInfo.checksumUrl,
      WINDOWS_X64_SIZE: releaseInfo.windows64Size,
      WINDOWS_X86_SIZE: releaseInfo.windows86Size,
      DOWNLOAD_WINDOWS: c.hero.downloadWindows,
      SEE_HOW: c.hero.seeHow,
      CHECK_COMPAT: c.hero.checkCompat,
      HERO_FINE: c.hero.fine,
      DEMO_LABEL: c.hero.demoLabel,
      DEMO_TITLE: c.hero.demoTitle,
      DEMO_KEYS_HTML: c.hero.demoKeysHtml,
      COMPAT_TITLE: c.compat.title,
      COMPAT_SUBTITLE: c.compat.subtitle,
      COMPAT_RERUN: c.compat.rerunButton,
      COMPAT_STOP: c.compat.stopButton,
      COMPAT_CLOSE: c.compat.closeButton,
      COMPAT_RUN_ANYWAY: c.compat.runBenchmarkAnyway,
      COMPAT_STEP1_HEADING: c.compat.step1Heading,
      COMPAT_STEP2_HEADING: c.compat.step2Heading,
      COMPAT_STATUS_WAITING: c.compat.statusWaiting,
      COMPAT_LABEL_OS: c.compat.labelOs,
      COMPAT_LABEL_ARCH: c.compat.labelArch,
      COMPAT_LABEL_CPU: c.compat.labelCpu,
      COMPAT_LABEL_RAM: c.compat.labelRam,
      COMPAT_LABEL_REALTIME: c.compat.labelRealtime,
      COMPAT_LABEL_IMPACT: c.compat.labelImpact,
      COMPAT_METHODOLOGY_NOTE: c.compat.methodologyNote,
      COMPAT_I18N_JSON: JSON.stringify({
        status: {
          waiting: c.compat.statusWaiting,
          checking: c.compat.statusChecking,
          running: c.compat.statusRunning,
          done: c.compat.statusDone,
          skipped: c.compat.statusSkipped,
          stopped: c.compat.statusStopped,
          pass: c.compat.statusPass,
          warn: c.compat.statusWarn,
          fail: c.compat.statusFail,
          error: c.compat.statusError,
        },
        ...c.compat.runtime,
      })
        .replace(/</g, "\\u003c")
        .replace(/\u2028/g, "\\u2028")
        .replace(/\u2029/g, "\\u2029"),
      AI_TITLE: c.ai.title,
      AI_LEAD: c.ai.lead,
      AI_STEPS_HTML: renderStepsHtml(c.ai.steps),
      AI_FACTS_HTML: renderFactsHtml(c.ai.facts),
      AI_SETUP: c.ai.setup,
      AI_FAMILIAR: c.ai.familiar,
      FEATURES_TITLE: c.features.title,
      FEATURES_LEAD: c.features.lead,
      FEATURES_HTML: renderFeaturesHtml(c.features.items),
      DOWNLOAD_TITLE: c.download.title,
      DOWNLOAD_LEAD: c.download.lead,
      RELEASE_NOTES: c.download.releaseNotes,
      WITH_AI: c.download.withAi,
      WITHOUT_AI: c.download.withoutAi,
      X64_BODY: c.download.x64Body,
      X86_BODY: c.download.x86Body,
      DOWNLOAD_X64: c.download.downloadX64,
      DOWNLOAD_X86: c.download.downloadX86,
      SIGNING_NOTE: c.download.signingNote,
      SETUP_NOTE: c.download.setupNote,
      PRIVACY_NOTE: c.download.privacyNote,
      PRIVACY_HREF: "privacy.html",
      PRIVACY_LINK: c.download.privacyLink,
      SOURCE_CODE: c.download.sourceCode,
      CHECKSUMS: c.download.checksums,
      FAQ_TITLE: c.faq.title,
      FAQ_LEAD: c.faq.lead,
      FAQ_HTML: renderFaqHtml(c.faq.items),
      MADE_BY: c.footer.madeBy,
      SUPPORT_TITLE: c.footer.supportTitle,
      SUPPORT_QR_ALT: c.footer.supportQrAlt,
      SUPPORT_SAVE: c.footer.supportSave,
      FOOTER_PRIVACY: c.footer.privacy,
      FOOTER_LICENSE: c.footer.license,
      FOOTER_CREDITS: c.footer.credits,
      FOOTER_FEEDBACK: c.footer.feedback,
    };
    const rendered = renderTemplate(indexTemplate, tokens, indexRawKeys);
    await writeFile(variant.outFile, rendered);
  }

  const privacyVariants = [
    {
      langKey: "vi",
      outFile: path.join(outputDir, "privacy.html"),
      canonicalUrl: `${normalizedSiteUrl}/privacy.html`,
      assetPrefix: "",
      langViHref: "privacy.html",
      langEnHref: "en/privacy.html",
    },
    {
      langKey: "en",
      outFile: path.join(outputDir, "en/privacy.html"),
      canonicalUrl: `${normalizedSiteUrl}/en/privacy.html`,
      assetPrefix: "../",
      langViHref: "../privacy.html",
      langEnHref: "privacy.html",
    },
  ];

  for (const variant of privacyVariants) {
    const c = SITE_CONTENT[variant.langKey];
    const p = c.privacyPage;
    const ogImageUrl = `${normalizedSiteUrl}/${c.ogImagePath}`;
    const tokens = {
      LANG: c.lang,
      META_TITLE: p.metaTitle,
      META_DESCRIPTION: p.metaDescription,
      OG_TITLE: p.metaTitle,
      OG_DESCRIPTION: p.metaDescription,
      OG_LOCALE: c.locale,
      OG_ALTERNATE_LOCALE: c.alternateLocale,
      OG_IMAGE_URL: ogImageUrl,
      OG_IMAGE_ALT: c.ogImageAlt,
      CANONICAL_URL: variant.canonicalUrl,
      VI_URL: `${normalizedSiteUrl}/privacy.html`,
      EN_URL: `${normalizedSiteUrl}/en/privacy.html`,
      X_DEFAULT_URL: `${normalizedSiteUrl}/en/privacy.html`,
      ASSET_PREFIX: variant.assetPrefix,
      SKIP_TEXT: c.nav.skip,
      LANG_ARIA: c.nav.languageAria,
      LANG_VI_HREF: variant.langViHref,
      LANG_EN_HREF: variant.langEnHref,
      LANG_VI_CURRENT: variant.langKey === "vi" ? ' aria-current="page"' : "",
      LANG_EN_CURRENT: variant.langKey === "en" ? ' aria-current="page"' : "",
      THEME_DARK_LABEL: c.nav.themeDark,
      THEME_LIGHT_LABEL: c.nav.themeLight,
      BACK_HOME: p.backHome,
      PAGE_TITLE: p.title,
      PAGE_SUBTITLE: p.subtitle,
      SECTIONS_HTML: renderPrivacySectionsHtml(p.sections),
      CONTACT_HTML: p.contactHtml,
    };
    const rendered = renderTemplate(privacyTemplate, tokens, privacyRawKeys);
    await writeFile(variant.outFile, rendered);
  }

  await writeFile(path.join(outputDir, "sitemap.xml"), buildSitemapXml(normalizedSiteUrl, releaseInfo.publishedDate));
  await writeFile(path.join(outputDir, "robots.txt"), buildRobotsTxt(normalizedSiteUrl));
  await writeFile(path.join(outputDir, "llms.txt"), buildLlmsTxt(normalizedSiteUrl, repository, releaseInfo));
  await writeFile(path.join(outputDir, "site.webmanifest"), buildWebManifest());
  await writeFile(
    path.join(outputDir, "release.json"),
    JSON.stringify(
      {
        tag: releaseInfo.tag,
        prerelease: releaseInfo.prerelease,
        url: releaseInfo.releaseUrl,
        publishedAt: releaseInfo.publishedAt,
        assets: [windows64, windows86, source, checksums].filter(Boolean).map(
          ({ name, size, browser_download_url }) => ({
            name,
            size,
            url: browser_download_url,
          }),
        ),
      },
      null,
      2,
    ) + "\n",
  );

  return releaseInfo;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const info = await buildSite();
  console.log(`Built build/site with downloads from ${info.tag}.`);
}
