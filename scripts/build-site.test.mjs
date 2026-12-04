// Independent tests for scripts/build-site.mjs, written against its public contract only.
// Run with: node --test scripts/build-site.test.mjs

import { test, describe, before, after } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, rm, readFile, readdir, stat } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { buildSite } from "./build-site.mjs";

const rootDir = path.resolve(fileURLToPath(new URL("..", import.meta.url)));

const DEFAULT_REPOSITORY = "dinhgia2106/VIMEK";
const DEFAULT_SITE_URL = "https://dinhgia2106.github.io/VIMEK";
const CUSTOM_SITE_URL_INPUT = "https://vimek.example.com/";
const CUSTOM_SITE_URL = "https://vimek.example.com";

const VERSION = "1.2.3";
const TAG = `v${VERSION}`;
const PUBLISHED_AT = "2026-11-20T10:15:30Z";
const PUBLISHED_DATE = "2026-11-20";

const HTML_PAGES = [
  { file: "index.html", lang: "vi", self: "/", other: "/en/", viUrl: "/", enUrl: "/en/" },
  { file: "en/index.html", lang: "en", self: "/en/", other: "/", viUrl: "/", enUrl: "/en/" },
  {
    file: "privacy.html",
    lang: "vi",
    self: "/privacy.html",
    other: "/en/privacy.html",
    viUrl: "/privacy.html",
    enUrl: "/en/privacy.html",
  },
  {
    file: "en/privacy.html",
    lang: "en",
    self: "/en/privacy.html",
    other: "/privacy.html",
    viUrl: "/privacy.html",
    enUrl: "/en/privacy.html",
  },
];

const METADATA_FILES = ["sitemap.xml", "robots.txt", "llms.txt", "site.webmanifest", "release.json"];

const STATIC_FILES = [
  "favicon.svg",
  "styles.css",
  "app.js",
  "assets/og-vi.png",
  "assets/og-en.png",
  "assets/favicon-48.png",
  "assets/apple-touch-icon.png",
  "assets/icon-192.png",
  "assets/support-techcombank.png",
];

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

function downloadUrl(repository, tag, name) {
  return `https://github.com/${repository}/releases/download/${tag}/${name}`;
}

function makeRelease({ repository = DEFAULT_REPOSITORY, tag = TAG, urlTag = tag } = {}) {
  const names = [
    `VIMEK-${VERSION}-Windows-x64.zip`,
    `VIMEK-${VERSION}-Windows-x86.zip`,
    `VIMEK-${VERSION}-source.zip`,
    "SHA256SUMS.txt",
  ];
  return {
    tag_name: tag,
    prerelease: false,
    html_url: `https://github.com/${repository}/releases/tag/${urlTag}`,
    published_at: PUBLISHED_AT,
    assets: names.map((name, index) => ({
      name,
      size: 1_000_000 + index * 1000,
      browser_download_url: downloadUrl(repository, urlTag, name),
    })),
  };
}

const X64_URL = downloadUrl(DEFAULT_REPOSITORY, TAG, `VIMEK-${VERSION}-Windows-x64.zip`);

async function makeTempDir(prefix = "vimek-site-test-") {
  return mkdtemp(path.join(os.tmpdir(), prefix));
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

async function exists(p) {
  try {
    await stat(p);
    return true;
  } catch {
    return false;
  }
}

async function walk(dir) {
  const out = [];
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) out.push(...(await walk(full)));
    else out.push(full);
  }
  return out;
}

