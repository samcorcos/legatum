#!/usr/bin/env node
// What a frame of the Rust map (?rustmap=1) costs against one of the TypeScript map: the same save, camera and window,
// one after the other in a real browser at its normal frame rate.
// Needs a Mac (--use-angle=metal) or a Linux host with /dev/dri/renderD128 (Vulkan), and app/node_modules with Playwright's Chromium.
//
//   scripts/build-wasm.sh && scripts/build-rustmap.sh && scripts/build-web.sh --skip-wasm
//   node tools/perf/rustmap-frames.cjs [--rounds 3] [--seconds 3]
//
// Each round runs every map at every size, in turn, so a busy machine slows all of them alike; the table gives the
// best round of each figure. While the camera sways over painted land, once a frame:
//   fps      map frames drawn a second
//   late     share of the page's frames that came over 25 ms after the one before
//   script   ms in the map's own draw call (on the page's thread for TypeScript, in a worker for Rust)
//   page     ms of processor time a map frame, in the page's process (its worker included)
//   gpu      the same in the browser's graphics process, which carries out both maps' drawing
// The last two are the browser's own count of processor time, taken alike for both maps. Time on the graphics card
// itself is not in any figure. (Turning the frame-rate limit off does not compare them: it frees the TypeScript
// canvas and leaves the Rust one waiting for the display.)
// Then a jump across the map, at one zoom, to land neither map has painted yet:
//   fill     ms until everything on screen is painted
//   longest  the longest time between two of the page's frames meanwhile
const { chromium } = require(require('path').resolve(__dirname, '../../app/node_modules/playwright'));
const { readFileSync } = require('fs');
const { resolve } = require('path');
const { loadavg } = require('os');

const arg = (name, fallback) => { const i = process.argv.indexOf(`--${name}`); return i < 0 ? fallback : process.argv[i + 1]; };
const repo = resolve(__dirname, '../..');
const save = require('../../app/src/test/currentSave.mjs').currentSave(readFileSync(`${repo}/crates/wasm/tests/fixtures/saves/p892-sea-rect-t141.current.legatum`, 'utf8'));
// Columns and rows of that save, all explored: where the camera sways, and where the jump starts and lands.
const [SWAY, FROM, TO] = [[20, 20], [18, 25], [25, 7]];
const rounds = Number(arg('rounds', 3));
const seconds = Number(arg('seconds', 3));
const MAPS = { typescript: '', webgpu: '&rustmap=1', webgl2: '&rustmap=webgl2' };
const SIZES = [[1000, 600], [1440, 900]];

