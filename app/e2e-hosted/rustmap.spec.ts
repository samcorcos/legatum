// The Rust map (crates/render in WebAssembly) behind ?rustmap=1, on the hosted build under its real security headers.
//   scripts/build-wasm.sh && scripts/build-rustmap.sh && scripts/build-web.sh --skip-wasm
//   (LEGATUM_WASM_NO_OPT=1 before each build where wasm-opt cannot run; LEGATUM_CHROMIUM=<path> for a local Chromium;
//   LEGATUM_SHOTS=<folder> also saves the cards on both maps at 1000x600 and 1440x900 for the UI review.)
//   cd app && npm run e2e:hosted -- rustmap
// Without the package (scripts/build-rustmap.sh) only the first test applies. That the flag costs nobody else a download
// is checked in e2e/turn-flow.spec.ts. WebGPU needs a real graphics card (LEGATUM_WEBGPU=1 also runs the map on it, on a Mac or a Linux host with /dev/dri/renderD128).
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { clearOverlays } from './clearOverlays';
import { hasLinuxHardwareGpu, LINUX_HARDWARE_GPU_ARGS } from '../e2e/chromiumGpu';
import { flatMap } from '../e2e/fixtures';
import { setMapSeed } from '../e2e/mapSeed';
import type { useGame } from '../src/store';

type Stats = { backend: string; frames: number; settled: boolean };
type Hex = { q: number; r: number };
type MapWindow = Window & {
  legatum: typeof useGame;
  legatumRustMap?: { camera: { x: number; y: number; zoom: number }; redraw(): void; stats: Stats; toScreen(h: Hex): { x: number; y: number } };
};

const save = readFileSync(new URL('../../crates/wasm/tests/fixtures/saves/p892-sea-rect-t141.current.legatum', import.meta.url), 'utf8');
const assets = new URL('../dist/assets/', import.meta.url);
const built = existsSync(assets) && readdirSync(assets).some((f) => /^legatum_rustmap_bg-.*\.wasm$/.test(f));

const software = process.env.LEGATUM_SOFTWARE === '1';
const webgpu = !software && process.env.LEGATUM_WEBGPU === '1';
const webgpuArgs = software
  ? []
  : process.platform === 'darwin'
    ? ['--enable-gpu', '--use-angle=metal', '--enable-unsafe-webgpu']
    : (hasLinuxHardwareGpu() || webgpu ? [...LINUX_HARDWARE_GPU_ARGS] : []);
test.use({ viewport: { width: 1000, height: 600 }, ...(webgpu && webgpuArgs.length ? { launchOptions: { args: webgpuArgs } } : {}) });
test.beforeEach(({ page }) => page.addInitScript(flatMap));

