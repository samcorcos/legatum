// The Rust map (crates/render in WebAssembly) behind ?rustmap=1, on the hosted build under its real security headers.
//   scripts/build-wasm.sh && scripts/build-rustmap.sh && scripts/build-web.sh --skip-wasm
//   cd app && npm run e2e:hosted -- rustmap
// Without the package (scripts/build-rustmap.sh) only the first test applies. That the flag costs nobody else a download
// is checked in e2e/turn-flow.spec.ts. WebGPU needs a real graphics card (LEGATUM_WEBGPU=1 also runs the map on it, on a Mac).
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { clearOverlays } from './clearOverlays';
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

const webgpu = process.env.LEGATUM_WEBGPU === '1';
test.use({ viewport: { width: 1000, height: 600 }, ...(webgpu ? { launchOptions: { args: ['--enable-gpu', '--use-angle=metal', '--enable-unsafe-webgpu'] } } : {}) });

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
    // A pan by the pointer: the land under it moves with it.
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