async function measure(browser, url, map, [width, height]) {
  const rust = map === 'typescript' ? '' : map;
  const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
  let stopped = '';
  page.on('console', (m) => { if (/^The Rust map (stopped|did not load)/.test(m.text())) stopped = m.text(); });
  const cdp = await browser.newBrowserCDPSession();
  // Processor seconds so far, by kind of process (only this page is open, so its renderer is the one that grows).
  const spent = async () => {
    const { processInfo } = await cdp.send('SystemInfo.getProcessInfo');
    const of = (type) => processInfo.filter((p) => p.type === type).reduce((sum, p) => sum + p.cpuTime, 0);
    return { page: of('renderer'), gpu: of('GPU') };
  };
  try {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.addInitScript((game) => {
      localStorage.setItem('legatum.autosave.v1', game);
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    }, save);
    await page.goto(`${url}/?client=wasm${MAPS[map]}`);
    await page.getByRole('button', { name: /^Continue/ }).click();
    await page.waitForFunction((r) => (r && window.legatumRustMap?.stats.settled) || window.legatumMap, rust, { timeout: 180000 });
    await page.waitForTimeout(3000);
    await page.evaluate(({ rust, SWAY, FROM, TO }) => {
      window.legatum.getState().select(null);
      const kept = () => { if (rust && window.legatumMap) throw new Error('the ordinary map took over'); };
      kept();
      const m = rust ? window.legatumRustMap : window.legatumMap;
      if (rust && m.stats.backend !== rust) throw new Error(`asked for ${rust}, got ${m.stats.backend}`);
      const perf = rust ? m.stats : m.perf;
      const painted = () => (rust ? m.stats.settled : m.terrain && !m.terrain.missing && m.terrain.level === m.terrain.wanted);
      const frame = () => { kept(); return new Promise(requestAnimationFrame); };
      const place = ([col, row], zoom, dx = 0) => { Object.assign(m.camera, { x: 36 * Math.sqrt(3) * (col + 0.5 * (row & 1)) + dx, y: 54 * row, zoom }); m.redraw(); };
      /** Until the map has drawn since `from` and stayed painted for ten frames; the time it was first painted. */
      const fill = async (from) => {
        let since = 0;
        for (let calm = 0; calm < 10;) {
          await frame();
          const ok = perf.frames > from && painted();
          if (ok && !calm) since = performance.now();
          calm = ok ? calm + 1 : 0;
        }
        return since;
      };
      window.bench = {
        async warm() { for (const dx of [-120, 120, 0]) { const from = perf.frames; place(SWAY, 1, dx); await fill(from); } },
        async sway(seconds) {
          const [f0, d0, t0] = [perf.frames, perf.drawMs, performance.now()];
          let [last, shown, late] = [t0, 0, 0];
          while (last - t0 < seconds * 1000) {
            place(SWAY, 1, 120 * Math.sin((last - t0) / 400));
            await frame();
            const now = performance.now();
            shown++;
            if (now - last > 25) late++;
            last = now;
          }
          const n = perf.frames - f0;
          return { frames: n, fps: n / ((last - t0) / 1000), late: late / shown, script: (perf.drawMs - d0) / n };
        },
        async jump() {
          const before = perf.frames;
          place(FROM, 1.5);
          await fill(before);
          const [from, start] = [perf.frames, performance.now()];
          let [done, longest, last] = [false, 0, start];
          const watch = (async () => { while (!done) { await frame(); const now = performance.now(); longest = Math.max(longest, now - last); last = now; } })();
          place(TO, 1.5);
          const at = await fill(from);
          done = true;
          await watch;
          return { fill: at - start, longest };
        },
      };
    }, { rust, SWAY, FROM, TO });
    await page.evaluate(() => window.bench.warm());
    const before = await spent();
    const { frames, ...swayed } = await page.evaluate((s) => window.bench.sway(s), seconds);
    const after = await spent();
    const each = (k) => ((after[k] - before[k]) * 1000) / frames;
    return { ...swayed, page: each('page'), gpu: each('gpu'), ...(await page.evaluate(() => window.bench.jump())) };
  } catch (e) {
    throw new Error(stopped || e.message);
  } finally {
    await cdp.detach();
    await page.close();
  }
}

(async () => {
  const { startStaticServer } = await import(`${repo}/app/e2e-hosted/serve.mjs`);
  const server = await startStaticServer(0, `${repo}/app/dist`);
  const gpuArgs = process.env.LEGATUM_SOFTWARE === '1'
    ? []
    : process.platform === 'darwin'
      ? ['--enable-gpu', '--use-angle=metal', '--enable-unsafe-webgpu']
      : ['--use-gl=angle', '--use-angle=vulkan', '--enable-features=Vulkan', '--enable-unsafe-webgpu', '--ignore-gpu-blocklist', '--disable-software-rasterizer'];
  const browser = await chromium.launch({ channel: arg('channel'), ...(gpuArgs.length ? { args: gpuArgs } : {}) });
  const best = {};
  const failed = new Set();
  try {
    for (let round = 1; round <= rounds; round++) {
      for (const size of SIZES) {
        for (const map of Object.keys(MAPS)) {
          if (failed.has(map)) continue;
          let got;
          try {
            got = await measure(browser, server.url, map, size);
          } catch (e) {
            // Leave this map out from here on, and still time the others.
            failed.add(map);
            console.error(`${map} FAILED at ${size.join('x')} in round ${round}: ${e.message}`);
            continue;
          }
          const key = `${size.join('x')} ${map}`;
          console.error(`round ${round} load ${loadavg()[0].toFixed(0)} ${key} ${JSON.stringify(got, (_, v) => (typeof v === 'number' ? Math.round(v * 100) / 100 : v))}`);
          best[key] = Object.fromEntries(Object.entries(got).map(([k, v]) => [k, k === 'fps' ? Math.max(v, best[key]?.[k] ?? 0) : Math.min(v, best[key]?.[k] ?? Infinity)]));
        }
      }
    }
  } finally {
    await browser.close();
    await server.close();
  }
  const columns = { fps: 0, late: 2, script: 2, page: 2, gpu: 2, fill: 0, longest: 0 };
  console.log(`| Size and map | ${Object.keys(columns).join(' | ')} |\n|${' --- |'.repeat(8)}`);
  for (const [key, v] of Object.entries(best)) console.log(`| ${key} | ${Object.entries(columns).map(([k, digits]) => v[k].toFixed(digits)).join(' | ')} |`);
  if (failed.size) {
    console.log(`\nFailed, so its figures are missing or partial: ${[...failed].join(', ')}. The reason is above.`);
    process.exitCode = 1;
  }
})().catch((e) => { console.error(e); process.exit(1); });