async function open(page: Page, query: string) {
  const errors: string[] = [];
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  page.on('pageerror', (e) => errors.push(e.message));
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.addInitScript((game) => {
    localStorage.setItem('legatum.autosave.v1', game);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, save);
  await page.goto(`/?client=wasm${query}`);
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.map-wrap canvas').first()).toBeVisible({ timeout: 60_000 });
  return errors;
}

const settled = (page: Page) => page.waitForFunction(() => (window as unknown as MapWindow).legatumRustMap?.stats.settled, null, { timeout: 120_000 });
const stats = (page: Page) => page.evaluate(() => { const { backend, frames } = (window as unknown as MapWindow).legatumRustMap!.stats; return { backend, frames }; });
const camera = (page: Page) => page.evaluate(() => ({ ...(window as unknown as MapWindow).legatumRustMap!.camera }));

/** How many different colours the map shows on a grid of points: a blank canvas has one. */
async function colours(page: Page): Promise<number> {
  const shot = (await page.screenshot()).toString('base64');
  return page.evaluate(async (b64) => {
    const img = new Image();
    img.src = `data:image/png;base64,${b64}`;
    await img.decode();
    const c = document.createElement('canvas');
    [c.width, c.height] = [img.width, img.height];
    const g = c.getContext('2d')!;
    g.drawImage(img, 0, 0);
    const seen = new Set<string>();
    for (let y = 10; y < img.height; y += 20) for (let x = 10; x < img.width; x += 20) seen.add(g.getImageData(x, y, 1, 1).data.join());
    return seen.size;
  }, shot);
}

test('a map that cannot start gives way to the ordinary one', async ({ page }) => {
  await page.route(/legatum_rustmap_bg-.*\.wasm$/, (route) => route.abort());
  await open(page, '&rustmap=1');
  await expect(page.locator('canvas[data-game-map]')).toBeVisible({ timeout: 60_000 });
  await expect(page.locator('[data-rust-map]')).toHaveCount(0);
});

for (const [query, backend] of [['webgl2', 'webgl2'], ...(webgpu ? [['1', 'webgpu']] : [])]) {
  test(`draws the game, pans, zooms and follows a new view with ${backend}`, async ({ page }) => {
    test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
    const errors = await open(page, `&rustmap=${query}`);
    await settled(page);
    expect((await stats(page)).backend).toBe(backend);
    // Leave only the map on screen.
    await clearOverlays(page);
    await page.addStyleTag({ content: '.game > *:not(.map-wrap) { visibility: hidden !important; }' });
    // A pan by the pointer: the land under it moves with it. (A press on the selected unit would drag a route instead.)
    await page.evaluate(() => (window as unknown as MapWindow).legatum.getState().select(null));
    const before = await camera(page);
    await page.mouse.move(500, 300);
    await page.mouse.down();
    await page.mouse.move(420, 260, { steps: 4 });
    await page.mouse.up();
    const panned = await camera(page);
    expect(panned.x - before.x).toBeCloseTo(80 / before.zoom, 3);
    expect(panned.y - before.y).toBeCloseTo(40 / before.zoom, 3);
    await page.mouse.wheel(0, -200);
    await expect.poll(async () => (await camera(page)).zoom).toBeGreaterThan(before.zoom);
    await settled(page);
    // A new view of the same game is drawn without starting again.
    const { frames } = await stats(page);
    await page.evaluate(() => {
      const game = (window as unknown as MapWindow).legatum;
      const { views, seat } = game.getState();
      game.setState({ views: views!.map((v, i) => (i === seat ? { ...v, units: [] } : v)) });
    });
    await expect.poll(async () => (await stats(page)).frames).toBeGreaterThan(frames);
    expect(await colours(page)).toBeGreaterThan(100);
    expect(errors).toEqual([]);
  });
}

/** One of your units with moves and no order, off any city, and an open tile of plain land beside it, on screen. */
async function aUnitToMove(page: Page) {
  const pick = await page.evaluate(() => {
    const s = (window as unknown as MapWindow).legatum.getState();
    const v = s.views![s.seat];
    const ordered = new Set((s.orders[s.seat] ?? []).map((o) => ('unit' in o ? o.unit : -1)));
    const taken = (h: Hex) => v.units.some((u) => u.pos.q === h.q && u.pos.r === h.r) || v.cities.some((c) => c.pos.q === h.q && c.pos.r === h.r);
    const land = (h: Hex) => {
      const col = h.q + (h.r - (h.r & 1)) / 2;
      const t = h.r >= 0 && h.r < v.height && col >= 0 && col < v.width ? v.tiles[h.r * v.width + col] : null;
      return !!t?.visible && !!t.terrain && !['Coast', 'Ocean', 'Mountains', 'Lake'].includes(t.terrain);
    };
    for (const u of v.units) {
      if (u.owner !== v.me || !u.military || u.moves_left < u.max_moves || ordered.has(u.id) || u.occupation_lock != null) continue;
      if (v.cities.some((c) => c.pos.q === u.pos.q && c.pos.r === u.pos.r) || v.units.filter((x) => x.pos.q === u.pos.q && x.pos.r === u.pos.r).length > 1) continue;
      for (const [dq, dr] of [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]]) {
        const to = { q: u.pos.q + dq, r: u.pos.r + dr };
        if (land(to) && !taken(to)) return { unit: u.id, from: u.pos, to };
      }
    }
    return null;
  });
  expect(pick).not.toBeNull();
  // Bring it to the middle of the map.
  await page.evaluate(({ from }) => {
    const map = (window as unknown as MapWindow).legatumRustMap!;
    const box = document.querySelector('[data-rust-map]')!.getBoundingClientRect();
    const p = map.toScreen(from);
    map.camera.x += (p.x - box.width / 2) / map.camera.zoom;
    map.camera.y += (p.y - box.height / 2) / map.camera.zoom;
    map.redraw();
  }, pick!);
  const at = (h: Hex) => page.evaluate((h) => {
    const box = document.querySelector('[data-rust-map]')!.getBoundingClientRect();
    const p = (window as unknown as MapWindow).legatumRustMap!.toScreen(h);
    return { x: box.left + p.x, y: box.top + p.y };
  }, h);
  return { ...pick!, at };
}

const orderOf = (page: Page, unit: number) => page.evaluate((unit) => {
  const s = (window as unknown as MapWindow).legatum.getState();
  return (s.orders[s.seat] ?? []).find((o) => 'unit' in o && o.unit === unit && (o.type === 'MoveUnit' || o.type === 'MoveUnitPath')) ?? null;
}, unit);

test('selects a unit with a click and moves it with a right-click', async ({ page }) => {
  test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
  const errors = await open(page, '&rustmap=webgl2');
  await settled(page);
  await clearOverlays(page);
  // Only the map takes the clicks.
  await page.addStyleTag({ content: '.game > *:not(.map-wrap) { visibility: hidden !important; }' });
  await page.evaluate(() => (window as unknown as MapWindow).legatum.getState().select(null));
  const { unit, from, to, at } = await aUnitToMove(page);
  const here = await at(from);
  await page.mouse.click(here.x, here.y);
  await expect.poll(() => page.evaluate(() => (window as unknown as MapWindow).legatum.getState().selection)).toEqual({ kind: 'unit', id: unit });
  // The hover draws the route; a right-click orders it at once.
  const there = await at(to);
  await page.mouse.move(there.x, there.y);
  await page.mouse.click(there.x, there.y, { button: 'right' });
  await expect.poll(() => orderOf(page, unit)).toMatchObject({ unit, to });
  expect(errors).toEqual([]);
});

test.describe('on a touch screen', () => {
  test.use({ hasTouch: true });
  test('a tap selects, a tap on a tile previews the route, and a second tap orders it', async ({ page }) => {
    test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
    const errors = await open(page, '&rustmap=webgl2');
    await settled(page);
    await clearOverlays(page);
    await page.addStyleTag({ content: '.game > *:not(.map-wrap) { visibility: hidden !important; }' });
    await page.evaluate(() => (window as unknown as MapWindow).legatum.getState().select(null));
    const { unit, from, to, at } = await aUnitToMove(page);
    const here = await at(from);
    await page.touchscreen.tap(here.x, here.y);
    await expect.poll(() => page.evaluate(() => (window as unknown as MapWindow).legatum.getState().selection)).toEqual({ kind: 'unit', id: unit });
    const there = await at(to);
    await page.touchscreen.tap(there.x, there.y);
    // A preview orders nothing yet.
    await page.waitForTimeout(500);
    expect(await orderOf(page, unit)).toBeNull();
    await page.touchscreen.tap(there.x, there.y);
    await expect.poll(() => orderOf(page, unit)).toMatchObject({ unit, to });
    expect(errors).toEqual([]);
  });
});

