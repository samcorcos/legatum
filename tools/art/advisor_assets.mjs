// Sizes the painted advisors for the app: `node tools/art/advisor_assets.mjs <folder of paintings> [people ...]`.
// Reads <people>-speak-source.png and <people>-point-source.png (cut out, cropped) with the -raw-source.png each came from. Both poses go on one
// canvas where the raw paintings had them, so he does not jump when he raises his arm.
import { readFileSync, readdirSync, writeFileSync, mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { launchChromium } from './launch-chromium.mjs';

const { chromium } = createRequire(resolve(import.meta.dirname, '../../app/package.json'))('@playwright/test');
const [from, ...only] = process.argv.slice(2);
const to = resolve(import.meta.dirname, '../../app/src/assets/art/advisors');
mkdirSync(to, { recursive: true });
const peoples = only.length ? only : readdirSync(from).filter((f) => f.endsWith('-speak-source.png')).map((f) => f.slice(0, -17));
const url = (name) => `data:image/png;base64,${readFileSync(resolve(from, name)).toString('base64')}`;
const browser = await launchChromium(chromium), page = await browser.newPage();
for (const people of peoples) {
  const files = await page.evaluate(async (urls) => {
    const load = async (src) => { const i = new Image(); i.src = src; await i.decode(); return i; };
    const pixels = (i) => { const c = new OffscreenCanvas(i.width, i.height).getContext('2d'); c.drawImage(i, 0, 0); return c.getImageData(0, 0, i.width, i.height).data; };
    // Where the cut-out sits in its raw painting: the best match of a scatter of solid pixels.
    const offset = (cut, raw) => {
      const a = pixels(cut), b = pixels(raw), points = [];
      for (let y = 20; y < cut.height; y += 23) for (let x = 9; x < cut.width; x += 19) { const i = 4 * (y * cut.width + x); if (a[i + 3] === 255) points.push([x, y, i]); }
      let best = { sum: Infinity };
      for (let dy = 0; dy <= raw.height - cut.height; dy++) for (let dx = 0; dx <= raw.width - cut.width; dx++) {
        let sum = 0;
        for (const [x, y, i] of points) { const j = 4 * ((y + dy) * raw.width + x + dx); sum += Math.abs(a[i] - b[j]) + Math.abs(a[i + 1] - b[j + 1]); if (sum > best.sum) break; }
        if (sum < best.sum) best = { sum, dx, dy, off: sum / points.length };
      }
      return best;
    };
    const poses = [];
    for (const { cut, raw } of urls) { const c = await load(cut); poses.push({ cut: c, at: offset(c, await load(raw)) }); }
    const left = Math.min(...poses.map((p) => p.at.dx)), right = Math.max(...poses.map((p) => p.at.dx + p.cut.width)), top = Math.min(...poses.map((p) => p.at.dy)) - 6;
    const width = right - left, height = Math.round(width * 1.5);
    const webp = async (canvas) => { const b = new Uint8Array(await (await canvas.convertToBlob({ type: 'image/webp', quality: 0.86 })).arrayBuffer()); let s = ''; for (const x of b) s += String.fromCharCode(x); return btoa(s); };
    const draw = (p, w, h, view) => { const c = new OffscreenCanvas(w, h), g = c.getContext('2d'), k = w / view.w; g.imageSmoothingQuality = 'high'; g.drawImage(p.cut, (p.at.dx - view.x) * k, (p.at.dy - view.y) * k, p.cut.width * k, p.cut.height * k); return c; };
    const out = {};
    for (const [n, name] of ['speak', 'point'].entries()) for (const w of [320, 640]) out[`${name}-${w}`] = await webp(draw(poses[n], w, w * 1.5, { x: left, y: top, w: width }));
    // The face: centred on the top of the figure.
    const { cut, at } = poses[0], a = pixels(cut), rows = Math.round(cut.height * 0.2);
    let sum = 0, count = 0;
    for (let y = 0; y < rows; y++) for (let x = 0; x < cut.width; x++) if (a[4 * (y * cut.width + x) + 3] > 128) { sum += x; count++; }
    const side = cut.height * 0.3;
    out.face = await webp(draw(poses[0], 144, 144, { x: at.dx + sum / count - side / 2, y: at.dy - side * 0.05, w: side }));
    return { out, note: poses.map((p) => `${p.at.dx},${p.at.dy} off ${p.at.off.toFixed(1)}`).join(' | ') + ` foot ${(Math.min(...poses.map((p) => p.at.dy + p.cut.height)) - top) / height}` };
  }, ['speak', 'point'].map((p) => ({ cut: url(`${people}-${p}-source.png`), raw: url(`${people}-${p}-raw-source.png`) })));
  let bytes = 0;
  for (const [name, data] of Object.entries(files.out)) { const b = Buffer.from(data, 'base64'); bytes += b.length; writeFileSync(resolve(to, `${people}-${name}.webp`), b); }
  console.log(people, files.note, `${Math.round(bytes / 1024)} KB`);
}
await browser.close();
