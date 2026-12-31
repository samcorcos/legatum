// Draws the words of the videos as transparent PNGs (Chromium, the app's own fonts): one per caption, and the end card's
// layers (scrim, wordmark, tagline, address), which video.mjs fades in one after another over the painting.
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
const root = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const appRequire = createRequire(process.env.LEGATUM_APP_PKG ?? join(root, "app/package.json"));
const fontDir = (name) => dirname(appRequire.resolve(`@fontsource/${name}/package.json`)) + "/files";
const face = (family, file, weight, style = "normal") => `@font-face{font-family:'${family}';src:url('${pathToFileURL(file)}') format('woff2');font-weight:${weight};font-style:${style}}`;
const escape = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");

// size: { w, h } of the finished video. Returns nothing; writes caption-<i>.png and end-{scrim,logo,tagline,foot}.png to dir.
export async function drawPlates({ captions, end, size, dir }) {
  const tall = size.h > size.w;
  // The page is laid out at 1920x1080 or 1080x1920 and scaled up to the video's own pixels.
  const page = tall ? { width: 1080, height: 1920 } : { width: 1920, height: 1080 };
  const [x, y] = [end.words[0] * page.width, end.words[1] * page.height];
  const css = `${face("Cormorant", `${fontDir("cormorant")}/cormorant-latin-600-normal.woff2`, 600)}${face("Cormorant", `${fontDir("cormorant")}/cormorant-latin-600-italic.woff2`, 600, "italic")}${face("Franklin", `${fontDir("libre-franklin")}/libre-franklin-latin-600-normal.woff2`, 600)}
html,body{margin:0;background:transparent;width:100%;height:100%;overflow:hidden;color:#f6efdf}
.cap{position:absolute;left:0;right:0;bottom:0;height:${tall ? 50 : 48}%;display:flex;justify-content:center;align-items:flex-end;padding-bottom:${tall ? 400 : 92}px;box-sizing:border-box;background:linear-gradient(0deg,rgba(14,11,7,.6),rgba(14,11,7,.38) 38%,rgba(14,11,7,0))}
.cap span{font:600 ${tall ? 132 : 148}px/1 Cormorant;letter-spacing:-.005em;text-align:center;max-width:${tall ? 940 : 1640}px;text-wrap:balance;text-shadow:0 2px 6px rgba(14,11,7,.55),0 6px 44px rgba(14,11,7,.75)}
.scrim{position:absolute;inset:0;background:radial-gradient(ellipse ${tall ? "90% 34%" : "46% 78%"} at ${x}px ${y}px,rgba(18,14,9,.62),rgba(18,14,9,.42) 50%,rgba(18,14,9,0)),linear-gradient(0deg,rgba(18,14,9,.25),rgba(18,14,9,0) 25%)}
.mid{position:absolute;left:${x - 480}px;width:960px;text-align:center}
.logo{top:${y - 225}px}.logo svg{width:${tall ? 820 : 860}px;display:block;margin:0 auto;filter:drop-shadow(0 3px 26px rgba(14,11,7,.7))}
.tag{top:${y + 15}px;font:italic 600 76px/1.16 Cormorant;text-shadow:0 3px 26px rgba(14,11,7,.8)}
.foot{top:${y + 262}px;font:600 34px/1 Franklin;letter-spacing:.2em;text-indent:.2em;color:#efe3c6;text-shadow:0 2px 16px rgba(14,11,7,.8)}`;
  const logo = readFileSync(join(root, "app/src/assets/icons/logo-legatum.svg"), "utf8");
  const plates = [
    ...captions.map((c, i) => [`caption-${i}`, `<div class=cap><span>${escape(c.text)}</span></div>`]),
    ["end-scrim", "<div class=scrim></div>"],
    ["end-logo", `<div class="mid logo">${logo}</div>`],
    ["end-tagline", `<div class="mid tag">${end.tagline.map(escape).join("<br>")}</div>`],
    ["end-foot", `<div class="mid foot">${escape(end.foot)}</div>`],
  ];
  const browser = await appRequire("playwright").chromium.launch();
  try {
    const p = await browser.newPage({ viewport: page, deviceScaleFactor: size.w / page.width });
    // A page on disk, not setContent: a blank page may not load fonts from files.
    await p.goto(pathToFileURL(join(root, "app/package.json")).href);
    for (const [name, body] of plates) {
      await p.setContent(`<!doctype html><meta charset=utf-8><style>${css}</style>${body}`);
      await p.evaluate(() => document.fonts.ready);
      const problem = await p.evaluate(() => {
        for (const f of document.fonts) if (f.status === "error") return `font ${f.family} did not load`;
        for (const el of document.querySelectorAll("span,.mid svg")) { const r = el.getBoundingClientRect(); if (r.left < 40 || r.right > innerWidth - 40 || el.scrollWidth > el.clientWidth + 1 && el.tagName === "SPAN") return "the words do not fit"; }
        return null;
      });
      if (problem) throw new Error(`${name}: ${problem}`);
      await p.screenshot({ path: join(dir, `${name}.png`), omitBackground: true });
    }
  } finally { await browser.close(); }
}
