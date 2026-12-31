// Cuts out and sizes the painted advisers for the app: `node tools/art/advisor_assets.mjs <folder of paintings> [people ...]`.
// Reads <people>-speak-raw-source.png and <people>-point-raw-source.png, painted on flat magenta. Both poses go on one canvas
// where the paintings have them, so he does not jump when he raises his arm.
import { readFileSync, readdirSync, writeFileSync, mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { launchChromium } from './launch-chromium.mjs';

const { chromium } = createRequire(resolve(import.meta.dirname, '../../app/package.json'))('@playwright/test');
const [from, ...only] = process.argv.slice(2);
const to = resolve(import.meta.dirname, '../../app/src/assets/art/advisors');
mkdirSync(to, { recursive: true });
const RAW = '-speak-raw-source.png';
const peoples = only.length ? only : readdirSync(from).filter((f) => f.endsWith(RAW)).map((f) => f.slice(0, -RAW.length));
const url = (name) => `data:image/png;base64,${readFileSync(resolve(from, name)).toString('base64')}`;
const browser = await launchChromium(chromium), page = await browser.newPage();
for (const people of peoples) {
  const files = await page.evaluate(async (urls) => {
    /** Magenta out, with soft edges: a pixel near the field is a mix of it and the nearest solid paint, so its share of paint is its alpha. */
    const cutOut = async (src) => {
      const image = new Image(); image.src = src; await image.decode();
      const { width: w, height: h } = image, canvas = new OffscreenCanvas(w, h), g = canvas.getContext('2d'); g.drawImage(image, 0, 0);
      const data = g.getImageData(0, 0, w, h), p = data.data, count = w * h;
      const field = [0, 1, 2].map((k) => { const v = []; for (let x = 0; x < w; x += 5) v.push(p[4 * (w * 4 + x) + k]); return v.sort((a, b) => a - b)[v.length >> 1]; });
      /** Spreads outward from every pixel `starts` holds: the nearest one, and how many steps away. */
      const spread = (starts) => {
        const nearest = new Int32Array(count).fill(-1), steps = new Uint16Array(count), queue = new Int32Array(count); let end = 0;
        for (let i = 0; i < count; i++) if (starts(i)) { nearest[i] = i; queue[end++] = i; }
        for (let at = 0; at < end; at++) {
          const i = queue[at], x = i % w;
          for (const j of [x ? i - 1 : -1, x < w - 1 ? i + 1 : -1, i - w, i + w]) if (j >= 0 && j < count && nearest[j] < 0) { nearest[j] = nearest[i]; steps[j] = steps[i] + 1; queue[end++] = j; }
        }
        return { nearest, steps };
      };
      const off = (i) => Math.hypot(p[4 * i] - field[0], p[4 * i + 1] - field[1], p[4 * i + 2] - field[2]);
      const { steps: fromField } = spread((i) => off(i) < 110);
      // How magenta a colour is: red has no blue in it, and scores about 0. It mixes in step with the paint's share.
      const magenta = (c) => Math.min(c[0], c[2]) - c[1], tint = (i) => magenta([p[4 * i], p[4 * i + 1], p[4 * i + 2]]);
      // Whether there is purple paint well inside, near each pixel: a robe keeps its tint to the edge, and between strands of hair any tint is the field's.
      const W1 = w + 1, sums = new Uint32Array(W1 * (h + 1)), counts = new Uint32Array(W1 * (h + 1));
      for (let y = 0; y < h; y++) for (let x = 0, row = 0, n = 0; x < w; x++) {
        const i = y * w + x; if (fromField[i] > 14) { row += tint(i) > 5 ? 1 : 0; n++; }
        const at = (y + 1) * W1 + x + 1; sums[at] = sums[at - W1] + row; counts[at] = counts[at - W1] + n;
      }
      const purple = (i) => {
        const x = i % w, y = Math.floor(i / w), x0 = Math.max(0, x - 24), y0 = Math.max(0, y - 24), x1 = Math.min(w, x + 25), y1 = Math.min(h, y + 25);
        const box = (t) => t[y1 * W1 + x1] - t[y0 * W1 + x1] - t[y1 * W1 + x0] + t[y0 * W1 + x0], n = box(counts);
        return n > 0 && box(sums) / n > 0.15;
      };
      // Deep inside, a glimpse of the field through a gap is that magenta: it takes the colour of the paint beside it.
      const solidAt = new Uint8Array(count);
      for (let i = 0; i < count; i++) solidAt[i] = fromField[i] > 40 && (tint(i) < 20 || purple(i)) || (fromField[i] > 9 && tint(i) < (purple(i) ? 45 : -2)) ? 1 : 0;
      const solid = (i) => solidAt[i] === 1;
      const { nearest } = spread(solid), out = new Uint8ClampedArray(p);
      for (let i = 0; i < count; i++) {
        if (solid(i)) continue;
        if (!fromField[i]) { out[4 * i + 3] = 0; continue; }
        const paint = [0, 0, 0], sx = nearest[i] % w, sy = Math.floor(nearest[i] / w); let n = 0;
        for (let y = Math.max(0, sy - 2); y <= Math.min(h - 1, sy + 2); y++) for (let x = Math.max(0, sx - 2); x <= Math.min(w - 1, sx + 2); x++) if (solid(y * w + x)) { n++; for (const k of [0, 1, 2]) paint[k] += p[4 * (y * w + x) + k]; }
        for (const k of [0, 1, 2]) paint[k] /= n;
        if (fromField[i] > 40) { for (const k of [0, 1, 2]) out[4 * i + k] = paint[k]; continue; }
        const alpha = Math.max(0, Math.min(1, (magenta(field) - tint(i)) / (magenta(field) - magenta(paint))));
        const own = [0, 1, 2].map((k) => alpha > 0.05 ? Math.max(0, Math.min(255, (p[4 * i + k] - (1 - alpha) * field[k]) / alpha)) : paint[k]);
        // Its own colour where it is mostly paint; toward the outer edge, its light and shade in the paint's colour.
        const light = (c) => 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2], shade = Math.max(0.6, Math.min(1.6, light(own) / Math.max(1, light(paint))));
        const keep = Math.max(0, 2 * alpha - 1); for (const k of [0, 1, 2]) out[4 * i + k] = keep * own[k] + (1 - keep) * paint[k] * shade;
        out[4 * i + 3] = alpha < 0.06 ? 0 : Math.round(255 * alpha);
      }
      let left = w, right = 0, top = h;
      for (let i = 0; i < count; i++) if (out[4 * i + 3] > 128) { const x = i % w, y = Math.floor(i / w); if (x < left) left = x; if (x > right) right = x; if (y < top) top = y; }
      g.putImageData(new ImageData(out, w, h), 0, 0);
      return { canvas, left, right: right + 1, top, pixels: out, w, h };
    };
    const poses = await Promise.all(urls.map(cutOut));
    const left = Math.min(...poses.map((p) => p.left)) - 2, width = Math.max(...poses.map((p) => p.right)) + 2 - left, top = Math.min(...poses.map((p) => p.top)) - 6;
    const webp = async (canvas) => { const b = new Uint8Array(await (await canvas.convertToBlob({ type: 'image/webp', quality: 0.86 })).arrayBuffer()); let s = ''; for (const x of b) s += String.fromCharCode(x); return btoa(s); };
    const draw = (p, w, h, view) => { const c = new OffscreenCanvas(w, h), g = c.getContext('2d'), k = w / view.w; g.imageSmoothingQuality = 'high'; g.drawImage(p.canvas, -view.x * k, -view.y * k, p.w * k, p.h * k); return c; };
    const out = {};
    for (const [n, name] of ['speak', 'point'].entries()) for (const w of [320, 640]) out[`${name}-${w}`] = await webp(draw(poses[n], w, w * 1.5, { x: left, y: top, w: width }));
    // The face: centred on the top of the figure.
    const [{ pixels, w, h, top: head }] = poses, tall = h - head;
    let sum = 0, count = 0;
    for (let y = head; y < head + tall * 0.2; y++) for (let x = 0; x < w; x++) if (pixels[4 * (y * w + x) + 3] > 128) { sum += x; count++; }
    const side = tall * 0.3;
    out.face = await webp(draw(poses[0], 144, 144, { x: sum / count - side / 2, y: head - side * 0.05, w: side }));
    return { out, note: `left ${left} top ${top} width ${width} foot ${((h - top) / (width * 1.5)).toFixed(3)}` };
  }, ['speak', 'point'].map((p) => url(`${people}-${p}-raw-source.png`)));
  let bytes = 0;
  for (const [name, data] of Object.entries(files.out)) { const b = Buffer.from(data, 'base64'); bytes += b.length; writeFileSync(resolve(to, `${people}-${name}.webp`), b); }
  console.log(people, files.note, `${Math.round(bytes / 1024)} KB`);
}
await browser.close();
