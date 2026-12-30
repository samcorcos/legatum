// Renders Legatum's front-door, store, social, and video end-card images from the painted key-art masters,
// compositing the real vector wordmark (app/src/assets/icons/logo-legatum.svg) and bundled Cormorant typeface.
// Never let an image model draw text; keep README banner and OG card to wordmark + tagline only (user, 2026-11-22).
// The painted dark storm-cloud sky holds the wordmark directly with at most a faint soft shadow behind the letters
// (no dark CSS gradient hiding the city or sunrise).
//
// Usage:
//   node docs/media/src/banner.mjs                  renders docs/media/banner.jpg (3200x1120)
//   node docs/media/src/banner.mjs og               renders app/public/og.jpg (1200x630)
//   node docs/media/src/banner.mjs all              renders every target in TARGETS
//   node docs/media/src/banner.mjs <name> [...]     renders specific target(s) by name
//   node docs/media/src/banner.mjs --list           prints the table of targets and dimensions
//
// Environment overrides:
//   LEGATUM_ART_WIDE    path to wide key-art master (default: ~/LegatumData/media-masters/art/marketing-keyart-wide.png)
//   LEGATUM_ART_TALL    path to tall key-art master (default: ~/LegatumData/media-masters/art/marketing-keyart-tall.png)
//   LEGATUM_ART_YOUTUBE path to upward-outpainted YouTube sky master (default: ~/LegatumData/media-masters/art/marketing-keyart-youtube.png)
//   LEGATUM_STORE_DIR   output directory for store/social images (default: ~/LegatumData/media-masters/store)
//   LEGATUM_APP_PKG     path to app/package.json holding playwright and @fontsource/cormorant
import { createRequire } from "node:module";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { launchChromium } from "../../../tools/art/launch-chromium.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../../..");

const DATA_ROOT = join(homedir(), "LegatumData", "media-masters");
const STORE_DIR = process.env.LEGATUM_STORE_DIR ?? join(DATA_ROOT, "store");

function resolveMaster(envVar, externalPath, repoRelPath) {
  for (const candidate of [process.env[envVar], externalPath, join(root, repoRelPath)]) {
    if (candidate && existsSync(candidate)) return candidate;
  }
  throw new Error(
    `Missing key-art master (${envVar}). Checked:\n  - ${externalPath}\n  - ${join(root, repoRelPath)}\n` +
      `Fetch archived masters with tools/art/fetch-sources.py or set ${envVar}.`,
  );
}

// Tighten only the outer viewBox of logo-legatum.svg (leaving every path and stroke untouched) so the L's
// left vertical stroke edge (12.5 - 3.2/2 = 10.9) sits flush at x=0 and aligns exactly with the tagline below.
function flushWordmarkSvg(rawSvg) {
  return rawSvg.replace('viewBox="0 0 236 50"', 'viewBox="10.9 8.4 214.2 39.2"');
}