test('buying a tile: the lit tiles are drawn, and a click on one queues the purchase', async ({ page }) => {
  test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
  const errors = await open(page, '&rustmap=webgl2');
  await settled(page);
  await clearOverlays(page);
  await page.addStyleTag({ content: '.game > *:not(.map-wrap) { visibility: hidden !important; }' });
  // A city of yours with a tile the treasury can pay, the purchase opened as the city panel opens it.
  const pick = await page.evaluate(() => {
    const game = (window as unknown as MapWindow).legatum;
    const s = game.getState();
    const v = s.views![s.seat];
    const gold = v.economy.gold;
    for (const c of v.cities) {
      const tile = c.owner === v.me ? c.detail?.buyable_tiles.find((b) => b.price <= gold)?.tile : undefined;
      if (!tile) continue;
      s.select({ kind: 'city', id: c.id });
      game.setState({ place: { city: c.id, building: null, intent: 'tile', pick: null } });
      return { city: c.id, tile };
    }
    return null;
  });
  expect(pick, 'the save has a tile to buy').not.toBeNull();
  const box = (await page.locator('[data-rust-map]').boundingBox())!;
  await page.evaluate((h) => {
    const map = (window as unknown as MapWindow).legatumRustMap!;
    const box = document.querySelector('[data-rust-map]')!.getBoundingClientRect();
    const p = map.toScreen(h);
    map.camera.x += (p.x - box.width / 2) / map.camera.zoom;
    map.camera.y += (p.y - box.height / 2) / map.camera.zoom;
    map.redraw();
  }, pick!.tile);
  await settled(page);
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await expect.poll(() => page.evaluate(() => {
    const s = (window as unknown as MapWindow).legatum.getState();
    return (s.orders[s.seat] ?? []).find((o) => o.type === 'BuyTile') ?? null;
  })).toMatchObject({ type: 'BuyTile', city: pick!.city, tile: pick!.tile });
  expect(errors).toEqual([]);
});

test("the advisor's ring finds a tile on it in a new game", async ({ page }) => {
  test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.emulateMedia({ reducedMotion: 'reduce' });
  // Without the people's introduction, which waits for Begin (`e2e/fixtures.ts` `skipPeopleIntro`).
  await page.addInitScript(() => { if (location.protocol.startsWith('http')) localStorage.setItem('legatum.intro.v1', 'off'); });
  await page.goto('/?client=wasm&rustmap=webgl2');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).click();
  await settled(page);
  // Step through the advisor's opening lessons until one rings a tile on the map.
  const card = page.getByTestId('advisor'), ring = page.locator('[data-testid="advisor-ring"].map-target');
  await expect(card).toBeVisible({ timeout: 60_000 });
  const steps: string[] = [];
  for (let step = 0; step < 12 && !(await ring.count()); step++) {
    steps.push(await card.innerText());
    const button = card.getByRole('button').first();
    if (await button.count()) await button.click();
    await page.waitForTimeout(800);
  }
  await expect(ring, `a lesson rings a tile; saw: ${steps.join(' | ')}`).toBeVisible({ timeout: 10_000 });
  const box = (await ring.boundingBox())!, map = (await page.locator('[data-rust-map]').boundingBox())!;
  const x = box.x + box.width / 2, y = box.y + box.height / 2;
  expect(x > map.x && y > map.y && x < map.x + map.width && y < map.y + map.height).toBe(true);
  // Every map surface carries the map's name and its hairline focus frame (`map/mapLabel.ts`, styles.css).
  await expect(page.locator('[data-rust-map]')).toHaveAccessibleName(/^World map\. /);
  await page.locator('[data-rust-map]').focus();
  await page.keyboard.press('Shift');
  expect(await page.locator('[data-rust-map]').evaluate((el) => el.matches(':focus-visible') ? getComputedStyle(el).outlineWidth : '1px')).toBe('1px');
  expect(errors).toEqual([]);
});

test('a lost graphics context gives way to the ordinary map', async ({ page, browser }) => {
  test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
  await open(page, '&rustmap=webgl2');
  await settled(page);
  // The graphics process dies, as when a driver restarts. The reply may never come.
  void (await browser.newBrowserCDPSession()).send('Browser.crashGpuProcess').catch(() => {});
  await expect(page.locator('canvas[data-game-map]')).toBeVisible({ timeout: 60_000 });
  await expect(page.locator('[data-rust-map]')).toHaveCount(0);
});

/** Where a tile is on the page, on whichever map is drawn. */
const onPage = (page: Page, h: Hex) => page.evaluate((h) => {
  const w = window as unknown as MapWindow & { legatumMap?: { toScreen(h: Hex): { x: number; y: number } } };
  const rust = document.querySelector('[data-rust-map]');
  const box = (rust ?? document.querySelector('canvas[data-game-map]'))!.getBoundingClientRect();
  const p = rust ? w.legatumRustMap!.toScreen(h) : w.legatumMap!.toScreen(h);
  return { x: box.left + p.x, y: box.top + p.y };
}, h);

