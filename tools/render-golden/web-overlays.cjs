// The native overlay painter's golden source (crates/render/tests/overlays.rs): the web map's static layers over the
// land (roads, improvements, natural wonders, built wonders and their construction sites, resource medallions, ruins,
// camps, sea and region names), drawn in headless Chromium by the web's own functions (overlays/main.ts) for the camera of each
// chunk, onto a transparent canvas, then laid over flat grey. No server: Playwright answers from the page's own build
// and app/public.
// usage: (cd app && npx vite build --config ../tools/render-golden/overlays/vite.config.mjs --outDir <page>)
//        node tools/render-golden/web-overlays.cjs <page> <view.json> <outdir> '[[lv,cx,cy],...]' [layers,comma,separated]
// CHROME=<path> picks the browser (e.g. /opt/pw-browsers/chromium-*/chrome-linux64/chrome).
// Then: python3 tools/render-golden/blocks.py --overlays <outdir> <name> OUT.txt turns the dumps into fixture lines.
const repo = require('path').resolve(__dirname, '../..');
const { chromium } = require(repo + '/app/node_modules/playwright');
const fs = require('fs'), path = require('path');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.webp': 'image/webp', '.svg': 'image/svg+xml', '.json': 'application/json', '.woff': 'font/woff', '.woff2': 'font/woff2' };
const ORIGIN = 'http://legatum.invalid';
const ALL = ['wonders', 'improvements', 'roads', 'landmarks', 'sites', 'resources', 'labels', 'ruins', 'camps'];
const PAD = 1;
let b;
(async () => {
  const roots = [fs.realpathSync(process.argv[2]), fs.realpathSync(repo + '/app/public')];
  const serve = (url) => {
    let p;
    try { p = decodeURIComponent(new URL(url).pathname); } catch { return null; }
    if (p.endsWith('/')) p += 'index.html';
    for (const root of roots) {
      let f;
      try { f = fs.realpathSync(path.join(root, p)); } catch { continue; }
      if (f !== root && !f.startsWith(root + path.sep)) continue;
      try { return { body: fs.readFileSync(f), contentType: types[path.extname(f)] || 'application/octet-stream' }; } catch { continue; }
    }
    return null;
  };
  const view = fs.readFileSync(process.argv[3], 'utf8');
  const out = process.argv[4];
  fs.mkdirSync(out, { recursive: true });
  const chunks = JSON.parse(process.argv[5]);
  const layers = process.argv[6] ? process.argv[6].split(',') : ALL;
  b = await chromium.launch({ executablePath: process.env.CHROME || undefined, args: ['--use-gl=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await b.newPage({ viewport: { width: 800, height: 600 }, deviceScaleFactor: 1 });
  await page.route('**/*', (route) => {
    const url = route.request().url();
    if (!url.startsWith(ORIGIN + '/')) return route.abort();
    const file = serve(url);
    return file ? route.fulfill({ status: 200, ...file }) : route.fulfill({ status: 404, body: '' });
  });
  page.on('console', (m) => { if (m.type() === 'error' || m.type() === 'warning') console.error('page:', m.text().slice(0, 200)); });
  page.on('pageerror', (e) => console.error('page error:', e.message));
  await page.goto(`${ORIGIN}/index.html`);
  await page.waitForFunction(() => window.golden, null, { timeout: 60000 });
  await page.evaluate(async (v) => {
    await window.golden.setView(JSON.parse(v));
    for (const f of ['italic 500 20px "Cormorant"', '600 13px "Libre Franklin"']) await document.fonts.load(f);
    await document.fonts.ready;
  }, view);
  const run = (dump) => page.evaluate(({ chunks, layers, pad, dump }) => {
    const b64 = (u8) => { let s = ''; for (let i = 0; i < u8.length; i += 0x8000) s += String.fromCharCode.apply(null, u8.subarray(i, i + 0x8000)); return btoa(s); };
    const res = [];
    for (const [lv, cx, cy] of chunks) {
      const n = 512 * (1 + 2 * pad);
      const c = document.createElement('canvas');
      c.width = c.height = n;
      const g = c.getContext('2d');
      const t0 = performance.now();
      window.golden.paint(g, lv, cx, cy, pad, layers);
      const ms = performance.now() - t0;
      if (dump) res.push({ lv, cx, cy, ms, data: b64(new Uint8Array(g.getImageData(512 * pad, 512 * pad, 512, 512).data.buffer)) });
    }
    return res;
  }, { chunks, layers, pad: PAD, dump });
  // Art loads on first use: paint, wait, paint again.
  await run(false);
  await page.waitForTimeout(4000);
  await run(false);
  await page.waitForTimeout(3000);
  const res = await run(true);
  for (const r of res) {
    fs.writeFileSync(path.join(out, `over_${r.lv}_${r.cx}_${r.cy}.rgba`), Buffer.from(r.data, 'base64'));
    console.log(`chunk ${r.lv}:${r.cx}:${r.cy} ms ${r.ms.toFixed(1)}`);
  }
})()
  .catch((e) => { console.error(e); process.exitCode = 1; })
  .finally(() => b && b.close());
