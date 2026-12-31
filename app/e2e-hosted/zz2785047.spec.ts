import { test as base, chromium } from '@playwright/test';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { openSaveFile } from '../e2e/autosave';
import { clearOverlays } from './clearOverlays';
// @ts-expect-error plain
import { startStaticServer } from './serve.mjs';
const out = process.env.SHOTS!;
const save = process.env.SAVE!, turn = Number(process.env.TURN), [W, H] = (process.env.SIZE ?? '1440x900').split('x').map(Number);
const scenes = [JSON.parse(readFileSync(process.env.SCENE!, 'utf8'))].flat();
const mode = process.env.MODE ?? '3d';
base('shots', async () => {
  base.setTimeout(1_700_000);
  const server = await startStaticServer(0, fileURLToPath(new URL(process.env.DIST ?? '../dist', import.meta.url)));
  const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=vulkan', '--enable-features=Vulkan', '--enable-unsafe-webgpu', '--ignore-gpu-blocklist', '--disable-software-rasterizer'] });
  const page = await browser.newPage({ viewport: { width: W, height: H }, bypassCSP: true, reducedMotion: 'no-preference', baseURL: server.url });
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
  try {
  await openSaveFile(page, save, { waitTurn: turn, timeout: 200_000 });
  await clearOverlays(page);
  if (mode === '3d') {
    await page.evaluate(() => window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail: '3d' })));
    await page.waitForFunction(() => document.querySelector('canvas.map-canvas')?.getAttribute('data-map-mode') === '3d', null, { timeout: 300_000 });
  }

  await page.addScriptTag({ content: readFileSync(`${out}/plan.js`, 'utf8') });
  if (process.env.RECORD) await page.evaluate(() => {
    const w = window as any; let last: any;
    w.tableFx = (_: any, plan: any, t: number, v: any, fell: any) => { last = { plan, t, v, fell }; (w.muzzles ??= {})[t] = plan.shots.map((s: any) => v.muzzle(s)); };
    w.filmed = () => {
      const { plan, v, fell } = last, pts = [...plan.shots, ...plan.clashes].flatMap((s: any) => [s.from, s.to]);
      const x0 = Math.min(...pts.map((p: any) => p.x)) - 130, y0 = Math.min(...pts.map((p: any) => p.y)) - 110, nx = Math.ceil((Math.max(...pts.map((p: any) => p.x)) + 130 - x0) / 9) + 1, ny = Math.ceil((Math.max(...pts.map((p: any) => p.y)) + 110 - y0) / 9) + 1;
      const grid = [0, 30].map((z) => Array.from({ length: nx * ny }, (_, i) => { const p = v.up({ x: x0 + (i % nx) * 9, y: y0 + Math.floor(i / nx) * 9 }, z); return [+p.x.toFixed(2), +p.y.toFixed(2)]; }));
      const spot = (i: number) => ({ x: x0 + (i % nx) * 9, y: y0 + Math.floor(i / nx) * 9 }), land = v.ground ? Array.from({ length: nx * ny }, (_, i) => v.ground(spot(i))) : null, wet = Array.from({ length: nx * ny }, (_, i) => (land ? land[i] === 'water' : v.wet(spot(i))) ? 1 : 0);
      const muzzles = w.muzzles; w.muzzles = {};
      return { plan: { ...plan, moves: [...plan.moves], hp: [], cueDelay: [], wallBars: [], ghosts: [] }, x0, y0, nx, ny, grid, wet, land, muzzles, plates: v.plates, hexPx: v.hexPx, far: v.far, w: v.w, h: v.h, towns: [...new Set(plan.breaches.map((b: any) => b.city))].map((id) => [id, v.cityGround(id)]), falls: plan.deaths.map((d: any) => fell(d)), dpr: devicePixelRatio };
    };
  });
  await page.evaluate(() => { (window as any).home = (window as any).legatum.getState().views[0]; });
  let stance = [0, 0];
  for (const scene of scenes) {
  const dir = scene.name ? `${out}/${scene.name}` : out;
  mkdirSync(dir, { recursive: true });
  // "auto" takes the seen place whose hexes suit the fights best: open ground, or the terrains asked for.
  const place = await page.evaluate((s) => {
    const v = (window as any).home, W = v.width, m = String(s.place ?? 'auto').match(/^(\d+),(\d+)$/);
    const hex = (c: number, r: number) => ({ q: c - ((r - (r & 1)) / 2), r, c });
    if (m) return hex(Number(m[1]), Number(m[2]));
    const town = v.cities.find((c: any) => c.name === s.place || s.place === 'city' && c.visible && c.owner !== v.me || s.place === 'mine' && c.owner === v.me);
    if (town) return { ...town.pos, c: town.pos.q + ((town.pos.r - (town.pos.r & 1)) / 2) };
    if (s.place && s.place !== 'auto') return null;
    const like = s.ground ?? ['Grassland', 'Plains'], spots = s.fights.flatMap((f: any) => [f.at, f.to]);
    let best: any, most = -1;
    for (let r = 6; r < v.height - 6; r++) for (let c = 8; c < W - 8; c++) {
      const score = spots.reduce((n: number, [dc, dr]: number[]) => { const t = v.tiles[(r + dr) * W + c + dc]; return n + (t?.explored ? 1 : 0) + (like.includes(t?.terrain) ? 3 : 0) + (t?.explored && !t.improvement ? 1 : 0) - (v.cities.some((x: any) => x.pos.r === r + dr && Math.abs(x.pos.q + ((x.pos.r - (x.pos.r & 1)) / 2) - c - dc) < 1) ? 9 : 0); }, 0);
      if (score > most) { most = score; best = hex(c, r); }
    }
    return best;
  }, scene);
  if (!place) throw new Error(`no such place: ${scene.place}`);
  const info = await page.evaluate(({ s, place }) => {
    const store = (window as any).legatum, F = (window as any).fightPlan, st = store.getState(), v = (window as any).home;
    const hex = ([dc, dr]: number[]) => { const c = place.c + dc, r = place.r + dr; return { q: c - ((r - (r & 1)) / 2), r }; };
    const same = (a: any, b: any) => a.q === b.q && a.r === b.r;
    const land = (h: any) => v.tiles[h.r * v.width + ((h.q + ((h.r - (h.r & 1)) / 2)) % v.width + v.width) % v.width];
    const foe = s.foe ?? v.players.find((p: any) => p.team !== v.team).id;
    const soldier = v.units.find((u: any) => u.military && u.owner === v.me) ?? v.units.find((u: any) => u.military);
    const units: any[] = [], events: any[] = [], fallen: any[] = [], notes: string[] = [];
    let id = 900000;
    // Units of two empires only: `by` is ours unless the fight says `"foe": true`.
    const unit = (kind: string, owner: number, at: any, hp: number) => {
      const old = units.find((u) => same(u.pos, at) && u.owner === owner) ;
      if (old) { old.hp = Math.min(old.hp, hp); return old; }
      const u = { ...soldier, id: ++id, owner, kind, pos: at, hp, goto: null, path: undefined, level: 0, name: null, promotions: [], needs_orders: false, fortify: 0, siege: !!s.siege, campaign: null, automation: null, standing_order: null };
      units.push(u); return u;
    };
    const cityAt = (at: any) => v.cities.find((c: any) => same(c.pos, at));
    for (const f of s.fights) {
      const from = hex(f.at), to = hex(f.to), us = f.foe ? foe : v.me, them = f.foe ? v.me : foe, dmg = f.dmg ?? 34;
      for (const h of [from, to]) { const l = land(h); notes.push(`${JSON.stringify(h)} ${l?.terrain} ${l?.visible ? 'seen' : 'UNSEEN'}`); }
      const a = f.by === 'city' ? cityAt(from) : unit(f.by, us, from, 100 - (f.back ?? 0));
      const town = f.on === 'city' ? cityAt(to) : null, d = town ?? unit(f.on, them, to, f.dies ? 0 : 100 - dmg);
      if (!a || !d) throw new Error('no city there');
      events.push({ type: 'Battle', attacker: f.by === 'city' ? { city: a.id } : a.id, attacker_owner: a.owner,
        defender: town ? { kind: 'City', city: town.id, owner: town.owner } : { kind: 'Unit', unit: d.id, owner: d.owner }, at: to, attacker_at: from,
        attacker_strength: { base: 20, total: 20, modifiers: [] }, defender_strength: { base: 20, total: 20, modifiers: [] }, damage_to_attacker: f.back ?? 0, damage_to_defender: dmg,
        attacker_roll: 0, defender_roll: 0, attacker_hp_after: 100 - (f.back ?? 0), defender_hp_after: f.dies ? 0 : (town ? Math.max(0, town.hp - dmg) : 100 - dmg), ranged: !f.melee, meeting: false });
      if (f.dies && !town) { events.push({ type: 'UnitDestroyed', unit: d.id, owner: d.owner, unit_kind: d.kind, at: to }); fallen.push(d.id); }
      if (f.takes && town) events.push({ type: 'CityCaptured', city: town.id, from: town.owner, to: a.owner });
      if (f.step) events.push({ type: 'UnitMoved', unit: a.id, owner: a.owner, from, to });
    }
    const placed = new Set(units.map((u) => `${u.pos.q},${u.pos.r}`));
    const cities = v.cities.map((c: any) => s.city && events.some((e) => e.type === 'Battle' && same(e.at, c.pos)) ? { ...c, ...s.city } : c);
    const tiles = v.tiles.map((t: any) => t.explored ? { ...t, visible: true } : t);
    const others = s.crowd ? v.units.filter((u: any) => !placed.has(`${u.pos.q},${u.pos.r}`)) : [];
    const before = { ...v, cities, tiles, units: [...others, ...units.map((u) => ({ ...u, hp: 100 }))] };
    const after = { ...v, cities, tiles, units: [...others, ...units.filter((u) => !fallen.includes(u.id)).map((u) => { const m = events.find((e) => e.type === 'UnitMoved' && e.unit === u.id); return m ? { ...u, pos: m.to } : u; })] };
    const plan = F.buildCombatPlan(events, before, after, {});
    Object.assign(plan, { seat: v.me, turn: v.turn });
    const cues = F.battleCues(events, after);
    store.setState({ views: st.views.map((x: any, i: number) => i ? x : after), selection: null , ...(s.numbers ? { report: { lines: st.views.map(() => []), hash: '', ...st.report, turn: v.turn, events: st.views.map((_: any, i: number) => i ? [] : events) } } : { report: null }) });
    (window as any).film = { plan, list: cues };
    return { notes, total: plan.total, shots: plan.shots.map((x: any) => [x.kind, Math.round(x.launch), Math.round(x.launch + x.flight)]), clashes: plan.clashes.map((x: any) => x.t), deaths: plan.deaths.map((x: any) => x.t) };
  }, { s: scene, place });
  console.log(JSON.stringify(info));
  await page.evaluate((p) => (window as any).legatum.getState().jumpTo({ q: p.q, r: p.r }, true), place);
  await page.waitForTimeout(2500);
  if (scene.zoom) await page.evaluate((z) => { const m = (window as any).legatumMap; m.camera.zoom = z; m.redraw(); }, scene.zoom);
  const want = [scene.turn ?? 0, scene.lean ?? 0];
  if (mode === '3d' && (want[0] !== stance[0] || want[1] !== stance[1])) {
    await page.keyboard.down('Alt'); await page.mouse.move(W / 2, H / 2); await page.mouse.down();
    await page.mouse.move(W / 2 + want[0] - stance[0], H / 2 + want[1] - stance[1], { steps: 6 }); await page.mouse.up(); await page.keyboard.up('Alt');
    stance = want;
  }
  await page.mouse.move(W - 4, 4);
  const show = async (t: number, frames = 3) => {
    const seen = await page.evaluate((t) => {
      const { plan, list } = (window as any).film, now = performance.now();
      (window as any).legatum.setState({ cues: { list, start: now }, anim: { start: now, duration: 0, rate: 1, offset: t, hold: true, paths: new Map(), plan, moments: null, board: null } });
      (window as any).legatumMap.redraw();
      return (window as any).legatumMap.perf.frames;
    }, t);
    await page.waitForFunction((n) => (window as any).legatumMap.perf.frames >= n, seen + frames, { timeout: 120_000 }).catch(() => console.log('slow frame', t));
  };
  // Everything the first picture needs has to arrive first: packs, art, plates.
  await show(0); await page.waitForTimeout(Number(process.env.SETTLE ?? (scene === scenes[0] ? 20_000 : 6_000)));
  const [cw, ch] = scene.size ?? [760, 500], mid = await page.evaluate((p) => { const q = (window as any).legatumMap.toScreen({ q: p.q, r: p.r }), b = document.querySelector('canvas.map-canvas')!.getBoundingClientRect(); return { x: q.x + b.x, y: q.y + b.y }; }, place);
  const box = { x: Math.round(Math.max(0, Math.min(W - cw, mid.x - cw / 2))), y: Math.round(Math.max(0, Math.min(H - ch, mid.y - ch / 2))), width: cw, height: ch };
  const times: number[] = Array.isArray(scene.times) ? scene.times : Array.from({ length: Math.floor((scene.times.to - scene.times.from) / scene.times.step) + 1 }, (_, i) => scene.times.from + i * scene.times.step);
  for (const t of times) {
    await show(t);
    if (mode === '3d') await page.evaluate(() => (window as any).reveal());
    await page.screenshot({ path: `${dir}/f${String(t).padStart(5, '0')}.png`, timeout: 180_000, ...(scene.whole ? {} : { clip: box }) });
    await page.evaluate(() => document.querySelector('.zz')?.remove());
  }
  // A build whose board calls `window.tableFx` in place of the marks: what they would be drawn from, to try new ones away from the game.
  const rec = await page.evaluate(() => (window as any).filmed?.());
  if (rec) writeFileSync(`${dir}/rec.json`, JSON.stringify({ ...rec, box, place }));
  console.log('filmed', scene.name ?? '', times.length);
  }
  } finally { await browser.close(); await server.close(); }
});