/** One of your military units with moves and no order, and the nearest enemy at War you can see. */
async function aFight(page: Page) {
  const pick = await page.evaluate(() => {
    const s = (window as unknown as MapWindow).legatum.getState();
    const v = s.views![s.seat];
    const ordered = new Set((s.orders[s.seat] ?? []).map((o) => ('unit' in o ? o.unit : -1)));
    const teamOf = (owner: number) => v.players.find((p) => p.id === owner)?.team;
    const war = (owner: number) => {
      const team = teamOf(owner);
      if (team === undefined) return owner > 200; // barbarians
      if (team === v.team) return false;
      return v.diplomacy?.relations.some((r) => ((r.a === v.team && r.b === team) || (r.b === v.team && r.a === team)) && r.state === 'War') ?? false;
    };
    const visible = (h: Hex) => { const col = h.q + (h.r - (h.r & 1)) / 2; return !!v.tiles[h.r * v.width + col]?.visible; };
    const dist = (a: Hex, b: Hex) => (Math.abs(a.q - b.q) + Math.abs(a.r - b.r) + Math.abs(a.q + a.r - b.q - b.r)) / 2;
    const foes = v.units.filter((u) => war(u.owner) && visible(u.pos) && !v.cities.some((c) => c.pos.q === u.pos.q && c.pos.r === u.pos.r));
    let best: { unit: number; from: Hex; foe: Hex; d: number } | null = null;
    for (const u of v.units) {
      if (u.owner !== v.me || !u.military || u.ranged > 0 || ordered.has(u.id) || u.occupation_lock != null || u.moves_left < u.max_moves) continue;
      for (const f of foes) {
        const d = dist(u.pos, f.pos);
        if (d >= 1 && d <= 6 && (!best || d < best.d)) best = { unit: u.id, from: u.pos, foe: f.pos, d };
      }
    }
    return best;
  });
  return pick;
}

async function playable(page: Page, query: string) {
  const errors = await open(page, query);
  if (query.includes('rustmap')) await settled(page);
  else await page.waitForTimeout(2_000);
  await clearOverlays(page);
  return errors;
}

test('hovering shows the tile card, and with a unit in hand the forecast card over an enemy', async ({ page }) => {
  test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
  const errors = await playable(page, '&rustmap=webgl2');
  await page.addStyleTag({ content: '.game > *:not(.map-wrap) { visibility: hidden !important; }' });
  await page.evaluate(() => (window as unknown as MapWindow).legatum.getState().select(null));
  const { to, at } = await aUnitToMove(page);
  const tile = await at(to);
  await page.mouse.move(tile.x, tile.y);
  await expect(page.locator('.map-wrap .tilecard')).toBeVisible();
  // Nothing in hand: no forecast.
  await expect(page.locator('.map-wrap .forecast')).toHaveCount(0);
  const fight = await aFight(page);
  expect(fight, 'the save has a unit within reach of an enemy at War').not.toBeNull();
  await page.evaluate(({ unit }) => (window as unknown as MapWindow).legatum.getState().select({ kind: 'unit', id: unit }), fight!);
  await page.evaluate(({ foe }) => (window as unknown as MapWindow).legatum.getState().jumpTo(foe), fight!);
  await page.waitForTimeout(500);
  const foe = await onPage(page, fight!.foe);
  await page.mouse.move(foe.x + 3, foe.y + 3);
  await page.mouse.move(foe.x, foe.y);
  await expect(page.locator('.map-wrap .forecast')).toBeVisible();
  expect(errors).toEqual([]);
});

test('drags a route from the unit, adds a stop with Shift, and pans from the keyboard', async ({ page }) => {
  test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
  const errors = await playable(page, '&rustmap=webgl2');
  await page.addStyleTag({ content: '.game > *:not(.map-wrap) { visibility: hidden !important; }' });
  const { unit, from, to, at } = await aUnitToMove(page);
  await page.evaluate((unit) => (window as unknown as MapWindow).legatum.getState().select({ kind: 'unit', id: unit }), unit);
  const here = await at(from), there = await at(to);
  await page.mouse.move(here.x, here.y);
  await page.mouse.down();
  await page.mouse.move(there.x, there.y, { steps: 6 });
  // Nothing is ordered until the button comes up.
  expect(await orderOf(page, unit)).toBeNull();
  await page.mouse.up();
  await expect.poll(() => orderOf(page, unit)).toMatchObject({ unit, to });
  // The game moves on to the next unit shortly after an order (commands.ts `issue`), and the map with it. Wait for that,
  // then come back to this unit.
  await expect.poll(() => page.evaluate(() => (window as unknown as MapWindow).legatum.getState().selection?.id)).not.toBe(unit);
  // Shift+right-click: a stop, kept as an exact route.
  await page.evaluate(({ unit, from }) => {
    const s = (window as unknown as MapWindow).legatum.getState();
    s.editOrders((o) => o.filter((x) => !('unit' in x && x.unit === unit)));
    s.select({ kind: 'unit', id: unit });
    s.jumpTo(from);
  }, { unit, from });
  await expect.poll(async () => { const p = await at(from); return Math.hypot(p.x - here.x, p.y - here.y); }).toBeLessThan(1);
  await page.keyboard.down('Shift');
  await page.mouse.click(there.x, there.y, { button: 'right' });
  await page.keyboard.up('Shift');
  await expect.poll(() => orderOf(page, unit)).toMatchObject({ type: 'MoveUnitPath', unit, to, stop_on_block: true });
  // A click puts the keys on the map; the arrows pan it.
  await page.evaluate(() => (window as unknown as MapWindow).legatum.getState().select(null));
  await page.mouse.click(here.x, here.y);
  await expect(page.locator('[data-rust-map]')).toBeFocused();
  await expect(page.locator('[data-rust-map]')).toHaveAttribute('role', 'application');
  const before = await camera(page);
  await page.keyboard.down('ArrowRight');
  await page.waitForTimeout(400);
  await page.keyboard.up('ArrowRight');
  expect((await camera(page)).x).toBeGreaterThan(before.x + 20);
  expect(errors).toEqual([]);
});