function decodeEntities(value) {
  return value
    .replace(/&quot;/g, '"')
    .replace(/&#0*39;/g, "'")
    .replace(/&#x0*27;/gi, "'")
    .replace(/&apos;/g, "'")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&amp;/g, "&");
}

function parseAttrs(tag) {
  const attrs = {};
  const body = tag.replace(/^<\s*[a-zA-Z0-9-]+/, "").replace(/\/?\s*>$/, "");
  const re = /([^\s=<>/"']+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+)))?/g;
  for (const m of body.matchAll(re)) {
    const name = m[1].toLowerCase();
    const raw = m[2] ?? m[3] ?? m[4] ?? "";
    if (!(name in attrs)) attrs[name] = decodeEntities(raw);
  }
  return attrs;
}

function findTags(html, tagName) {
  const re = new RegExp(`<${tagName}\\b[^>]*>`, "gi");
  return [...html.matchAll(re)].map((m) => parseAttrs(m[0]));
}

function stripScriptBodies(html) {
  return html.replace(/(<script\b[^>]*>)[\s\S]*?<\/script>/gi, "$1</script>");
}

function metaContent(html, key) {
  const metas = findTags(html, "meta").filter((a) => a.name === key || a.property === key);
  return metas.map((a) => a.content);
}

function linkHrefs(html, predicate) {
  return findTags(html, "link")
    .filter(predicate)
    .map((a) => a.href);
}

function relTokens(attrs) {
  return (attrs.rel || "").toLowerCase().split(/\s+/).filter(Boolean);
}

function assertNoDoubleSlash(url, context) {
  const withoutScheme = url.replace(/^https?:\/\//, "");
  assert.ok(!withoutScheme.includes("//"), `${context}: URL contains a double slash: ${url}`);
}

function isSkippedRef(ref) {
  return ref === "" || ref.startsWith("//") || /^(#|https?:|mailto:|data:|javascript:|tel:)/i.test(ref);
}

/**
 * Resolve a local href/src from an HTML file to a file path inside outputDir.
 * Directories resolve to their index.html. Returns { target, reason }.
 */
async function resolveLocalRef(outputDir, htmlPath, ref) {
  let clean = ref.split("#")[0].split("?")[0];
  try {
    clean = decodeURIComponent(clean);
  } catch {
    return { target: null, reason: "invalid percent-encoding" };
  }
  if (clean.startsWith("/")) {
    return { target: null, reason: "root-absolute path breaks under a sub-path deployment" };
  }
  let target = path.resolve(path.dirname(htmlPath), clean === "" ? "." : clean);
  const rel = path.relative(outputDir, target);
  if (rel.startsWith("..") || path.isAbsolute(rel)) {
    return { target: null, reason: "resolves outside outputDir" };
  }
  try {
    const st = await stat(target);
    if (st.isDirectory()) target = path.join(target, "index.html");
  } catch {
    return { target: null, reason: "does not exist" };
  }
  if (!(await exists(target))) return { target: null, reason: "directory without index.html" };
  return { target, reason: null };
}

/** Resolve either a local ref or an absolute site URL to a file path inside outputDir. */
async function resolveAnyRef(outputDir, siteUrl, htmlPath, ref) {
  if (ref.startsWith(`${siteUrl}/`) || ref === siteUrl) {
    const rest = ref.slice(siteUrl.length).replace(/^\//, "").split("#")[0].split("?")[0];
    let target = path.join(outputDir, rest);
    if (rest === "" || rest.endsWith("/")) target = path.join(target, "index.html");
    return (await exists(target)) ? target : null;
  }
  if (isSkippedRef(ref)) return null;
  const { target } = await resolveLocalRef(outputDir, htmlPath, ref);
  return target;
}

function extractJsonLdBlocks(html) {
  const re = /<script\b[^>]*type\s*=\s*["']application\/ld\+json["'][^>]*>([\s\S]*?)<\/script>/gi;
  return [...html.matchAll(re)].map((m) => m[1]);
}

function collectTypedNodes(value, out = []) {
  if (Array.isArray(value)) {
    for (const item of value) collectTypedNodes(item, out);
  } else if (value && typeof value === "object") {
    if ("@type" in value) out.push(value);
    for (const v of Object.values(value)) collectTypedNodes(v, out);
  }
  return out;
}

function hasType(node, type) {
  const t = node["@type"];
  return Array.isArray(t) ? t.includes(type) : t === type;
}

function collectStrings(value, out = []) {
  if (typeof value === "string") out.push(value);
  else if (Array.isArray(value)) value.forEach((v) => collectStrings(v, out));
  else if (value && typeof value === "object") Object.values(value).forEach((v) => collectStrings(v, out));
  return out;
}

function headerOf(html) {
  const m = html.match(/<header\b[\s\S]*?<\/header>/i);
  return m ? m[0] : null;
}

// ---------------------------------------------------------------------------
// Main build with a custom site URL that has a trailing slash
// ---------------------------------------------------------------------------

describe("buildSite with custom siteUrl and mock release", () => {
  let outputDir;
  const pages = {};

  before(async () => {
    outputDir = await makeTempDir();
    await buildSite({
      rootDir,
      outputDir,
      siteUrl: CUSTOM_SITE_URL_INPUT,
      repository: DEFAULT_REPOSITORY,
      release: makeRelease(),
    });
    for (const page of HTML_PAGES) {
      pages[page.file] = await readFile(path.join(outputDir, page.file), "utf8");
    }
  });

  after(async () => {
    if (outputDir) await rm(outputDir, { recursive: true, force: true });
  });

  test("writes all expected HTML pages with the correct lang attribute", () => {
    for (const page of HTML_PAGES) {
      const html = pages[page.file];
      const htmlTag = findTags(html, "html")[0];
      assert.ok(htmlTag, `${page.file}: missing <html> tag`);
      assert.equal(htmlTag.lang, page.lang, `${page.file}: wrong lang attribute`);
    }
  });

  test("writes discovery files and copies static files", async () => {
    for (const rel of [...METADATA_FILES, ...STATIC_FILES]) {
      assert.ok(await exists(path.join(outputDir, rel)), `missing output file: ${rel}`);
    }
  });

  test("leaves no unreplaced {{...}} placeholders in generated text files", async () => {
    const files = (await walk(outputDir)).filter((f) =>
      /\.(html|xml|txt|json|webmanifest)$/i.test(f),
    );
    assert.ok(files.length >= HTML_PAGES.length + METADATA_FILES.length);
    for (const file of files) {
      const content = await readFile(file, "utf8");
      const match = content.match(/\{\{[^{}]*\}\}/);
      assert.equal(
        match,
        null,
        `${path.relative(outputDir, file)} contains placeholder ${match && match[0]}`,
      );
    }
  });

  test("canonical and hreflang links are correct and normalized", () => {
    for (const page of HTML_PAGES) {
      const html = pages[page.file];
      const ctx = page.file;

      const canonicals = linkHrefs(html, (a) => relTokens(a).includes("canonical"));
      assert.equal(canonicals.length, 1, `${ctx}: expected exactly one canonical link`);
      assert.equal(canonicals[0], `${CUSTOM_SITE_URL}${page.self}`, `${ctx}: wrong canonical`);

      const alternates = findTags(html, "link").filter(
        (a) => relTokens(a).includes("alternate") && a.hreflang,
      );
      const byLang = (lang) =>
        alternates.filter((a) => a.hreflang.toLowerCase() === lang).map((a) => a.href);

      assert.deepEqual(byLang("vi"), [`${CUSTOM_SITE_URL}${page.viUrl}`], `${ctx}: hreflang=vi`);
      assert.deepEqual(byLang("en"), [`${CUSTOM_SITE_URL}${page.enUrl}`], `${ctx}: hreflang=en`);
      assert.deepEqual(
        byLang("x-default"),
        [`${CUSTOM_SITE_URL}${page.enUrl}`],
        `${ctx}: hreflang=x-default should point to the English URL`,
      );

      for (const url of [...canonicals, ...alternates.map((a) => a.href)]) {
        assertNoDoubleSlash(url, ctx);
      }
      assert.ok(!html.includes("vimek.example.com//"), `${ctx}: double slash after host`);
    }
  });

  test("SEO head and heading tags are present on every page", () => {
    for (const page of HTML_PAGES) {
      const html = pages[page.file];
      const ctx = page.file;

      const title = html.match(/<title\b[^>]*>([\s\S]*?)<\/title>/i);
      assert.ok(title && title[1].trim().length > 0, `${ctx}: empty or missing <title>`);

      const desc = metaContent(html, "description");
      assert.equal(desc.length, 1, `${ctx}: expected one meta description`);
      assert.ok(desc[0] && desc[0].trim().length > 0, `${ctx}: empty meta description`);

      const h1Count = (html.match(/<h1[\s>]/gi) || []).length;
      assert.equal(h1Count, 1, `${ctx}: expected exactly one <h1>`);

      for (const key of ["og:title", "og:description", "og:url", "og:image", "twitter:card"]) {
        const values = metaContent(html, key);
        assert.ok(values.length >= 1, `${ctx}: missing ${key}`);
        assert.ok(values[0] && values[0].trim().length > 0, `${ctx}: empty ${key}`);
      }

      assert.equal(metaContent(html, "og:url")[0], `${CUSTOM_SITE_URL}${page.self}`, `${ctx}: og:url`);
      const ogImage = metaContent(html, "og:image")[0];
      assert.ok(
        ogImage.startsWith(`${CUSTOM_SITE_URL}/`),
        `${ctx}: og:image must be absolute under the site URL, got ${ogImage}`,
      );
      assertNoDoubleSlash(ogImage, ctx);
    }
  });

  test("Vietnamese home page has pre-rendered keywords, demo text, and FAQ", () => {
    const html = pages["index.html"];
    for (const term of ["Bộ gõ tiếng Việt", "Windows", "Telex", "VNI", "AI", "Rust"]) {
      assert.ok(html.includes(term), `index.html missing term: ${term}`);
    }
    assert.match(html, /WASD|W\/A\/S\/D/, "index.html missing WASD or W/A/S/D");
    assert.ok(html.includes("homnaytroidepqua"), "index.html missing demo input text");
    assert.ok(html.includes("hôm nay trời đẹp quá"), "index.html missing demo output text");
    assert.match(html, /<details[\s>]/i, "index.html missing <details> FAQ items");
  });

  test("English home page has pre-rendered keywords and FAQ", () => {
    const html = pages["en/index.html"];
    for (const term of ["Vietnamese", "Windows", "Telex", "VNI", "AI", "Rust"]) {
      assert.ok(html.includes(term), `en/index.html missing term: ${term}`);
    }
    assert.match(html, /<details[\s>]/i, "en/index.html missing <details> FAQ items");
  });

  test("header language switcher uses real links instead of buttons", async () => {
    const pairs = [
      ["index.html", "en/index.html"],
      ["en/index.html", "index.html"],
      ["privacy.html", "en/privacy.html"],
      ["en/privacy.html", "privacy.html"],
    ];
    for (const [file, counterpart] of pairs) {
      const header = headerOf(pages[file]);
      assert.ok(header, `${file}: missing <header>`);
      assert.doesNotMatch(
        header,
        /<button\b[^>]*(?:data-lang|\slang\s*=|hreflang)/i,
        `${file}: language switcher should not be a <button>`,
      );
      const htmlPath = path.join(outputDir, file);
      const expected = path.join(outputDir, counterpart);
      let found = false;
      for (const a of findTags(header, "a")) {
        if (!a.href) continue;
        const target = await resolveAnyRef(outputDir, CUSTOM_SITE_URL, htmlPath, a.href);
        if (target && path.resolve(target) === path.resolve(expected)) {
          found = true;
          break;
        }
      }
      assert.ok(found, `${file}: header has no <a href> linking to ${counterpart}`);
    }
  });

  test("JSON-LD blocks are safe, valid, and describe the site, app, and FAQ", () => {
    for (const file of ["index.html", "en/index.html"]) {
      const blocks = extractJsonLdBlocks(pages[file]);
      assert.ok(blocks.length >= 1, `${file}: no JSON-LD blocks`);

      const nodes = [];
      for (const block of blocks) {
        assert.ok(!/<\/script/i.test(block), `${file}: JSON-LD contains raw </script>`);
        let data;
        assert.doesNotThrow(() => {
          data = JSON.parse(block);
        }, `${file}: JSON-LD does not parse`);
        collectTypedNodes(data, nodes);
      }

      assert.ok(nodes.some((n) => hasType(n, "WebSite")), `${file}: missing WebSite`);

      const apps = nodes.filter((n) => hasType(n, "SoftwareApplication"));
      assert.ok(apps.length >= 1, `${file}: missing SoftwareApplication`);
      const app = apps[0];
      assert.equal(app.softwareVersion, VERSION, `${file}: softwareVersion should omit leading v`);
      assert.ok(
        collectStrings(app).includes(X64_URL),
        `${file}: SoftwareApplication should reference the x64 download URL`,
      );

      const faqs = nodes.filter((n) => hasType(n, "FAQPage"));
      assert.ok(faqs.length >= 1, `${file}: missing FAQPage`);
      const entities = [].concat(faqs[0].mainEntity || []);
      assert.ok(entities.length >= 4, `${file}: FAQPage needs at least 4 entries`);
      for (const q of entities) {
        assert.ok(hasType(q, "Question"), `${file}: FAQ entry should be a Question`);
        assert.ok(typeof q.name === "string" && q.name.trim(), `${file}: FAQ question name empty`);
        const answer = q.acceptedAnswer;
        assert.ok(answer && hasType(answer, "Answer"), `${file}: FAQ entry missing Answer`);
        assert.ok(
          typeof answer.text === "string" && answer.text.trim(),
          `${file}: FAQ answer text empty`,
        );
      }
    }
  });

  test("every local href and src resolves to a file inside outputDir", async () => {
    const failures = [];
    let checked = 0;
    for (const page of HTML_PAGES) {
      const htmlPath = path.join(outputDir, page.file);
      const html = stripScriptBodies(pages[page.file]);
      for (const m of html.matchAll(/<[a-zA-Z][^>]*>/g)) {
        const attrs = parseAttrs(m[0]);
        for (const key of ["href", "src"]) {
          if (!(key in attrs)) continue;
          const ref = attrs[key].trim();
          if (isSkippedRef(ref)) continue;
          checked += 1;
          const { target, reason } = await resolveLocalRef(outputDir, htmlPath, ref);
          if (!target) failures.push(`${page.file}: ${key}="${ref}" (${reason})`);
        }
      }
    }
    assert.ok(checked > 0, "expected at least one local href/src to check");
    assert.deepEqual(failures, [], `broken local references:\n${failures.join("\n")}`);
  });

  test("sitemap.xml lists all canonical URLs with the release lastmod date", async () => {
    const xml = await readFile(path.join(outputDir, "sitemap.xml"), "utf8");
    const locs = [...xml.matchAll(/<loc>\s*([^<]+?)\s*<\/loc>/g)].map((m) => m[1]);
    for (const page of HTML_PAGES) {
      const url = `${CUSTOM_SITE_URL}${page.self}`;
      assert.ok(locs.includes(url), `sitemap.xml missing ${url}`);
    }
    for (const loc of locs) assertNoDoubleSlash(loc, "sitemap.xml");
    assert.ok(
      xml.includes(`<lastmod>${PUBLISHED_DATE}</lastmod>`),
      "sitemap.xml lastmod should match release.published_at date",
    );
    const lastmods = [...xml.matchAll(/<lastmod>([^<]*)<\/lastmod>/g)].map((m) => m[1]);
    for (const value of lastmods) assert.match(value, /^\d{4}-\d{2}-\d{2}$/);
  });

  test("robots.txt points to the sitemap", async () => {
    const robots = await readFile(path.join(outputDir, "robots.txt"), "utf8");
    assert.ok(
      robots.includes(`Sitemap: ${CUSTOM_SITE_URL}/sitemap.xml`),
      "robots.txt should reference the normalized sitemap URL",
    );
  });

  test("llms.txt mentions VIMEK and the site URLs", async () => {
    const llms = await readFile(path.join(outputDir, "llms.txt"), "utf8");
    assert.ok(llms.includes("VIMEK"), "llms.txt should mention VIMEK");
    assert.ok(llms.includes(`${CUSTOM_SITE_URL}/`), "llms.txt should mention the Vietnamese URL");
    assert.ok(llms.includes(`${CUSTOM_SITE_URL}/en/`), "llms.txt should mention the English URL");
    assert.ok(!llms.includes("vimek.example.com//"), "llms.txt has a double slash after host");
  });

  test("site.webmanifest is valid JSON with icons that exist", async () => {
    const manifest = JSON.parse(await readFile(path.join(outputDir, "site.webmanifest"), "utf8"));
    assert.ok(typeof manifest.name === "string" && manifest.name.includes("VIMEK"));
    assert.ok(Array.isArray(manifest.icons) && manifest.icons.length >= 1, "manifest needs icons");
    assert.ok(
      manifest.icons.some((icon) => String(icon.src).endsWith("icon-192.png")),
      "manifest should include icon-192.png",
    );
    for (const icon of manifest.icons) {
      let src = String(icon.src);
      if (src.startsWith(`${CUSTOM_SITE_URL}/`)) src = src.slice(CUSTOM_SITE_URL.length + 1);
      assert.ok(!/^https?:/.test(src), `manifest icon is external: ${icon.src}`);
      const file = path.join(outputDir, src.replace(/^\.?\//, ""));
      assert.ok(await exists(file), `manifest icon does not exist: ${icon.src}`);
    }
  });

  test("release.json is valid JSON and matches the release", async () => {
    const data = JSON.parse(await readFile(path.join(outputDir, "release.json"), "utf8"));
    const strings = collectStrings(data);
    assert.ok(
      strings.includes(VERSION) || strings.includes(TAG),
      "release.json should contain the release version",
    );
    assert.ok(strings.includes(X64_URL), "release.json should contain the x64 download URL");
  });
});

// ---------------------------------------------------------------------------
// Defaults
// ---------------------------------------------------------------------------

describe("buildSite defaults", () => {
  test("uses the default siteUrl and repository when omitted", async () => {
    const outputDir = await makeTempDir();
    try {
      await buildSite({ rootDir, outputDir, release: makeRelease() });
      const html = await readFile(path.join(outputDir, "index.html"), "utf8");
      const canonicals = linkHrefs(html, (a) => relTokens(a).includes("canonical"));
      assert.deepEqual(canonicals, [`${DEFAULT_SITE_URL}/`]);
      const enHtml = await readFile(path.join(outputDir, "en/index.html"), "utf8");
      const enCanonicals = linkHrefs(enHtml, (a) => relTokens(a).includes("canonical"));
      assert.deepEqual(enCanonicals, [`${DEFAULT_SITE_URL}/en/`]);
      const robots = await readFile(path.join(outputDir, "robots.txt"), "utf8");
      assert.ok(robots.includes(`Sitemap: ${DEFAULT_SITE_URL}/sitemap.xml`));
    } finally {
      await rm(outputDir, { recursive: true, force: true });
    }
  });
});

// ---------------------------------------------------------------------------
// Security and error handling
// ---------------------------------------------------------------------------

describe("buildSite security and error handling", () => {
  test("rejects when the Windows x64 asset is missing", async () => {
    const outputDir = await makeTempDir();
    try {
      const release = makeRelease();
      release.assets = release.assets.filter((a) => !a.name.endsWith("-Windows-x64.zip"));
      await assert.rejects(buildSite({ rootDir, outputDir, release }));
    } finally {
      await rm(outputDir, { recursive: true, force: true });
    }
  });

  test("rejects when a required asset other than x64 is missing", async () => {
    const outputDir = await makeTempDir();
    try {
      const release = makeRelease();
      release.assets = release.assets.filter((a) => a.name !== "SHA256SUMS.txt");
      await assert.rejects(buildSite({ rootDir, outputDir, release }));
    } finally {
      await rm(outputDir, { recursive: true, force: true });
    }
  });

  test("rejects download URLs outside the repository releases path", async () => {
    const badUrls = [
      `https://evil.example.com/${DEFAULT_REPOSITORY}/releases/download/${TAG}/x.zip`,
      `https://github.com/${DEFAULT_REPOSITORY}-evil/releases/download/${TAG}/x.zip`,
      `https://github.com/${DEFAULT_REPOSITORY}/releases/download/../../../../attacker/repo/releases/download/${TAG}/x.zip`,
      `http://github.com/${DEFAULT_REPOSITORY}/releases/download/${TAG}/x.zip`,
      `javascript:alert(1)//https://github.com/${DEFAULT_REPOSITORY}/releases/download/`,
    ];
    for (const badUrl of badUrls) {
      const outputDir = await makeTempDir();
      try {
        const release = makeRelease();
        const x64 = release.assets.find((a) => a.name.endsWith("-Windows-x64.zip"));
        x64.browser_download_url = badUrl;
        await assert.rejects(
          buildSite({ rootDir, outputDir, release }),
          undefined,
          `should reject ${badUrl}`,
        );
      } finally {
        await rm(outputDir, { recursive: true, force: true });
      }
    }
  });

  test("rejects invalid release html_url and query-bearing siteUrl", async () => {
    const outputDir = await makeTempDir();
    try {
      const release = makeRelease();
      release.html_url = "javascript:alert(document.domain)";
      await assert.rejects(buildSite({ rootDir, outputDir, release }));

      await assert.rejects(
        buildSite({
          rootDir,
          outputDir,
          siteUrl: "https://vimek.example.com/?campaign=1",
          release: makeRelease(),
        }),
      );
    } finally {
      await rm(outputDir, { recursive: true, force: true });
    }
  });

  test("validates download URLs against a custom repository", async () => {
    const outputDir = await makeTempDir();
    try {
      // Assets point at the default repository, but a different repository is configured.
      await assert.rejects(
        buildSite({ rootDir, outputDir, repository: "someone/else", release: makeRelease() }),
      );
    } finally {
      await rm(outputDir, { recursive: true, force: true });
    }
  });

  test("HTML-escapes special characters in tag_name and html_url", async () => {
    const outputDir = await makeTempDir();
    try {
      const release = makeRelease({ urlTag: TAG });
      release.tag_name = `${TAG}<script>alert("tag")</script>&x`;
      release.html_url = `https://github.com/${DEFAULT_REPOSITORY}/releases/tag/${TAG}?a="><script>alert(2)</script>&b=1`;
      await buildSite({ rootDir, outputDir, release });

      let sawEscaped = false;
      for (const page of HTML_PAGES) {
        const html = await readFile(path.join(outputDir, page.file), "utf8");
        assert.ok(!html.includes('<script>alert("tag")'), `${page.file}: raw tag_name injected`);
        assert.ok(!html.includes("<script>alert(2)"), `${page.file}: raw html_url injected`);
        assert.ok(!html.includes('"><script'), `${page.file}: attribute breakout from html_url`);
        if (/&lt;script&gt;|%3Cscript%3E/i.test(html)) sawEscaped = true;

        for (const block of extractJsonLdBlocks(html)) {
          assert.doesNotThrow(() => JSON.parse(block), `${page.file}: JSON-LD broken by payload`);
        }
      }
      assert.ok(sawEscaped, "expected the payload to appear in escaped form in at least one page");
    } finally {
      await rm(outputDir, { recursive: true, force: true });
    }
  });
});
