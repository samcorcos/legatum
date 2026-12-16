// Screenshots every frame of the prototype and prints what the page measured.
// Serve the repository root first:  python3 -m http.server 8378 --bind 127.0.0.1
// Then:  node docs/design/desktop-native/prototype/shots.mjs <out-dir> [index.html|variants.html] [1000|1440]
// Fonts come from app/node_modules, so run `npm ci` in app/ first. PW_CHROME may name a Chromium binary.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
const here = path.dirname(fileURLToPath(import.meta.url));
const require = createRequire(path.resolve(here, '../../../../app/package.json'));
const { chromium } = require('@playwright/test');
const [out = 'shots', pageName = 'index.html', size = '1000'] = process.argv.slice(2);
const dir = path.join(out, size); fs.mkdirSync(dir, { recursive: true });
const browser = await chromium.launch({ headless: true, executablePath: process.env.PW_CHROME || undefined });
const page = await browser.newPage({ viewport: { width: size === '1440' ? 1540 : 1100, height: size === '1440' ? 1000 : 700 }, deviceScaleFactor: 1 });
const prototypeUrl = `http://127.0.0.1:8378/docs/design/desktop-native/prototype/${pageName}?size=${size}`;
await page.goto(prototypeUrl, { waitUntil: 'load' }); await page.waitForTimeout(900);
const info = await page.evaluate(() => ({
  frames: [...document.querySelectorAll('.desk')].map((d) => ({ id: d.dataset.id, clear: d.dataset.clear, floor: d.dataset.floor, w: d.offsetWidth, h: d.offsetHeight })),
  broken: [...document.images].filter((i) => !i.naturalWidth).map((i) => i.getAttribute('src')),
  spill: [...document.querySelectorAll('.desk')].flatMap((d) => { const f = d.getBoundingClientRect(); return [...d.querySelectorAll('*')].filter((e) => !e.closest('.ov') && e.getClientRects().length).filter((e) => { const b = e.getBoundingClientRect(); return b.width && (b.right > f.right + 1 || b.bottom > f.bottom + 1 || b.left < f.left - 1 || b.top < f.top - 1); }).slice(0, 1).map((e) => `${d.dataset.id}: ${e.className || e.tagName}`); }),
}));
console.log(size, info.frames.length, 'frames', info.frames[0].w + 'x' + info.frames[0].h);
console.log(size, 'clear map', info.frames.filter((f) => f.floor).map((f) => `${f.id} ${f.clear}% (floor ${f.floor}%)${+f.clear < +f.floor ? ' BELOW' : ''}`).join(', '));
console.log(size, 'broken images', [...new Set(info.broken)].join(' ') || 'none');
console.log(size, 'outside the frame', info.spill.join(' | ') || 'none');
for (const f of info.frames) { const l = page.locator(`.desk[data-id="${f.id}"]`); await l.scrollIntoViewIfNeeded(); await l.screenshot({ path: path.join(dir, `${f.id}.png`) }); }
await browser.close();