test.describe('on a touch screen, the cards', () => {
  test.use({ hasTouch: true });
  test('a first tap opens the touch card, a long press the tile actions, and a double tap zooms', async ({ page }) => {
    test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
    const errors = await playable(page, '&rustmap=webgl2');
    await page.addStyleTag({ content: '.game > *:not(.map-wrap) { visibility: hidden !important; }' });
    const { unit, to, at } = await aUnitToMove(page);
    await page.evaluate((unit) => (window as unknown as MapWindow).legatum.getState().select({ kind: 'unit', id: unit }), unit);
    const there = await at(to);
    await page.touchscreen.tap(there.x, there.y);
    const card = page.locator('.map-touch-card');
    await expect(card).toBeVisible();
    await expect(card.getByRole('button', { name: /^Confirm/ })).toBeVisible();
    expect(await orderOf(page, unit)).toBeNull();
    // Its Confirm gives the order the second tap would.
    await card.getByRole('button', { name: /^Confirm/ }).click();
    await expect.poll(() => orderOf(page, unit)).toMatchObject({ unit, to });
    await expect(card).toHaveCount(0);
    // A long press: the tile's actions, nothing ordered.
    const cdp = await page.context().newCDPSession(page);
    const point = [{ x: there.x, y: there.y }];
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: point });
    await page.waitForTimeout(800);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await expect(page.locator('[aria-label="Tile actions"]')).toBeVisible();
    await page.locator('[aria-label="Tile actions"]').getByRole('button', { name: 'Close tile actions' }).click();
    // A double tap with nothing in hand zooms in by half.
    await page.evaluate(() => (window as unknown as MapWindow).legatum.getState().select(null));
    const { zoom } = await camera(page);
    // Where the map is now: the touch card may have glided it.
    const box = (await page.locator('[data-rust-map]').boundingBox())!;
    const spot = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    await page.touchscreen.tap(spot.x, spot.y);
    await page.touchscreen.tap(spot.x, spot.y);
    await expect.poll(async () => (await camera(page)).zoom).toBeCloseTo(Math.min(2.4, zoom * 1.5), 3);
    expect(errors).toEqual([]);
  });
});

/** The share of pixels that differ between two screenshots of the same size. */
async function changed(page: Page, a: Buffer, b: Buffer): Promise<number> {
  return page.evaluate(async ([x, y]) => {
    const pixels = async (b64: string) => {
      const img = new Image();
      img.src = `data:image/png;base64,${b64}`;
      await img.decode();
      const c = document.createElement('canvas');
      [c.width, c.height] = [img.width, img.height];
      const g = c.getContext('2d')!;
      g.drawImage(img, 0, 0);
      return g.getImageData(0, 0, img.width, img.height).data;
    };
    const [p, q] = [await pixels(x), await pixels(y)];
    let n = 0;
    for (let i = 0; i < p.length; i += 4) if (Math.abs(p[i] - q[i]) + Math.abs(p[i + 1] - q[i + 1]) + Math.abs(p[i + 2] - q[i + 2]) > 24) n++;
    return n / (p.length / 4);
  }, [a.toString('base64'), b.toString('base64')]);
}

/** The map's own pixels, once the worker has drawn what it was last told. */
async function mapShot(page: Page): Promise<Buffer> {
  await page.waitForTimeout(800);
  await settled(page);
  return page.locator('[data-rust-map] canvas.map-canvas').screenshot({ animations: 'disabled' });
}

test('the lens bar: Settle washes the sites with its key, a recommended site opens its card, and Yields draws icons', async ({ page }) => {
  test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
  const errors = await playable(page, '&rustmap=webgl2');
  await page.addStyleTag({ content: '.game > *:not(.map-wrap) { visibility: hidden !important; }' });
  await page.evaluate(() => (window as unknown as MapWindow).legatum.getState().select(null));
  const bar = page.locator('.minimap .map-lenses');
  await expect(bar).toBeVisible();
  // The advisor's "Lens, then Yields" finds its target (Advisor.tsx `mapYields`).
  await expect(bar.locator('[data-overlay="yields"]')).toBeVisible();
  // Hide the cards, so only the map's own drawing changes.
  await page.addStyleTag({ content: '.minimap, .map-compass { visibility: hidden !important; }' });
  const plain = await mapShot(page);
  await page.evaluate(() => {
    const radio = [...document.querySelectorAll<HTMLButtonElement>('.map-lenses [role="radio"]')].find((b) => b.textContent === 'Settle');
    radio!.click();
  });
  await expect(page.locator('.map-lenses .settle-legend')).toHaveCount(1);
  const settle = await mapShot(page);
  expect(await changed(page, plain, settle)).toBeGreaterThan(0.02);
  await page.evaluate(() => document.querySelector<HTMLButtonElement>('.map-lenses [data-overlay="yields"]')!.click());
  await expect(page.locator('.map-lenses [data-overlay="yields"]')).toHaveAttribute('aria-checked', 'true');
  const yields = await mapShot(page);
  expect(await changed(page, settle, yields)).toBeGreaterThan(0.005);
  // The best site's button jumps there and opens its card.
  await page.evaluate(() => document.querySelector<HTMLButtonElement>('.settle-recommendations button[data-settle-rank="1"]')!.click());
  await expect(page.locator('.map-touch-card[data-settlement="true"]')).toBeVisible();
  await expect(page.locator('.map-touch-card .settlement-details')).toBeVisible();
  // Off again, the map is as it was.
  await page.evaluate(() => {
    document.querySelector<HTMLButtonElement>('.map-lenses [data-overlay="yields"]')!.click();
    [...document.querySelectorAll<HTMLButtonElement>('.map-lenses [role="radio"]')].find((b) => b.textContent === 'Default')!.click();
  });
  expect(errors).toEqual([]);
});