// Extract the exact A-stroke and inner four-point star paths verbatim from app/src/assets/icons/logo-legatum.svg
// so the square avatar uses the project's own logo shape rather than a redrawn substitute.
function extractLogoMarkSvg(rawSvg) {
  const strokePath = rawSvg.match(/<path[^>]*stroke-width="3\.2"[^>]*d="([^"]+)"/)?.[1];
  const aSeg = strokePath?.match(/M104\.5 38L116\.5 10L128\.5 38/)?.[0];
  const innerStar = rawSvg.match(/<path d="(M116\.5 25[^"]+)"/)?.[1];
  if (!aSeg || !innerStar) {
    throw new Error("Could not extract verbatim A + star paths from app/src/assets/icons/logo-legatum.svg");
  }
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="98.5 4.8 36 36">` +
    `<path fill="none" stroke="#f2ead8" stroke-width="3.2" stroke-linecap="butt" stroke-linejoin="miter" stroke-miterlimit="2" d="${aSeg}"/>` +
    `<path fill="#d6b25c" d="${innerStar}"/>` +
    `</svg>`
  );
}

const SOFT_LOGO_SHADOW = "0 4px 18px rgba(10,7,4,.72)";
const SOFT_TEXT_SHADOW = "0 3px 16px rgba(10,7,4,.92), 0 1px 4px rgba(10,7,4,.95)";

// Steam sizes verified against Valve's post-August 2024 Steamworks Store & Library Graphical Assets specification.
export const TARGETS = [
  {
    name: "banner",
    out: "docs/media/banner.jpg",
    width: 3200,
    height: 1120,
    type: "jpeg",
    quality: 90,
    master: "wide",
    layout: "sky-left",
    tagline: true,
    frame: { inset: 34, inner: 11, border: 3, innerBorder: 2 },
    bgPos: "center 24%",
    logoWidth: 1020,
    left: 148,
    topPx: 112,
    taglineSize: 74,
    taglineGap: 34,
    taglineMaxW: 1100,
  },
  {
    name: "og",
    out: "app/public/og.jpg",
    width: 1200,
    height: 630,
    type: "jpeg",
    quality: 90,
    master: "wide",
    layout: "sky-left",
    tagline: true,
    frame: { inset: 18, inner: 6, border: 1.5, innerBorder: 1 },
    bgPos: "center 0%",
    logoWidth: 430,
    left: 58,
    topPx: 44,
    taglineSize: 32,
    taglineGap: 14,
    taglineMaxW: 460,
  },
  {
    name: "github-social",
    out: join(STORE_DIR, "github-social.png"),
    width: 1280,
    height: 640,
    type: "png",
    master: "wide",
    layout: "sky-left",
    tagline: true,
    // GitHub recommends keeping content inside a 40px safe margin around edges.
    frame: { inset: 22, inner: 7, border: 1.5, innerBorder: 1 },
    bgPos: "center 0%",
    logoWidth: 450,
    left: 66,
    topPx: 46,
    taglineSize: 34,
    taglineGap: 15,
    taglineMaxW: 480,
  },
  {
    name: "steam-header",
    out: join(STORE_DIR, "steam-header-capsule.png"),
    width: 920,
    height: 430,
    type: "png",
    master: "wide",
    layout: "sky-left",
    tagline: false,
    frame: null,
    bgPos: "center 20%",
    logoWidth: 390,
    left: 36,
    topPx: 38,
  },
  {
    name: "steam-small",
    out: join(STORE_DIR, "steam-small-capsule.png"),
    width: 462,
    height: 174,
    type: "png",
    master: "wide",
    layout: "sky-left",
    // Valve guidance: small capsule scales down to 184x69 and 120x45. Tight crop on the rim-lit rider
    // on the right with the wordmark filling ~67% of image width across clear dark sky, rider's head clear.
    tagline: false,
    frame: null,
    bgSize: "118% auto",
    bgPos: "12% 18%",
    logoWidth: 308,
    left: 14,
    topPx: 18,
  },
  {
    name: "steam-main",
    out: join(STORE_DIR, "steam-main-capsule.png"),
    width: 1232,
    height: 706,
    type: "png",
    master: "wide",
    layout: "sky-left",
    tagline: false,
    frame: null,
    bgPos: "center 14%",
    logoWidth: 530,
    left: 52,
    topPx: 54,
  },
  {
    name: "steam-vertical",
    out: join(STORE_DIR, "steam-vertical-capsule.png"),
    width: 748,
    height: 896,
    type: "png",
    master: "tall",
    layout: "top-center-lockup",
    tagline: false,
    frame: null,
    bgPos: "center 72%",
    logoWidth: 540,
    topPx: 48,
  },
  {
    name: "steam-library-capsule",
    out: join(STORE_DIR, "steam-library-capsule.png"),
    width: 600,
    height: 900,
    type: "png",
    master: "tall",
    layout: "top-center-lockup",
    tagline: false,
    frame: null,
    bgPos: "center center",
    logoWidth: 462,
    topPx: 56,
  },
  {
    name: "steam-library-header",
    out: join(STORE_DIR, "steam-library-header.png"),
    width: 920,
    height: 430,
    type: "png",
    master: "wide",
    layout: "sky-left",
    tagline: false,
    frame: null,
    bgPos: "center 20%",
    logoWidth: 390,
    left: 36,
    topPx: 38,
  },
  {
    name: "steam-library-hero",
    out: join(STORE_DIR, "steam-library-hero.png"),
    width: 3840,
    height: 1240,
    type: "png",
    master: "wide",
    // Valve requirement: artwork only, NO wordmark or text (Steam overlays steam-library-logo.png).
    layout: "art-only",
    tagline: false,
    frame: null,
    bgPos: "center 28%",
  },
  {
    name: "steam-library-logo",
    out: join(STORE_DIR, "steam-library-logo.png"),
    width: 1280,
    height: 720,
    type: "png",
    omitBackground: true,
    master: null,
    layout: "logo-transparent",
    logoWidth: 1100,
    logoShadow: "0 8px 28px rgba(10,7,4,.72)",
  },
  {
    name: "x-header",
    out: join(STORE_DIR, "x-header.jpg"),
    width: 1500,
    height: 500,
    type: "jpeg",
    quality: 90,
    master: "wide",
    layout: "sky-left",
    tagline: true,
    frame: null,
    // Keep wordmark + tagline in the upper-left dark storm-cloud sky, clear of X's bottom-left circular avatar.
    bgPos: "center 22%",
    logoWidth: 460,
    left: 84,
    topPx: 44,
    taglineSize: 34,
    taglineGap: 18,
    taglineMaxW: 520,
  },
  {
    name: "youtube-banner",
    out: join(STORE_DIR, "youtube-banner.jpg"),
    width: 2560,
    height: 1440,
    type: "jpeg",
    quality: 90,
    master: "youtube",
    // YouTube safe area across mobile/tablet/desktop is 1546x423 centered (x: 507..2053, y: 508..931).
    // Uses the Nano Banana upward-outpainted 2560x1440 sky master (zero stretched/blurred CSS sky).
    layout: "youtube-safe",
    tagline: true,
    logoWidth: 880,
    taglineSize: 44,
    taglineGap: 10,
  },
  {
    name: "discord",
    out: join(STORE_DIR, "discord-banner.jpg"),
    width: 1920,
    height: 1080,
    type: "jpeg",
    quality: 90,
    master: "wide",
    layout: "sky-left",
    tagline: true,
    frame: { inset: 28, inner: 9, border: 2, innerBorder: 1 },
    bgPos: "center top",
    logoWidth: 660,
    left: 96,
    topPx: 72,
    taglineSize: 44,
    taglineGap: 20,
    taglineMaxW: 700,
  },
  {
    name: "avatar",
    out: join(STORE_DIR, "avatar.png"),
    width: 1024,
    height: 1024,
    type: "png",
    master: null,
    // Project's own wordmark A + four-point star shape alone on a dark warm-umber ground, crisp at 48 px.
    layout: "avatar-mark",
  },
  {
    name: "endcard-bg",
    out: join(STORE_DIR, "endcard-bg.png"),
    width: 2560,
    height: 1440,
    type: "png",
    master: "wide",
    // Clean 16:9 background for video end cards: gentle radial focus + signature double gilt frame, no text baked in.
    layout: "art-only",
    tagline: false,
    frame: { inset: 44, inner: 12, border: 2.5, innerBorder: 1.5 },
    bgPos: "center center",
    scrim:
      "radial-gradient(ellipse 68% 62% at 50% 48%, rgba(16,12,8,.68) 0%, rgba(16,12,8,.42) 56%, rgba(16,12,8,.16) 100%)",
  },
];

function buildHtml(t, { wordmarkSvg, markSvg, fontsDir, wideUrl, tallUrl, youtubeUrl }) {
  const face = (family, file, weight, style = "normal") =>
    `@font-face{font-family:'${family}';src:url('${pathToFileURL(file)}') format('woff2');font-weight:${weight};font-style:${style}}`;
  const fontCss =
    face("Cormorant", `${fontsDir}/cormorant-latin-600-italic.woff2`, 600, "italic") +
    face("Cormorant", `${fontsDir}/cormorant-latin-500-normal.woff2`, 500);

  const artUrl = t.master === "tall" ? tallUrl : t.master === "youtube" ? youtubeUrl : wideUrl;

  if (t.layout === "logo-transparent") {
    const svg = wordmarkSvg.replace(
      "<svg ",
      `<svg style="width:${t.logoWidth}px;display:block;filter:drop-shadow(${t.logoShadow})" `,
    );
    return `<!doctype html><meta charset=utf-8><style>
