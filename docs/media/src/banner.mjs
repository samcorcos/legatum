// Makes the README banner, the link card and the store and social images: the title painting, the real wordmark
// (app/src/assets/icons/logo-legatum.svg) and the tagline. The rules are in docs/design/brand-guide.md.
//
//   node docs/media/src/banner.mjs [name ...]   the named images (default: banner), or `all`
//   node docs/media/src/banner.mjs --list       names, sizes and where each one goes
//
//   LEGATUM_STORE_DIR   folder for store and social images (default: ~/LegatumData/media-masters/store)
//   LEGATUM_APP_PKG     an app/package.json whose node_modules has playwright and @fontsource/cormorant
import { createRequire } from "node:module";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { launchChromium } from "../../../tools/art/launch-chromium.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const STORE = process.env.LEGATUM_STORE_DIR ?? join(homedir(), "LegatumData/media-masters/store");
const PAINTING = pathToFileURL(join(root, "app/src/assets/art/title-keyart-c-road-at-dawn-1600.jpg")).href;
const INK = "#2b2419"; // --ink in app/src/brand/tokens.css

// Tighten only the outer viewBox of logo-legatum.svg (leaving every path and stroke untouched) so the L's
// ink fills the box and the wordmark centres exactly.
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
    `<path fill="#f2ead8" d="${innerStar}"/>` +
    `</svg>`
  );
}

// bg: the crop of the painting (CSS position / size). The wordmark sits centred in its pale sky, `top` px down and `logo` px
// wide; `tagline` is its type size, on one line.
export const TARGETS = [
  { name: "banner", out: join(root, "docs/media/banner.jpg"), width: 1760, height: 616, bg: "50% 12%", logo: 490, top: 50, tagline: 40 },
  { name: "og", out: join(root, "app/public/og.jpg"), width: 1200, height: 630, bg: "50% 0%", logo: 430, top: 58, tagline: 34 },
  // GitHub's limit for this one is 1 MB.
  { name: "github-social", out: join(STORE, "github-social.jpg"), width: 1280, height: 640, bg: "50% 0%", logo: 450, top: 58, tagline: 36 },
  // Steam: sizes from the Steamworks store and library asset pages. Capsules carry the name and nothing else.
  { name: "steam-header", out: join(STORE, "steam-header-capsule.png"), width: 920, height: 430, bg: "50% 0%", logo: 470, top: 50 },
  { name: "steam-small", out: join(STORE, "steam-small-capsule.png"), width: 462, height: 174, bg: "50% 0% / 150%", logo: 330, top: 38 },
  { name: "steam-main", out: join(STORE, "steam-main-capsule.png"), width: 1232, height: 706, bg: "50% 0%", logo: 600, top: 86 },
  { name: "steam-vertical", out: join(STORE, "steam-vertical-capsule.png"), width: 748, height: 896, bg: "0% 0%", logo: 540, top: 52 },
  { name: "steam-library-capsule", out: join(STORE, "steam-library-capsule.png"), width: 600, height: 900, bg: "4% 0%", logo: 440, top: 64 },
  { name: "steam-library-header", out: join(STORE, "steam-library-header.png"), width: 920, height: 430, bg: "50% 0%", logo: 470, top: 50 },
  // No words on the hero: Steam lays the logo below over it. In Steamworks, pin the logo to the top centre: its dark ink needs the sky.
  { name: "steam-library-hero", out: join(STORE, "steam-library-hero.png"), width: 3840, height: 1240, bg: "50% 12%" },
  { name: "steam-library-logo", out: join(STORE, "steam-library-logo.png"), width: 1280, height: 720, logo: 1100, top: 260 },
  { name: "x-header", out: join(STORE, "x-header.jpg"), width: 1500, height: 500, bg: "50% 8%", logo: 440, top: 40, tagline: 34 },
  // YouTube shows phones only the middle 1546x423 (y 508 to 931), so the painting is enlarged until its sky reaches there.
  { name: "youtube-banner", out: join(STORE, "youtube-banner.jpg"), width: 2560, height: 1440, bg: "50% 0% / 165%", logo: 800, top: 540, tagline: 60 },
  // Discord asks for no words on a server banner.
  { name: "discord", out: join(STORE, "discord-banner.jpg"), width: 1920, height: 1080, bg: "50% 50%" },
  { name: "avatar", out: join(STORE, "avatar.png"), width: 1024, height: 1024, mark: true },
];