test('under the Settle lens, land that is not a site says why on hover', async ({ page }) => {
  test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
  const errors = await playable(page, '&rustmap=webgl2');
  await page.addStyleTag({ content: '.game > *:not(.map-wrap) { visibility: hidden !important; } .minimap { visibility: hidden !important; }' });
  await page.evaluate(() => (window as unknown as MapWindow).legatum.getState().select(null));
  await page.evaluate(() => [...document.querySelectorAll<HTMLButtonElement>('.map-lenses [role="radio"]')].find((b) => b.textContent === 'Settle')!.click());
  // A land tile beside your capital: too close to found a city.
  const near = await page.evaluate(() => {
    const s = (window as unknown as MapWindow).legatum.getState();
    const v = s.views![s.seat];
    const home = v.cities.find((c) => c.owner === v.me && c.is_capital) ?? v.cities.find((c) => c.owner === v.me)!;
    for (const [dq, dr] of [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]]) {
      const h = { q: home.pos.q + dq, r: home.pos.r + dr };
      const col = h.q + (h.r - (h.r & 1)) / 2;
      const t = v.tiles[h.r * v.width + col];
      if (t?.explored && t.terrain && !['Coast', 'Ocean', 'Lake'].includes(t.terrain) && !v.units.some((u) => u.pos.q === h.q && u.pos.r === h.r)) return { home: home.pos, h };
    }
    return null;
  });
  expect(near).not.toBeNull();
  await page.evaluate(({ home }) => (window as unknown as MapWindow).legatum.getState().jumpTo(home), near!);
  await page.waitForTimeout(800);
  const at = await onPage(page, near!.h);
  await page.mouse.move(at.x + 2, at.y + 2);
  await page.mouse.move(at.x, at.y);
  await expect(page.locator('[data-testid="tile-note"]')).toBeVisible({ timeout: 5_000 });
  expect(errors).toEqual([]);
});

test('the minimap shows where the map looks, and a click or a drag on it moves the map', async ({ page }) => {
  test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
  const errors = await playable(page, '&rustmap=webgl2');
  await page.addStyleTag({ content: '.game > *:not(.map-wrap) { visibility: hidden !important; }' });
  const mini = page.locator('.minimap [data-testid="minimap-canvas"]');
  await expect(mini).toBeVisible();
  const box = (await mini.boundingBox())!;
  const before = await camera(page);
  await page.mouse.click(box.x + 6, box.y + 6);
  await expect.poll(async () => (await camera(page)).x).toBeLessThan(before.x);
  const clicked = await camera(page);
  // A drag across the minimap follows the pointer.
  await page.mouse.move(box.x + 8, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width - 8, box.y + box.height / 2, { steps: 6 });
  await page.mouse.up();
  await expect.poll(async () => (await camera(page)).x).toBeGreaterThan(clicked.x + 50);
  // The map keeps the keyboard afterwards.
  await expect(page.locator('[data-rust-map]')).toBeFocused();
  expect(errors).toEqual([]);
});

// Screenshots of the cards on both maps, for the UI review: LEGATUM_SHOTS=<folder>.
const shots = process.env.LEGATUM_SHOTS;
for (const [w, h] of [[1000, 600], [1440, 900]]) {
  for (const [name, query] of [['rust', '&rustmap=webgl2'], ['ordinary', '']]) {
    test.describe(`shots ${name} ${w}x${h}`, () => {
      test.use({ viewport: { width: w, height: h }, hasTouch: true });
      test(`the cards on the ${name} map at ${w}x${h}`, async ({ page }) => {
        test.skip(!shots || (name === 'rust' && !built), 'LEGATUM_SHOTS names no folder');
        await playable(page, query);
        await page.evaluate(() => (window as unknown as MapWindow).legatum.getState().select(null));
        const pick = await page.evaluate(() => {
          const s = (window as unknown as MapWindow).legatum.getState();
          const v = s.views![s.seat];
          const u = v.units.find((x) => x.owner === v.me && x.military && !v.cities.some((c) => c.pos.q === x.pos.q && c.pos.r === x.pos.r));
          return u ? { id: u.id, pos: u.pos, to: { q: u.pos.q + 1, r: u.pos.r } } : null;
        });
        await page.evaluate((p) => (window as unknown as MapWindow).legatum.getState().jumpTo(p.pos), pick!);
        await page.waitForTimeout(1_500);
        const tile = await onPage(page, pick!.to);
        await page.mouse.move(tile.x, tile.y);
        await page.waitForTimeout(1_200);
        await page.screenshot({ path: `${shots}/${name}-${w}x${h}-hover-tile.png` });
        const fight = await aFight(page);
        if (fight) {
          await page.evaluate(({ unit }) => (window as unknown as MapWindow).legatum.getState().select({ kind: 'unit', id: unit }), fight);
          await page.evaluate(({ foe }) => (window as unknown as MapWindow).legatum.getState().jumpTo(foe), fight);
          await page.waitForTimeout(1_500);
          const foe = await onPage(page, fight.foe);
          await page.mouse.move(foe.x + 3, foe.y + 3);
          await page.mouse.move(foe.x, foe.y);
          await page.waitForTimeout(1_200);
          await page.screenshot({ path: `${shots}/${name}-${w}x${h}-hover-forecast.png` });
        }
        await page.evaluate((p) => (window as unknown as MapWindow).legatum.getState().select({ kind: 'unit', id: p.id }), pick!);
        await page.evaluate((p) => (window as unknown as MapWindow).legatum.getState().jumpTo(p.pos), pick!);
        await page.waitForTimeout(1_500);
        const there = await onPage(page, pick!.to);
        await page.touchscreen.tap(there.x, there.y);
        await page.waitForTimeout(1_200);
        await page.screenshot({ path: `${shots}/${name}-${w}x${h}-touch-card.png` });
      });
    });
  }
}

