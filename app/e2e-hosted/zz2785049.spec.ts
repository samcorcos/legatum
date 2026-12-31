import { test as base, chromium } from '@playwright/test';
import { fileURLToPath } from 'node:url';
import { openSaveFile } from '../e2e/autosave';
import { clearOverlays } from './clearOverlays';
// @ts-expect-error plain
import { startStaticServer } from './serve.mjs';
const out = process.env.SHOTS!;
const save = process.env.SAVE!, turn = Number(process.env.TURN), [W, H] = (process.env.SIZE ?? '1440x900').split('x').map(Number);
// One view a line: name, city name or "col,row", zoom (device-independent, 1.25 normal), lean (drag pixels), turn (degrees); "-" keeps the default.
const views = process.env.VIEWS!.split(';').map((v) => v.trim().split(/\s+/)).filter((v) => v.length > 1);
const mode = process.env.MODE ?? '3d';
base('shots', async () => {
  base.setTimeout(1_700_000);
  const server = await startStaticServer(0, fileURLToPath(new URL('../dist', import.meta.url)));
  const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=vulkan', '--enable-features=Vulkan', '--enable-unsafe-webgpu', '--ignore-gpu-blocklist', '--disable-software-rasterizer'] });
  const page = await browser.newPage({ viewport: { width: W, height: H }, reducedMotion: 'reduce', baseURL: server.url });
  page.on('console', m => { if (/3D|gpu|lost/i.test(m.text())) console.log(m.text().slice(0, 300)); });
  await page.addInitScript(() => {
    const w = window as any; if (!w.GPUCanvasContext) return;
    const P = w.GPUCanvasContext.prototype;
    P.configure = function (c: any) { w.shot = { c, ctx: this, tex: null }; };
    P.unconfigure = function () {};
    P.getCurrentTexture = function () {
      const { c } = w.shot, { width, height } = this.canvas;
      if (!w.shot.tex || w.shot.tex.width !== width || w.shot.tex.height !== height)
        w.shot.tex = c.device.createTexture({ size: [width, height], format: c.format, usage: 0x10 | 0x1 | 0x4, viewFormats: c.viewFormats ?? [] });
      return w.shot.tex;
    };
    w.reveal = async () => {
      const { tex, c, ctx } = w.shot, bpr = Math.ceil(tex.width * 4 / 256) * 256;
      const buf = c.device.createBuffer({ size: bpr * tex.height, usage: 0x1 | 0x8 });
      const e = c.device.createCommandEncoder();
      e.copyTextureToBuffer({ texture: tex }, { buffer: buf, bytesPerRow: bpr }, [tex.width, tex.height]);
      c.device.queue.submit([e.finish()]); await buf.mapAsync(1);
      const src = new Uint8Array(buf.getMappedRange()), im = new ImageData(tex.width, tex.height), bgra = c.format.startsWith('bgra');
      for (let y = 0; y < tex.height; y++) for (let x = 0; x < tex.width; x++) {
        const a = y * bpr + x * 4, b = (y * tex.width + x) * 4;
        im.data[b] = src[a + (bgra ? 2 : 0)]; im.data[b + 1] = src[a + 1]; im.data[b + 2] = src[a + (bgra ? 0 : 2)]; im.data[b + 3] = 255;
      }
      document.querySelector('.zz')?.remove();
      const k = document.createElement('canvas'); k.className = 'zz'; k.width = tex.width; k.height = tex.height;
      k.getContext('2d')!.putImageData(im, 0, 0);
      const s = ctx.canvas; k.style.cssText = s.style.cssText; k.style.position = 'absolute'; k.style.left = s.offsetLeft + 'px'; k.style.top = s.offsetTop + 'px'; k.style.width = s.offsetWidth + 'px'; k.style.height = s.offsetHeight + 'px'; k.style.pointerEvents = 'none';
      s.after(k);
    };
  });
  page.setDefaultTimeout(120_000);
  void page.getByText('saved by an earlier Playtest').waitFor({ timeout: 100_000 }).then(() => { console.log('STOP: app/dist and the save have different rules versions. Rebuild app/dist from this worktree.'); process.exit(1); }, () => {});
  await openSaveFile(page, save, { waitTurn: turn, timeout: 200_000 });
  await clearOverlays(page);
  if (mode === '3d') {
    await page.evaluate(() => window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail: '3d' })));
    await page.waitForFunction(() => document.querySelector('canvas.map-canvas')?.getAttribute('data-map-mode') === '3d', null, { timeout: 300_000 });
  }
  const skipped: string[] = [];
  let previousLean = 0;
  for (const [name, at, zoom = '-', lean = '-', spin = '-'] of views) {
    const pos = await page.evaluate((at) => {
      const v = (window as any).legatum.getState().views[0];
      const m = at.match(/^(\d+),(\d+)$/);
      if (m) { const c = Number(m[1]), r = Number(m[2]); return { q: c - ((r - (r & 1)) / 2), r }; }
      return v.cities.find((c: any) => c.name === at)?.pos;
    }, at);
    if (!pos) throw new Error(`no such place: ${at}`);
    await page.evaluate((p) => (window as any).legatum.getState().jumpTo(p, true), pos);
    await page.waitForTimeout(1500);
    if (zoom !== '-') await page.evaluate((z) => { const m = (window as any).legatumMap; m.camera.zoom = z; m.redraw(); }, Number(zoom));
    // Keep the existing relative lean control. Turn is an absolute angle.
    const drag = async (dx: number, dy: number) => {
      if (!dx && !dy) return;
      await page.keyboard.down('Alt'); await page.mouse.move(W / 2, H / 2); await page.mouse.down();
      await page.mouse.move(W / 2 + dx, H / 2 + dy, { steps: 6 }); await page.mouse.up(); await page.keyboard.up('Alt');
    };
    if (mode === '3d') {
      const target = spin === '-' ? 0 : Number(spin), tilt = lean === '-' ? 0 : Number(lean);
      if (!Number.isFinite(target)) throw new Error('Invalid turn: ' + spin);
      const readTurn = () => page.evaluate(() => (window as any).legatumMap.camera.table.turn as number);
      const delta = (actual: number) => ((target - actual) % 360 + 540) % 360 - 180;
      if (delta(0) !== 0 && Math.abs(delta(0)) < 6) {
        console.error(`Skipping ${name}: requested ${target}°. Turns within 6° of north snap to 0°.`);
        skipped.push(name);
        continue;
      }
      // At the snap boundary the first reachable step from north is 6.3°.
      const tolerance = Math.abs(delta(0)) === 6 ? 0.31 : 0.25;
      let actual = await readTurn();
      for (let attempt = 0; attempt < 6; attempt++) {
        const dy = tilt - previousLean;
        if (!dy && Math.abs(delta(actual)) <= tolerance) break;
        // Keep the pointer inside the map even at small desktop sizes.
        const limit = Math.floor(W / 3);
        // Aim just outside the snap boundary when exactly 6° is requested.
        const bias = Math.abs(delta(0)) === 6 ? Math.sign(delta(0)) * 0.15 : 0;
        const pixels = Math.round(-(delta(actual) + bias) / 0.35);
        await drag(Math.max(-limit, Math.min(limit, pixels)), dy);
        previousLean = tilt;
        actual = await readTurn();
      }
      console.log(name, 'requested turn', target, 'camera turn', actual);
      if (!Number.isFinite(actual) || Math.abs(delta(actual)) > tolerance) {
        console.error(`Skipping ${name}: requested ${target}°, camera reached ${actual}°.`);
        skipped.push(name);
        continue;
      }
    }
    await page.mouse.move(W / 2, 6);
    await page.waitForTimeout(Number(process.env.SETTLE ?? 15_000));
    if (mode === '3d') await page.evaluate(() => (window as any).reveal());
    await page.screenshot({ path: `${out}/${name}.png`, timeout: 180_000 });
    await page.evaluate(() => document.querySelector('.zz')?.remove());
    console.log('shot', name);
  }
  await browser.close(); await server.close();
  if (skipped.length) throw new Error('Skipped views: ' + skipped.join(', '));
});
