// The native minimap's golden source (crates/render/tests/minimap.rs): the world map drawn in headless Chromium by the
// web's own functions (minimap/main.ts) for each case of the fixture, from the view the test writes.
// usage: (cd app && npx vite build --config ../tools/render-golden/minimap/vite.config.mjs --outDir <page>)
//        MINIMAP_VIEW=<dir> cargo test -p legatum-render --test minimap -- --ignored write_view   (writes <dir>/view.json)
//        node tools/render-golden/web-minimap.cjs <page> <dir>/view.json crates/render/tests/fixtures/minimap-web.txt
// CHROME=<path> picks the browser. Rewrites each case's `blocks` line: the mean colour of every 8x8 device-px block.
const repo = require('path').resolve(__dirname, '../..');
const { chromium } = require(repo + '/app/node_modules/playwright');
const fs = require('fs'), path = require('path');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.webp': 'image/webp', '.svg': 'image/svg+xml', '.json': 'application/json', '.woff': 'font/woff', '.woff2': 'font/woff2' };
const ORIGIN = 'http://legatum.invalid';
let b;
(async () => {
  const root = fs.realpathSync(process.argv[2]);
  const serve = (url) => {
    let p;
    try { p = decodeURIComponent(new URL(url).pathname); } catch { return null; }
    if (p.endsWith('/')) p += 'index.html';
    let f;
    try { f = fs.realpathSync(path.join(root, p)); } catch { return null; }
    if (f !== root && !f.startsWith(root + path.sep)) return null;
    try { return { body: fs.readFileSync(f), contentType: types[path.extname(f)] || 'application/octet-stream' }; } catch { return null; }
  };
  const view = JSON.parse(fs.readFileSync(process.argv[3], 'utf8'));
  const fixture = process.argv[4];
  const lines = fs.readFileSync(fixture, 'utf8').split('\n');
  b = await chromium.launch({ executablePath: process.env.CHROME || undefined });
  const page = await b.newPage({ viewport: { width: 800, height: 600 }, deviceScaleFactor: 1 });
  await page.route('**/*', (route) => {
    const url = route.request().url();
    if (!url.startsWith(ORIGIN + '/')) return route.abort();
    const file = serve(url);
    return file ? route.fulfill({ status: 200, ...file }) : route.fulfill({ status: 404, body: '' });
  });
  page.on('pageerror', (e) => console.error('page error:', e.message));
  await page.goto(`${ORIGIN}/index.html`);
  await page.waitForFunction(() => window.golden, null, { timeout: 60000 });
  const out = [];
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (line.startsWith('blocks ')) continue;
    out.push(line);
    if (!line.startsWith('{')) continue;
    const c = JSON.parse(line);
    const { w, h, data } = await page.evaluate(([v, c]) => {
      const r = window.golden.paint(v, c);
      return { w: r.w, h: r.h, data: Array.from(r.data) };
    }, [view, c]);
    const hex = [];
    for (let by = 0; by + 8 <= h; by += 8) {
      for (let bx = 0; bx + 8 <= w; bx += 8) {
        for (let k = 0; k < 3; k++) {
          let s = 0;
          for (let y = by; y < by + 8; y++) for (let x = bx; x < bx + 8; x++) s += data[4 * (y * w + x) + k];
          hex.push(Math.round(s / 64).toString(16).padStart(2, '0'));
        }
      }
    }
    out.push(`blocks ${w} ${h} ${hex.join('')}`);
    console.log(`case ${c.name}: ${w}x${h}`);
  }
  fs.writeFileSync(fixture, out.join('\n'));
  await b.close();
})().catch(async (e) => { console.error(e); if (b) await b.close(); process.exit(1); });