/** Open the tile purchase on a city of yours with tiles the treasury can pay, centred on screen: its lit tiles. */
async function aPurchase(page: Page) {
  const pick = await page.evaluate(() => {
    const game = (window as unknown as MapWindow).legatum;
    const s = game.getState();
    const v = s.views![s.seat];
    const gold = v.economy.gold;
    let best: { city: number; pos: Hex; tiles: Hex[] } | null = null;
    for (const c of v.cities) {
      const tiles = c.owner === v.me ? (c.detail?.buyable_tiles ?? []).filter((b) => b.price <= gold).map((b) => b.tile) : [];
      if (tiles.length > (best?.tiles.length ?? 2)) best = { city: c.id, pos: c.pos, tiles };
    }
    if (!best) return null;
    s.select({ kind: 'city', id: best.city });
    game.setState({ place: { city: best.city, building: null, intent: 'tile', pick: null } });
    s.jumpTo(best.pos);
    return best;
  });
  expect(pick, 'the save has a city with three tiles to buy').not.toBeNull();
  await page.waitForTimeout(1_500);
  return pick!;
}

/** The hover card over `hovered`: how far it stands from its tile (edge to edge, CSS px), and how many of the other
 * `tiles` have their middle under it. */
async function cardOver(page: Page, tiles: Hex[], hovered: Hex) {
  const card = (await page.locator('.map-wrap .tilecard').boundingBox())!;
  const own = await onPage(page, hovered);
  const zoom = await page.evaluate(() => (window as unknown as MapWindow).legatumRustMap!.camera.zoom);
  const r = 36 * zoom;
  const gap = Math.hypot(Math.max(0, card.x - (own.x + r), own.x - r - (card.x + card.width)), Math.max(0, card.y - (own.y + r), own.y - r - (card.y + card.height)));
  let under = 0;
  for (const t of tiles) {
    if (t.q === hovered.q && t.r === hovered.r) continue;
    const p = await onPage(page, t);
    if (p.x > card.x && p.x < card.x + card.width && p.y > card.y && p.y < card.y + card.height) under++;
  }
  return { gap: Math.round(gap), under };
}

for (const [w, h] of [[1000, 600], [1440, 900]]) {
  test.describe(`buying a tile at ${w}x${h}`, () => {
    test.use({ viewport: { width: w, height: h } });
    test(`the hover card stands by its tile and keeps off the other lit tiles at ${w}x${h}`, async ({ page }) => {
      test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
      const errors = await playable(page, '&rustmap=webgl2');
      const { tiles } = await aPurchase(page);
      await settled(page);
      // Every lit tile on the free map in turn (one under a panel shows no card).
      const seen: { tile: Hex; gap: number; under: number }[] = [];
      for (const hovered of tiles) {
        const p = await onPage(page, hovered);
        const free = await page.evaluate(({ x, y }) => document.elementFromPoint(x, y)?.closest('[data-rust-map]') != null, p);
        if (!free) continue;
        await page.mouse.move(p.x + 2, p.y + 2);
        await page.mouse.move(p.x, p.y);
        await expect(page.locator('.map-wrap .tilecard')).toBeVisible();
        await page.waitForTimeout(150);
        seen.push({ tile: hovered, ...(await cardOver(page, tiles, hovered)) });
        await page.mouse.move(w - 2, h / 2);
        await expect(page.locator('.map-wrap .tilecard')).toHaveCount(0);
      }
      console.log(`${w}x${h} lit tiles: ${JSON.stringify(seen)}`);
      expect(seen.length).toBeGreaterThan(3);
      // Beside its tile: within about 100 px at 1440x900. At 1000x600 the panels round the city (the purchase panel,
      // the ribbon, This Turn, the minimap's lens bar) leave no room beside many of its tiles, and the card goes where it
      // covers no panel: never across the whole map.
      if (w >= 1200) expect(seen.filter((s) => s.gap > 100), JSON.stringify(seen)).toEqual([]);
      expect(Math.max(...seen.map((s) => s.gap))).toBeLessThanOrEqual(300);
      // Off the other lit tiles where there is room; beside its tile a card may cover two where they ring the city closely.
      expect(Math.max(...seen.map((s) => s.under)), JSON.stringify(seen)).toBeLessThanOrEqual(w >= 1200 ? 2 : 3);
      expect(errors).toEqual([]);
    });
  });
}

