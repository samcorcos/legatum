// The web map as the player sees it, for side-by-side checks of the native renderer (units, city banners, land):
// loads a save in the real web build in headless Chromium, puts the camera on a tile and dumps the map canvas
// (no DOM panels) as a PNG plus the camera it used. Needs a web build in app/dist (scripts/build-web.sh), or
// LEGATUM_DIST=<dir> pointing at one.
// usage: node tools/render-golden/web-map.cjs <save> <out.png> <col> <row> <zoom> [width height dpr]
// Writes <out.png> and <out>.rgba (raw canvas pixels).
// The native counterpart: cargo run -p legatum-render --release --example render_save -- <save> <png>
//   --art app/public/terrain --zoom <zoom*dpr> --dpr <dpr> --size <w*dpr>x<h*dpr> (it centres on the viewer's
//   first city; pass that city's col/row here).
// CHROME=<path> picks the browser when the app's Playwright has none of its own.
const repo = require('path').resolve(__dirname, '../..');
const { chromium } = require(repo + '/app/node_modules/playwright');
const fs = require('fs'), path = require('path');
const root = fs.realpathSync(process.env.LEGATUM_DIST || repo + '/app/dist');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.png': 'image/png', '.webp': 'image/webp', '.svg': 'image/svg+xml', '.json': 'application/json', '.woff2': 'font/woff2', '.woff': 'font/woff' };
const ORIGIN = 'http://legatum.invalid';
function serve(url) {
  let p;
  try { p = decodeURIComponent(new URL(url).pathname); } catch { return null; }
  if (p.endsWith('/')) p += 'index.html';
  let f;
  try { f = fs.realpathSync(path.join(root, p)); } catch { return null; }
  if (f !== root && !f.startsWith(root + path.sep)) return null;
  try { return { body: fs.readFileSync(f), contentType: types[path.extname(f)] || 'application/octet-stream' }; } catch { return null; }
}
let b;
(async () => {
  const [save, out, col, row, zoom] = [fs.readFileSync(process.argv[2], 'utf8'), process.argv[3], Number(process.argv[4]), Number(process.argv[5]), Number(process.argv[6])];
  const [w, h, dpr] = [Number(process.argv[7] || 1200), Number(process.argv[8] || 800), Number(process.argv[9] || 1)];
  b = await chromium.launch({ executablePath: process.env.CHROME || undefined, args: ['--use-gl=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: dpr });
  await page.route('**/*', (route) => {
    const url = route.request().url();
    if (!url.startsWith(ORIGIN + '/')) return route.abort();
    const file = serve(url);
    return file ? route.fulfill({ status: 200, ...file }) : route.fulfill({ status: 404, body: '' });
  });
  page.on('console', (m) => { if (m.type() === 'error') console.error('page:', m.text().slice(0, 200)); });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.addInitScript((s) => { localStorage.setItem('legatum.autosave.v1', s); localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })); }, save);
  await page.goto(`${ORIGIN}/?client=wasm`);
  await page.getByRole('button', { name: /^Continue/ }).click();
  await page.waitForFunction(() => window.legatumMap, null, { timeout: 120000 });
  // The canvas fills the map area, not the window: centre the camera on the tile in that area.
  const info = await page.evaluate(([col, row, zoom]) => {
    const m = window.legatumMap;
    const q = col - (row - (row & 1)) / 2;
    const p0 = m.toScreen({ q: 0, r: 0 }), c = m.camera;
    // World px of hex (q, r): pointy-top, size 36.
    const x = 36 * Math.sqrt(3) * (q + row / 2), y = 36 * 1.5 * row;
    c.x = x; c.y = y; c.zoom = zoom;
    m.redraw();
    const cv = [...document.querySelectorAll('canvas')].sort((a, b) => b.width * b.height - a.width * a.height)[0];
    return { cam: { x, y, zoom }, canvas: [cv.width, cv.height], p0 };
  }, [col, row, zoom]);
  // The game may pan to a unit on load: set the camera again once it has settled.
  await page.waitForTimeout(3000);
  info.after = await page.evaluate((cam) => { const m = window.legatumMap; Object.assign(m.camera, cam); m.redraw(); return { ...m.camera }; }, info.cam);
  await page.waitForTimeout(1500);
  info.settled = await page.evaluate(() => ({ ...window.legatumMap.camera }));
  info.banners = await page.evaluate(() => window.legatumMap.banners.map((b) => ({ city: b.city, rect: b.rect })));
  const data = await page.evaluate(() => {
    const cv = [...document.querySelectorAll('canvas')].sort((a, b) => b.width * b.height - a.width * a.height)[0];
    return cv.toDataURL('image/png');
  });
  fs.writeFileSync(out, Buffer.from(data.split(',')[1], 'base64'));
  // The raw pixels too (RGBA, canvas width x height), for tools/render-golden/blocks.py --crops.
  const raw = await page.evaluate(() => {
    const cv = [...document.querySelectorAll('canvas')].sort((a, b) => b.width * b.height - a.width * a.height)[0];
    const c = document.createElement('canvas'); c.width = cv.width; c.height = cv.height;
    const g = c.getContext('2d'); g.drawImage(cv, 0, 0);
    const u8 = new Uint8Array(g.getImageData(0, 0, c.width, c.height).data.buffer);
    let s = ''; for (let i = 0; i < u8.length; i += 0x8000) s += String.fromCharCode.apply(null, u8.subarray(i, i + 0x8000));
    return btoa(s);
  });
  fs.writeFileSync(out.replace(/\.png$/, '') + '.rgba', Buffer.from(raw, 'base64'));
  console.log(JSON.stringify(info));
  await b.close();
})().catch(async (e) => { console.error(e); if (b) await b.close(); process.exit(1); });
