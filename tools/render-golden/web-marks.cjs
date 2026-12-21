// The native overlay's golden source (crates/render/tests/marks.rs): the turn's marks (selection, reach, route with
// turn roundels, pending lines) drawn in headless Chromium by the web map's own functions (marks/main.ts) onto a
// transparent canvas, for each case in the fixture's JSON lines. No server: Playwright answers from the page's build.
// usage: (cd app && npx vite build --config ../tools/render-golden/marks/vite.config.mjs --outDir <page>)
//        node tools/render-golden/web-marks.cjs <page> crates/render/tests/fixtures/marks-web.txt <outdir>
// With --effects before <page>, the same for a turn's fights (crates/render/tests/effects.rs, effects/main.ts,
// fixtures/effects-web.txt).
// CHROME=<path> picks the browser (e.g. /opt/pw-browsers/chromium-*/chrome-linux64/chrome).
// Writes <outdir>/marks_<n>.rgba (device px, straight alpha); then
// python3 tools/render-golden/blocks.py --marks <outdir> crates/render/tests/fixtures/marks-web.txt rewrites the
// fixture's block lines.
const repo = require('path').resolve(__dirname, '../..');
const { chromium } = require(repo + '/app/node_modules/playwright');
const fs = require('fs'), path = require('path');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.webp': 'image/webp', '.svg': 'image/svg+xml', '.json': 'application/json', '.woff': 'font/woff', '.woff2': 'font/woff2' };
const effects = process.argv[2] === '--effects';
if (effects) process.argv.splice(2, 1);
const ORIGIN = 'http://legatum.invalid';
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
  const cases = fs.readFileSync(process.argv[3], 'utf8').split('\n').filter((l) => l.startsWith('{')).map((l) => JSON.parse(l));
  const out = process.argv[4];
  fs.mkdirSync(out, { recursive: true });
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
  await page.evaluate((cases) => window.golden.ready(cases), effects ? cases : null);
  for (const [n, c] of cases.entries()) {
    const data = await page.evaluate(([c, effects]) => {
      const cv = document.createElement('canvas');
      cv.width = Math.round(c.w * c.dpr); cv.height = Math.round(c.h * c.dpr);
      const g = cv.getContext('2d');
      if (effects) window.golden.paint(g, c);
      else window.golden.paint(g, c.marks, c.cam, c.w, c.h, c.dpr);
      const u8 = new Uint8Array(g.getImageData(0, 0, cv.width, cv.height).data.buffer);
      let s = ''; for (let i = 0; i < u8.length; i += 0x8000) s += String.fromCharCode.apply(null, u8.subarray(i, i + 0x8000));
      return btoa(s);
    }, [c, effects]);
    fs.writeFileSync(path.join(out, `marks_${n}.rgba`), Buffer.from(data, 'base64'));
    console.log(`case ${n}: ${c.name}`);
  }
  await b.close();
})().catch(async (e) => { console.error(e); if (b) await b.close(); process.exit(1); });