html,body{margin:0;width:${t.width}px;height:${t.height}px;background:transparent;display:flex;align-items:center;justify-content:center;color:#f2ead8}
</style>${svg}`;
  }

  if (t.layout === "avatar-mark") {
    // Pure project logo mark (exact A + four-point star from logo-legatum.svg) on Legatum's dark --mt-ground (#1d160d).
    return `<!doctype html><meta charset=utf-8><style>
html,body{margin:0;width:${t.width}px;height:${t.height}px;background:#1d160d;display:flex;align-items:center;justify-content:center}
svg{width:840px;height:840px;display:block}
</style>${markSvg}`;
  }

  const frameCss = t.frame
    ? `.frame{position:absolute;inset:${t.frame.inset}px;border:${t.frame.border}px solid rgba(214,178,92,.56);pointer-events:none}
.frame::after{content:"";position:absolute;inset:${t.frame.inner}px;border:${t.frame.innerBorder}px solid rgba(242,234,216,.22)}`
    : "";
  const frameEl = t.frame ? `<div class=frame></div>` : "";

  if (t.layout === "youtube-safe") {
    const svg = wordmarkSvg.replace(
      "<svg ",
      `<svg style="width:${t.logoWidth}px;display:block;filter:drop-shadow(${SOFT_LOGO_SHADOW})" `,
    );
    // Safe zone: 1546x423 centered inside 2560x1440 (left: 507px, top: 508px).
    // Uses the full 2560x1440 Nano Banana upward-outpainted master directly at 1:1 with zero blurred or
    // stretched sky extension, sizing the wordmark as large as the safe area allows in the dark upper-left clouds.
    return `<!doctype html><meta charset=utf-8><style>
${fontCss}
html,body{margin:0;width:${t.width}px;height:${t.height}px;overflow:hidden;position:relative;background:#1a1510}
.b{position:relative;width:${t.width}px;height:${t.height}px;overflow:hidden;background:#1a1510 url('${artUrl}') center/cover no-repeat}
.safe{position:absolute;left:507px;top:508px;width:1546px;height:423px}
.in{position:absolute;left:18px;top:10px;color:#f2ead8}
.t{font:italic 600 ${t.taglineSize}px/1.10 Cormorant;margin:${t.taglineGap}px 0 0;padding:0;color:#f2ead8;text-shadow:${SOFT_TEXT_SHADOW}}
</style><div class=b><div class=safe><div class=in>${svg}<p class=t>Empires rise and fall.<br>Some are remembered.</p></div></div></div>`;
  }

  const shadow = t.logoShadow ?? SOFT_LOGO_SHADOW;
  const svg =
    t.layout === "art-only"
      ? ""
      : wordmarkSvg.replace("<svg ", `<svg style="width:${t.logoWidth}px;display:block;filter:drop-shadow(${shadow})" `);
  const taglineEl = t.tagline ? `<p class=t>Empires rise and fall.<br>Some are remembered.</p>` : "";

  let posCss = "";
  if (t.layout === "sky-left") {
    posCss = `.in{position:absolute;left:${t.left}px;top:${t.topPx}px;color:#f2ead8}`;
  } else if (t.layout === "top-center-lockup") {
    posCss = `.in{position:absolute;left:50%;top:${t.topPx}px;transform:translateX(-50%);text-align:center;color:#f2ead8}.in svg{margin:0 auto}`;
  }

  const tagCss = t.tagline
    ? `.t{font:italic 600 ${t.taglineSize}px/1.16 Cormorant;margin:${t.taglineGap}px 0 0;padding:0;max-width:${t.taglineMaxW}px;color:#f2ead8;text-shadow:${SOFT_TEXT_SHADOW}}`
    : "";

  const contentEl = t.layout === "art-only" ? "" : `<div class=in>${svg}${taglineEl}</div>`;
  const bgSize = t.bgSize ?? "cover";
  const scrimCss = t.scrim ? `.b::before{content:"";position:absolute;inset:0;background:${t.scrim}}` : "";

  return `<!doctype html><meta charset=utf-8><style>
${fontCss}
html,body{margin:0}
.b{position:relative;width:${t.width}px;height:${t.height}px;overflow:hidden;background:#1b1712 url('${artUrl}') ${t.bgPos}/${bgSize} no-repeat}
${scrimCss}
${posCss}
${tagCss}
${frameCss}
</style><div class=b>${frameEl}${contentEl}</div>`;
}

async function main() {
  const args = process.argv.slice(2);
  if (args.includes("--list") || args.includes("-h") || args.includes("--help")) {
    for (const t of TARGETS) {
      console.log(`${t.name.padEnd(22)} ${`${t.width}x${t.height}`.padEnd(10)} ${t.type.padEnd(5)} ${t.out}`);
    }
    return;
  }

  const requested = args.length === 0 ? ["banner"] : args.includes("all") ? TARGETS.map((t) => t.name) : args;
  const byName = new Map(TARGETS.map((t) => [t.name, t]));
  const selected = requested.map((name) => {
    const t = byName.get(name);
    if (!t) {
      console.error(`Unknown target "${name}". Use --list to see valid targets.`);
      process.exit(2);
    }
    return t;
  });

  const needsWide = selected.some((t) => t.master === "wide");
  const needsTall = selected.some((t) => t.master === "tall");
  const needsYoutube = selected.some((t) => t.master === "youtube");
  const wideUrl = needsWide
    ? pathToFileURL(
        resolveMaster(
          "LEGATUM_ART_WIDE",
          join(DATA_ROOT, "art", "marketing-keyart-wide.png"),
          "app/src/assets/art/marketing-keyart-wide.png",
        ),
      ).href
    : "";
  const tallUrl = needsTall
    ? pathToFileURL(
        resolveMaster(
          "LEGATUM_ART_TALL",
          join(DATA_ROOT, "art", "marketing-keyart-tall.png"),
          "app/src/assets/art/marketing-keyart-tall.png",
        ),
      ).href
    : "";
  const youtubeUrl = needsYoutube
    ? pathToFileURL(
        resolveMaster(
          "LEGATUM_ART_YOUTUBE",
          join(DATA_ROOT, "art", "marketing-keyart-youtube.png"),
          "app/src/assets/art/marketing-keyart-youtube.png",
        ),
      ).href
    : "";

  const appRequire = createRequire(process.env.LEGATUM_APP_PKG ?? join(root, "app/package.json"));
  const { chromium } = appRequire("playwright");
  const fontsDir = dirname(appRequire.resolve("@fontsource/cormorant/package.json")) + "/files";
  const rawLogo = readFileSync(join(root, "app/src/assets/icons/logo-legatum.svg"), "utf8");
  const wordmarkSvg = flushWordmarkSvg(rawLogo);
  const markSvg = extractLogoMarkSvg(rawLogo);

  const browser = await launchChromium(chromium);
  const tmpHtml = join(tmpdir(), `legatum-media-${process.pid}.html`);
  try {
    for (const t of selected) {
      const outPath = isAbsolute(t.out) ? t.out : join(root, t.out);
      mkdirSync(dirname(outPath), { recursive: true });
      const html = buildHtml(t, { wordmarkSvg, markSvg, fontsDir, wideUrl, tallUrl, youtubeUrl });
      writeFileSync(tmpHtml, html);
      const page = await browser.newPage({ viewport: { width: t.width, height: t.height }, deviceScaleFactor: 1 });
      await page.goto(pathToFileURL(tmpHtml).href);
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(250);
      const shotOpts = { path: outPath, type: t.type, omitBackground: Boolean(t.omitBackground) };
      if (t.type === "jpeg") shotOpts.quality = t.quality ?? 90;
      await page.screenshot(shotOpts);
      await page.close();
      console.log(`wrote ${t.name.padEnd(22)} ${t.width}x${t.height} -> ${outPath}`);
    }
  } finally {
    rmSync(tmpHtml, { force: true });
    await browser.close();
  }
}

await main();
