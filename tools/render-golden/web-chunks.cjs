// The native land painter's golden source (crates/render/tests/terrain.rs): runs the web map's own TerrainCache in
// headless Chromium on a save and dumps the view, the coast field, the soft layers and chunk pixels painted by
// paintChunk itself, every layer on. Needs a web build in app/dist (scripts/build-web.sh). Optional 6th argument: a
// view JSON fed to TerrainCache.update (how the rivers-towns fixture was made).
// usage: node tools/render-golden/web-chunks.cjs <save> <outdir> <chunks json: [[lv,cx,cy],...] or "auto"> [reps] [view]
// CHROME=<path> picks the browser when the app's Playwright has none of its own (e.g. /opt/pw-browsers/chromium-*/chrome-linux64/chrome).
// Then: python3 tools/render-golden/blocks.py <fixture> turns the dumps into fixture lines (edit its list).
const repo = require('path').resolve(__dirname, '../..');
const { chromium } = require(repo + '/app/node_modules/playwright');
const fs = require('fs'), path = require('path');
const root = fs.realpathSync(repo + '/app/dist');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.png': 'image/png', '.webp': 'image/webp', '.svg': 'image/svg+xml', '.json': 'application/json' };
// No server: Playwright answers the page's requests from app/dist itself. A path that does not decode, or that
// resolves (symlinks included) outside app/dist, gets a 404.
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
  const save = fs.readFileSync(process.argv[2], 'utf8');
  const out = process.argv[3];
  fs.mkdirSync(out, { recursive: true });
  const spec = process.argv[4] || 'auto';
  const reps = Number(process.argv[5] || 1);
  b = await chromium.launch({ executablePath: process.env.CHROME || undefined, args: ['--use-gl=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await b.newPage({ viewport: { width: 1400, height: 900 }, deviceScaleFactor: 1 });
  await page.route('**/*', (route) => {
    const url = route.request().url();
    if (!url.startsWith(ORIGIN + '/')) return route.abort();
    const file = serve(url);
    return file ? route.fulfill({ status: 200, ...file }) : route.fulfill({ status: 404, body: '' });
  });
  page.on('console', (m) => { if (m.type() === 'error' || m.type() === 'warning') console.error('page:', m.text().slice(0, 200)); });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.addInitScript((s) => { localStorage.setItem('legatum.autosave.v1', s); localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })); }, save);
  await page.goto(`${ORIGIN}/?client=wasm`);
  await page.getByRole('button', { name: /^Continue/ }).click();
  await page.waitForFunction(() => window.legatumMap, null, { timeout: 120000 });
  const mod = fs.readdirSync(path.join(root, 'assets')).find((f) => /^terrain-.*\.js$/.test(f));
  await page.evaluate(async (mod) => {
    const m = await import('/assets/' + mod);
    const C = Object.values(m).find((v) => v && v.prototype && v.prototype.paintChunk);
    const draw = C.prototype.draw;
    C.prototype.draw = function (...a) { window.__tc = this; return draw.apply(this, a); };
    window.legatumMap.redraw();
  }, mod);
  await page.waitForFunction(() => window.__tc, null, { timeout: 60000 });
  await page.evaluate(() => { window.legatumMap.terrain_ = window.__tc; });
  if (process.argv[6]) {
    const vt = fs.readFileSync(process.argv[6], 'utf8');
    await page.evaluate((vt) => { const t = window.__tc; const v = JSON.parse(vt); t.update(v); window.__override = v; t.update = () => {}; }, vt);
  }
  // Relief is built in a worker: wait until every wanted patch is in.
  await page.waitForFunction(() => { const t = window.__tc; return t.soft && [...t.reliefWant].every((s) => t.relief.has(s)); }, null, { timeout: 120000 });
  await page.waitForFunction(() => { const t = window.__tc; return t.soft && [...t.reliefWant].every((s) => t.relief.has(s)); }, null, { timeout: 120000 });
  const info = await page.evaluate(() => {
    const t = window.__tc;
    const st = window.legatum.getState();
    const view = window.__override ?? (st.views ? (st.views[st.me ?? 0] ?? st.views[0]) : st.view);
    return { organic: t.organic, regions: !!t.regions, variant: t.variant, dpr: t.dpr, w: t.w, h: t.h, me: view.me, bounds: t.bounds, relief: t.relief.size, rivers: t.rivers ? t.rivers.curves.length : 0, forest: t.forest ? t.forest.trees.length : 0,
      view: JSON.stringify(view), fw: t.fw, fh: t.fh };
  });
  fs.writeFileSync(path.join(out, 'view.json'), info.view);
  delete info.view;
  console.log(JSON.stringify(info));
  // Field and soft layers.
  const soft = await page.evaluate(() => {
    const t = window.__tc;
    const b64 = (u8) => { let s = ''; for (let i = 0; i < u8.length; i += 0x8000) s += String.fromCharCode.apply(null, u8.subarray(i, i + 0x8000)); return btoa(s); };
    const can = (c) => { const g = c.getContext('2d'); return { w: c.width, h: c.height, data: b64(new Uint8Array(g.getImageData(0, 0, c.width, c.height).data.buffer)) }; };
    const o = { field: b64(new Uint8Array(t.field.buffer)) };
    for (const k of ['color', 'relief', 'shallow', 'shallowMask', 'under', 'groundExtent']) if (t.soft[k]) o[k] = can(t.soft[k].canvas);
    for (const [k, v] of t.soft.ground) o['ground_' + k] = can(v.canvas);
    return o;
  });
  fs.writeFileSync(path.join(out, 'field.f32'), Buffer.from(soft.field, 'base64'));
  for (const [k, v] of Object.entries(soft)) if (k !== 'field') fs.writeFileSync(path.join(out, `soft_${k}_${v.w}x${v.h}.rgba`), Buffer.from(v.data, 'base64'));
  let chunks;
  if (spec === 'auto') {
    chunks = await page.evaluate(() => {
      const st = window.legatum.getState();
      const view = window.__override ?? (st.views ? (st.views[st.me ?? 0] ?? st.views[0]) : st.view);
      const L = [0.3, 0.42, 0.6, 0.85, 1.2, 1.7, 2.4, 3.4, 4.8];
      const W = view.width;
      const at = (i) => { const c = i % W, r = Math.floor(i / W); return [36 * Math.sqrt(3) * (c + 0.5 * (r & 1)), 54 * r]; };
      const chunk = (lv, [x, y]) => { const cw = 512 / (lv === 9 ? 0.3 : L[lv]); return [lv, Math.floor(x / cw), Math.floor(y / cw)]; };
      const city = view.cities.find((c) => c.owner === view.me) ?? view.cities[0];
      const out = [];
      if (city) { const q = city.pos.q, r = city.pos.r; const c = q + (r - (r & 1)) / 2; const i = r * W + c; for (const lv of [0, 3, 5, 7, 9]) out.push(chunk(lv, at(i))); }
      const find = (f) => view.tiles.findIndex(f);
      const mtn = find((t) => t.explored && t.terrain === 'Mountains');
      if (mtn >= 0) for (const lv of [2, 6, 8]) out.push(chunk(lv, at(mtn)));
      const farm = find((t) => t.explored && t.improvement && (t.improvement.kind === 'Farm' || t.improvement.kind === 'Pasture'));
      if (farm >= 0) for (const lv of [4, 6]) out.push(chunk(lv, at(farm)));
      const tun = find((t) => t.explored && t.terrain === 'Tundra');
      if (tun >= 0) out.push(chunk(5, at(tun)));
      const keys = new Set();
      return out.filter((c) => { const k = c.join(':'); if (keys.has(k)) return false; keys.add(k); return true; });
    });
  } else chunks = JSON.parse(spec);
  // Lazy water/tundra textures: paint once to request them, then wait.
  await page.evaluate((chunks) => {
    const t = window.__tc;
    for (const [lv, cx, cy] of chunks) { const c = new OffscreenCanvas(512, 512); const g = t.paintChunk(c, lv, cx, cy, { awaits: null }); while (!g.next().done); }
  }, chunks);
  await page.waitForTimeout(4000);
  await page.evaluate((chunks) => {
    const t = window.__tc;
    for (const [lv, cx, cy] of chunks) { const c = new OffscreenCanvas(512, 512); const g = t.paintChunk(c, lv, cx, cy, { awaits: null }); while (!g.next().done); }
  }, chunks);
  await page.waitForTimeout(4000);
  const res = await page.evaluate(({ chunks, reps, stub }) => {
    const t = window.__tc;
    if (stub) { t.drawGlyphs = (g) => { g.lineCap = 'round'; g.lineJoin = 'round'; }; t.drawOrganic = () => {}; t.drawTowns = () => {}; t.drawLoosePieces = () => {}; t.rivers = null; }
    const b64 = (u8) => { let s = ''; for (let i = 0; i < u8.length; i += 0x8000) s += String.fromCharCode.apply(null, u8.subarray(i, i + 0x8000)); return btoa(s); };
    const out = [];
    for (const [lv, cx, cy] of chunks) {
      const c = new OffscreenCanvas(512, 512);
      const times = [];
      for (let k = 0; k < reps; k++) {
        const t0 = performance.now();
        const g = t.paintChunk(c, lv, cx, cy, { awaits: null }); while (!g.next().done);
        c.getContext('2d').getImageData(0, 0, 1, 1);
        times.push(performance.now() - t0);
      }
      const px = c.getContext('2d').getImageData(0, 0, 512, 512).data;
      out.push({ lv, cx, cy, times, data: b64(new Uint8Array(px.buffer)) });
    }
    return out;
  }, { chunks, reps, stub: !!process.env.STUB });
  for (const r of res) {
    fs.writeFileSync(path.join(out, `web_${r.lv}_${r.cx}_${r.cy}.rgba`), Buffer.from(r.data, 'base64'));
    console.log(`chunk ${r.lv}:${r.cx}:${r.cy} ms ${r.times.map((x) => x.toFixed(1)).join(' ')}`);
  }
})()
  .catch((e) => { console.error(e); process.exitCode = 1; })
  .finally(() => b && b.close());