function html(t, { wordmark, mark, font }) {
  if (t.mark) return `<!doctype html><style>body{margin:0;background:#1d160d;display:grid;place-items:center;height:100vh}svg{width:840px}</style>${mark}`;
  const bg = t.bg ? `url('${PAINTING}') ${t.bg.includes("/") ? t.bg : `${t.bg} / cover`} no-repeat` : "transparent";
  const words = t.logo ? `<div>${wordmark}${t.tagline ? "<p>Empires rise and fall. Some are remembered.</p>" : ""}</div>` : "";
  return `<!doctype html><meta charset=utf-8><style>
@font-face{font-family:Cormorant;src:url('${font}') format('woff2');font-weight:600;font-style:italic}
body{margin:0;height:100vh;background:${bg};color:${INK}}
div{position:absolute;left:0;right:0;top:${t.top}px;text-align:center}
svg{width:${t.logo}px;display:block;margin:0 auto}
p{font:italic 600 ${t.tagline}px/1 Cormorant;margin:${Math.round((t.tagline ?? 0) * 0.62)}px 0 0}
</style>${words}`;
}

async function main() {
  const args = process.argv.slice(2);
  if (args.includes("--list")) {
    for (const t of TARGETS) console.log(`${t.name.padEnd(22)} ${`${t.width}x${t.height}`.padEnd(10)} ${t.out}`);
    return;
  }
  const names = args.length === 0 ? ["banner"] : args.includes("all") ? TARGETS.map((t) => t.name) : args;
  const selected = names.map((name) => {
    const t = TARGETS.find((x) => x.name === name);
    if (!t) throw new Error(`Unknown image "${name}". --list shows the names.`);
    return t;
  });

  const appRequire = createRequire(process.env.LEGATUM_APP_PKG ?? join(root, "app/package.json"));
  const { chromium } = appRequire("playwright");
  const rawLogo = readFileSync(join(root, "app/src/assets/icons/logo-legatum.svg"), "utf8");
  const parts = {
    wordmark: flushWordmarkSvg(rawLogo),
    mark: extractLogoMarkSvg(rawLogo),
    font: pathToFileURL(join(dirname(appRequire.resolve("@fontsource/cormorant/package.json")), "files/cormorant-latin-600-italic.woff2")).href,
  };
  const browser = await launchChromium(chromium);
  const pageFile = join(tmpdir(), `legatum-media-${process.pid}.html`);
  try {
    for (const t of selected) {
      mkdirSync(dirname(t.out), { recursive: true });
      writeFileSync(pageFile, html(t, parts));
      const page = await browser.newPage({ viewport: { width: t.width, height: t.height } });
      await page.goto(pathToFileURL(pageFile).href, { waitUntil: "load" });
      await page.evaluate(async ({ painting, font }) => {
        await document.fonts.ready;
        if ([...document.fonts].some((f) => f.status === "error")) throw new Error(`could not load ${font}`);
        const img = new Image();
        img.src = painting;
        await img.decode();
      }, { painting: PAINTING, font: parts.font });
      const jpeg = t.out.endsWith(".jpg");
      await page.screenshot({ path: t.out, type: jpeg ? "jpeg" : "png", ...(jpeg ? { quality: 90 } : { omitBackground: true }) });
      await page.close();
      console.log(`wrote ${t.name}: ${t.out}`);
    }
  } finally {
    rmSync(pageFile, { force: true });
    await browser.close();
  }
}

await main();