// Shots for the polish lane (touch known up front, ring labels by their ring, hover cards off lit tiles), on both maps:
// LEGATUM_SHOTS=<folder>.
for (const [w, h] of [[1000, 600], [1440, 900], [390, 844]]) {
  const phone = w < 500;
  for (const [name, query] of [['rust', '&rustmap=webgl2'], ['ordinary', '']]) {
    test.describe(`polish shots ${name} ${w}x${h}`, () => {
      test.use({ viewport: { width: w, height: h }, hasTouch: phone, isMobile: phone });
      test(`the polish scenes on the ${name} map at ${w}x${h}`, async ({ page }) => {
        test.skip(!shots || (name === 'rust' && !built), 'LEGATUM_SHOTS names no folder');
        await playable(page, query);
        // The first frame, before any touch: a unit beside a city, its banner whole on a phone.
        await page.evaluate(() => {
          const s = (window as unknown as MapWindow).legatum.getState();
          const v = s.views![s.seat];
          s.select(null);
          const c = v.cities.find((x) => x.owner === v.me && v.units.some((u) => u.owner === v.me && Math.abs(u.pos.q - x.pos.q) + Math.abs(u.pos.r - x.pos.r) <= 1));
          s.jumpTo((c ?? v.cities[0]).pos);
        });
        await page.waitForTimeout(2_000);
        await page.screenshot({ path: `${shots}/${name}-${w}x${h}-first-frame.png` });
        // A purchase open, a lit tile hovered (a mouse only).
        const { tiles } = await aPurchase(page);
        if (!phone) {
          const p = await onPage(page, tiles[0]);
          await page.mouse.move(p.x + 2, p.y + 2);
          await page.mouse.move(p.x, p.y);
          await page.waitForTimeout(1_200);
        }
        await page.screenshot({ path: `${shots}/${name}-${w}x${h}-buy-hover.png` });
        // Off the map, onto the city panel: no hover card over the rings.
        if (!phone) await page.mouse.move(100, h / 2);
        // An airbase near the top of the screen, a Bomber and a Fighter in it: their rings' labels.
        await page.evaluate(() => {
          const game = (window as unknown as MapWindow).legatum;
          const s = game.getState();
          s.editOrders((o) => o.filter((x) => x.type !== 'BuyTile'));
          game.setState({ place: null });
          const v = s.views![s.seat];
          const c = v.cities.find((x) => x.owner === v.me)!;
          const plane = (id: number, kind: string) => ({ id, owner: v.me, kind, city: c.id, hp: 100, level: 0, xp: 0 });
          const views = s.views!.map((x, i) => (i === s.seat ? { ...x, aircraft: [...(x.aircraft ?? []), plane(990001, 'Bomber'), plane(990002, 'Fighter')] } : x));
          game.setState({ views: views as never });
          s.select({ kind: 'city', id: c.id });
          s.jumpTo(c.pos);
        });
        await page.waitForTimeout(1_500);
        // Put the base near the top of the map, clear of the city panel: most of its rings run off the screen.
        const base = await page.evaluate(() => {
          const s = (window as unknown as MapWindow).legatum.getState();
          return s.views![s.seat].cities.find((x) => x.owner === s.views![s.seat].me)!.pos;
        });
        const [p0, p1] = [await onPage(page, base), await onPage(page, { q: base.q + 1, r: base.r })];
        const tile = p1.x - p0.x;
        const dr = Math.round((h / 2 - 150) / (tile * 0.866));
        const dq = Math.round((w / 2 - w * 0.55) / tile - dr / 2);
        await page.evaluate((to) => (window as unknown as MapWindow).legatum.getState().jumpTo(to), { q: base.q + dq, r: base.r + dr });
        await page.waitForTimeout(2_000);
        await page.screenshot({ path: `${shots}/${name}-${w}x${h}-air-rings.png` });
      });
    });
  }
}

// Screenshots of what stands around the map (minimap, lens bar, compass) and the lenses, on both maps, for the UI
// review: LEGATUM_SHOTS=<folder>. The phone shell's Lens sheet too.
for (const [w, h, phone] of [[1000, 600, false], [1440, 900, false], [390, 844, true]] as const) {
  for (const [name, query] of [['rust', '&rustmap=webgl2'], ['ordinary', '']]) {
    test.describe(`lens shots ${name} ${w}x${h}`, () => {
      test.use({ viewport: { width: w, height: h }, ...(phone ? { hasTouch: true, isMobile: true } : {}) });
      test(`the minimap, lens bar and lenses on the ${name} map at ${w}x${h}`, async ({ page }) => {
        test.skip(!shots || (name === 'rust' && !built), 'LEGATUM_SHOTS names no folder');
        await playable(page, query);
        await page.evaluate(() => (window as unknown as MapWindow).legatum.getState().select(null));
        await page.waitForTimeout(1_500);
        await page.screenshot({ path: `${shots}/lens-${name}-${w}x${h}-default.png` });
        const chooseLens = (lens: string) => page.evaluate((lens) => {
          document.querySelector<HTMLButtonElement>('.map-lenses .lens-toggle')?.click();
          [...document.querySelectorAll<HTMLButtonElement>('.map-lenses [role="radio"]')].find((b) => b.textContent === lens)?.click();
        }, lens);
        await chooseLens('Settle');
        await page.waitForTimeout(1_500);
        await page.screenshot({ path: `${shots}/lens-${name}-${w}x${h}-settle.png` });
        await page.evaluate(() => document.querySelector<HTMLButtonElement>('.settle-recommendations button[data-settle-rank="1"]')?.click());
        await page.waitForTimeout(1_500);
        await page.screenshot({ path: `${shots}/lens-${name}-${w}x${h}-settle-site.png` });
        await page.evaluate(() => {
          document.querySelector<HTMLButtonElement>('.map-touch-card [aria-label^="Close"]')?.click();
          document.querySelector<HTMLButtonElement>('.map-lenses .lens-toggle')?.click();
          document.querySelector<HTMLButtonElement>('.map-lenses [data-overlay="yields"]')?.click();
        });
        await chooseLens('Default');
        await page.waitForTimeout(1_500);
        await page.screenshot({ path: `${shots}/lens-${name}-${w}x${h}-yields.png` });
        // A unit in hand: the selected-unit panel beside the lens bar.
        const unit = await page.evaluate(() => {
          const s = (window as unknown as MapWindow).legatum.getState();
          const v = s.views![s.seat];
          return v.units.find((u) => u.owner === v.me && u.military)?.id ?? null;
        });
        if (unit !== null) {
          await page.evaluate((id) => { const s = (window as unknown as MapWindow).legatum.getState(); s.select({ kind: 'unit', id }); }, unit);
          await page.waitForTimeout(1_200);
          await page.screenshot({ path: `${shots}/lens-${name}-${w}x${h}-unit.png` });
        }
      });
    });
  }
}
