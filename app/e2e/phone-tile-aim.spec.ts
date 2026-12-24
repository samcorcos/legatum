// The phone shell's tile aim and its Cities and Army list (docs/design/phone-native/02-spec.md, sections 8 and 13;
// issue 2111). Buying a tile is chosen on the map: the city steps back to one short aim tray (the instruction, the price
// line and Cancel), a tap on a priced tile previews it in that tray with its price and the one filled Buy, and a second
// tap on the tile (even a quick one, which never zooms) or Buy orders it. The map stays clear while aiming. The menu's
// Cities row opens a sheet of one row per city or unit, icons and numbers, with one quiet sort control and no
// checkboxes or select boxes; a tap on a row selects it on the map and puts the sheet away.
import type { Page, TestInfo } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { test, expect } from './fixtures';
import type { GameWindow } from './tour/helpers';
import type { PlayerView } from '../src/types';
import { setMapSeed } from './mapSeed';

// The 390 px column is the gate; 320 px may fall at most 8 points below it. Aiming keeps the aim floor (65%), well over
// the city tray's 50%.
const SIZES = [{ width: 390, height: 664, aim: 65 }, { width: 320, height: 568, aim: 57 }] as const;
const save = (name = 'p892-race-panel-t203') => gunzipSync(readFileSync(fileURLToPath(new URL(`./saves/${name}.current.legatum.gz`, import.meta.url)))).toString('utf8');

const CHROME = '.m-fl, .m-extras .stat, .m-mini, [data-testid="advisor"], .minimap-button, .map-lenses, .m-tools > .ping-row, .map-touch-card';
const clearMap = (page: Page) => page.evaluate((selector) => {
  const W = innerWidth, H = innerHeight, cell = 2, cols = Math.ceil(W / cell), rows = Math.ceil(H / cell);
  const covered = new Uint8Array(cols * rows);
  for (const el of document.querySelectorAll<HTMLElement>(selector)) {
    const style = getComputedStyle(el);
    if (style.display === 'none' || style.visibility === 'hidden') continue;
    const r = el.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) continue;
    for (let y = Math.max(0, Math.floor(r.top / cell)); y < Math.min(rows, Math.ceil(r.bottom / cell)); y++)
      for (let x = Math.max(0, Math.floor(r.left / cell)); x < Math.min(cols, Math.ceil(r.right / cell)); x++) covered[y * cols + x] = 1;
  }
  return 100 - (covered.reduce((n, c) => n + c, 0) * 100) / covered.length;
}, CHROME);

const filled = (page: Page) => page.locator('.m-btn.pri:visible:not(:disabled), .m-orb.pri:visible:not(:disabled), .m-next:visible:not(.quiet)').count();

const untracked = (page: Page, selector: string) => page.evaluate((selector) => {
  const root = document.querySelector(selector)!;
  return [root, ...root.querySelectorAll('*')].filter((el) => {
    const cs = getComputedStyle(el);
    return cs.textTransform === 'uppercase' || (parseFloat(cs.letterSpacing) || 0) > 0.5;
  }).map((el) => el.textContent?.slice(0, 30));
}, selector);

/** Nothing inside runs past the screen's edge or scrolls sideways; no text under 12 px. */
const fits = (page: Page, selector: string) => page.evaluate((selector) => {
  const root = document.querySelector(selector)!;
  return [root, ...root.querySelectorAll<HTMLElement>('*')].flatMap((el) => {
    const cs = getComputedStyle(el), r = el.getBoundingClientRect();
    if (!r.width || el.closest('.m-sr, .sr-only')) return [];
    const out: string[] = [];
    if ((/(auto|scroll)/.test(cs.overflowX) && el.scrollWidth > el.clientWidth + 1) || r.right > innerWidth + 1 || r.left < -1) out.push(`${el.className || el.tagName} runs sideways`);
    if (el.childNodes.length && [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim()) && parseFloat(cs.fontSize) < 12) out.push(`${el.className || el.tagName} text ${cs.fontSize}`);
    return out;
  }).concat(document.documentElement.scrollWidth > innerWidth ? ['document'] : []);
}, selector);

/** A control's centre is on screen and not covered by anything else. */
const uncovered = (page: Page, testid: string) => page.evaluate((testid) => {
  const el = document.querySelector(`[data-testid="${testid}"]`);
  const r = el?.getBoundingClientRect();
  return !!el && !!r && r.width > 0 && el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
}, testid);

async function openLate(page: Page, name = 'p892-race-panel-t203', turn = '203') {
  await page.addInitScript((save) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, save(name));
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
  // A save whose unit waits on a perk opens with its promotion tray in place of the turn medallion: read the turn from the game.
  await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return String(s.views?.[s.seat]?.turn ?? ''); }), { timeout: 90_000 }).toBe(turn);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

const shot = (page: Page, info: TestInfo, size: { width: number }, name: string) => page.screenshot({ path: info.outputPath(`${size.width}-${name}.png`) });

/** An own city that can buy a tile now, with the tiles it could buy. */
const buyingCity = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
  const city = v.cities.filter((c) => c.owner === v.me && c.detail && !c.detail.buy_tile_blocker)
    .sort((a, b) => b.detail!.buyable_tiles.length - a.detail!.buyable_tiles.length)[0]!;
  return city.id;
});

/** A tile the city can afford whose centre is open map (nothing over it), with its point on screen. */
const openTile = (page: Page, id: number, skip: { q: number; r: number }[] = []) => page.evaluate(({ id, skip }) => {
  const w = window as unknown as GameWindow, s = w.legatum.getState(), v = s.views![s.seat];
  const city = v.cities.find((c) => c.id === id)!;
  const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
  for (const t of city.detail!.buyable_tiles.filter((t) => t.price <= v.economy.gold)) {
    if (skip.some((h) => h.q === t.tile.q && h.r === t.tile.r)) continue;
    const p = w.legatumMap.toScreen(t.tile), x = Math.round(p.x + b.left), y = Math.round(p.y + b.top);
    if (x > 20 && y > 120 && x < innerWidth - 20 && y < innerHeight - 20 && document.elementFromPoint(x, y)?.closest('[data-game-map]')) return { tile: t.tile, price: t.price, x, y };
  }
  return null;
}, { id, skip });

/** The map's confirm mark as last drawn (`legatumMap.place.mark`), and whether the hover wash is off. */
const markState = (page: Page) => page.evaluate(() => {
  const p = (window as unknown as { legatumMap: { place: { hover: unknown; mark?: { tile: { q: number; r: number }; ok: boolean } | null } | null } }).legatumMap.place;
  return { mark: p?.mark ?? null, hover: p?.hover ?? null };
});

/** Overlap of two boxes, in px² (0 when apart). */
const overlap = (a: { x: number; y: number; width: number; height: number }, b: { x: number; y: number; width: number; height: number }) =>
  Math.max(0, Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x)) * Math.max(0, Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y));

const placeState = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState();
  return { place: s.place, buys: (s.orders[s.seat] ?? []).filter((o) => o.type === 'BuyTile'), zoom: (window as unknown as { legatumMap: { camera: { zoom: number } } }).legatumMap.camera.zoom };
});

async function startBuying(page: Page, id: number) {
  await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), id);
  await page.getByTestId('city-tray-page').tap();
  const row = page.getByTestId('city-page').getByTestId('city-buy-tile').locator('button');
  await row.scrollIntoViewIfNeeded();
  await expect(row).toBeEnabled();
  await row.tap();
  await expect(page.getByTestId('city-placement')).toBeVisible();
  // The map glides to the city; wait for it to stand still.
  await page.waitForTimeout(500);
}

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`Tile aim and the Cities list at ${size.width}×${size.height}`, () => {
  test.use({ viewport: { width: size.width, height: size.height }, hasTouch: true, isMobile: true });

  test('buying a tile is aimed on the map: a tap previews it in a short tray, a second tap or Buy orders it', async ({ page }, info) => {
    test.setTimeout(180_000);
    await openLate(page);
    const id = await buyingCity(page);
    await startBuying(page, id);
    const tray = page.getByTestId('city-placement');
    // Before a tap: what to tap, the city page's price line, and Cancel; nothing filled, the map clear.
    await expect(tray.getByTestId('aim-title')).toHaveText('Tap a priced tile');
    await expect(tray.getByTestId('aim-sub')).toHaveText(/^From [\d,]+ Gold \(you have [\d,]+\)$/);
    await expect(tray.getByTestId('city-placement-cancel')).toHaveText('Cancel');
    expect(await filled(page)).toBe(0);
    await expect(page.getByTestId('city-tray')).toHaveCount(0);
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    await expect.poll(() => clearMap(page), { message: 'clear map while aiming' }).toBeGreaterThanOrEqual(size.aim);
    expect(await untracked(page, '[data-testid="city-placement"]')).toEqual([]);
    expect(await fits(page, '[data-testid="city-placement"]')).toEqual([]);
    const lit = await page.evaluate(() => (window as unknown as { legatumMap: { place: { prices?: unknown[] } | null } }).legatumMap.place?.prices?.length ?? 0);
    expect(lit, 'the map prices the tiles').toBeGreaterThan(0);
    await shot(page, info, size, 'aim-open');

    // One tap previews: the tray names the tile and its price, and Buy is the one filled button. Nothing is ordered yet.
    const tile = await openTile(page, id);
    expect(tile, 'an affordable tile in open map').not.toBeNull();
    await page.touchscreen.tap(tile!.x, tile!.y);
    await expect(tray.getByTestId('aim-title')).toHaveText(/^Buy .+, \d tiles? [NSEW]{1,2}/);
    await expect(tray.getByTestId('aim-price')).toHaveText(tile!.price.toLocaleString('en-US'));
    await expect(tray.getByTestId('aim-sub')).toHaveText(/tap the tile again to buy$/);
    await expect(tray.getByTestId('aim-confirm')).toHaveText('Buy');
    expect(await filled(page)).toBe(1);
    const previewed = await placeState(page);
    expect(previewed.place?.preview).toEqual(tile!.tile);
    expect(previewed.buys).toEqual([]);
    // The map wears the confirm mark on that tile (not the hover wash).
    await expect.poll(() => markState(page)).toEqual({ mark: { tile: tile!.tile, ok: true }, hover: null });
    await expect.poll(() => clearMap(page), { message: 'clear map with a tile previewed' }).toBeGreaterThanOrEqual(size.aim);
    expect(await fits(page, '[data-testid="city-placement"]')).toEqual([]);
    expect(await uncovered(page, 'aim-confirm')).toBe(true);
    await shot(page, info, size, 'aim-preview');

    // Tapping it again at once buys it: a quick second tap is the confirmation, never a zoom.
    await page.touchscreen.tap(tile!.x, tile!.y);
    await expect(tray).toHaveCount(0);
    const bought = await placeState(page);
    expect(bought.place).toBeNull();
    expect(bought.buys).toEqual([{ type: 'BuyTile', city: id, tile: tile!.tile }]);
    expect(bought.zoom).toBe(previewed.zoom);
    await expect(page.getByTestId('city-tray')).toBeVisible();

    // Cancel that from the city page, aim again, and Buy confirms the previewed tile.
    await page.getByTestId('city-tray-page').tap();
    const queuedRow = page.getByTestId('city-page').getByTestId('city-buy-tile').locator('button');
    await queuedRow.scrollIntoViewIfNeeded();
    await expect(queuedRow).toContainText('Buying');
    await queuedRow.tap();
    await page.getByTestId('city-page-close').tap();
    await startBuying(page, id);
    const again = await openTile(page, id, [tile!.tile]) ?? await openTile(page, id);
    await page.touchscreen.tap(again!.x, again!.y);
    await expect(tray.getByTestId('aim-confirm')).toBeEnabled();
    await tray.getByTestId('aim-confirm').tap();
    await expect(tray).toHaveCount(0);
    expect((await placeState(page)).buys).toEqual([{ type: 'BuyTile', city: id, tile: again!.tile }]);

    // Cancel puts the aim away and the city's tray comes back; nothing is ordered.
    await page.getByTestId('city-tray-page').tap();
    const row = page.getByTestId('city-page').getByTestId('city-buy-tile').locator('button');
    await row.scrollIntoViewIfNeeded();
    await row.tap();
    await page.getByTestId('city-page-close').tap();
    await startBuying(page, id);
    await tray.getByTestId('city-placement-cancel').tap();
    await expect(tray).toHaveCount(0);
    await expect(page.getByTestId('city-tray')).toBeVisible();
    expect((await placeState(page)).buys).toEqual([]);
  });

  test('a wonder site is aimed the same way when a city can build one', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openLate(page);
    const site = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      for (const c of v.cities.filter((c) => c.owner === v.me && c.detail)) {
        const o = c.detail!.options.find((o) => o.item.kind === 'Wonder');
        if (o && o.item.kind === 'Wonder') return { city: c.id, building: o.item.building };
      }
      return null;
    });
    test.skip(!site, 'no city in this save has a wonder site to place');
    await page.evaluate(({ city, building }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.select({ kind: 'city', id: city }, true);
      s.set({ place: { city, building, intent: 'queue', pick: null, preview: null } });
    }, site!);
    const tray = page.getByTestId('city-placement');
    await expect(tray.getByTestId('aim-title')).toHaveText(/^Tap a marked tile for /);
    await expect(tray.getByTestId('aim-sub')).toHaveText(/^Queue in .+ · \d+ tiles? to choose from$/);
    expect(await filled(page)).toBe(0);
    await page.waitForTimeout(500);
    const at = await page.evaluate(({ city, building }) => {
      const w = window as unknown as GameWindow, s = w.legatum.getState(), v = s.views![s.seat];
      const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
      for (const o of v.cities.find((c) => c.id === city)!.detail!.options) {
        if (o.item.kind !== 'Wonder' || o.item.building !== building) continue;
        const p = w.legatumMap.toScreen(o.item.tile), x = Math.round(p.x + b.left), y = Math.round(p.y + b.top);
        if (x > 20 && y > 120 && x < innerWidth - 20 && y < innerHeight - 20 && document.elementFromPoint(x, y)?.closest('[data-game-map]')) return { x, y, tile: o.item.tile };
      }
      return null;
    }, site!);
    test.skip(!at, 'no wonder site in open map');
    await page.touchscreen.tap(at!.x, at!.y);
    await expect(tray.getByTestId('aim-sub')).toHaveText(/^Gives up .+ · tap the tile again to queue$/);
    await expect(tray.getByTestId('aim-confirm')).toHaveText('Queue');
    expect(await filled(page)).toBe(1);
    await expect.poll(() => clearMap(page)).toBeGreaterThanOrEqual(size.aim);
    const previewed = await placeState(page);
    await expect.poll(() => markState(page)).toEqual({ mark: { tile: at!.tile, ok: true }, hover: null });
    await shot(page, info, size, 'wonder-preview');
    // A quick second tap on the site queues the wonder there, and never zooms.
    await page.touchscreen.tap(at!.x, at!.y);
    await expect(tray).toHaveCount(0);
    const queued = await page.evaluate(({ city, building }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return (s.orders[s.seat] ?? []).flatMap((o) => o.type === 'SetProductionQueue' && o.city === city ? o.queue : o.type === 'SetProduction' && o.city === city ? [o.item] : [])
        .flatMap((i) => i && i.kind === 'Wonder' && i.building === building ? [i.tile] : []);
    }, site!);
    expect(queued).toContainEqual(at!.tile);
    expect((await placeState(page)).zoom).toBe(previewed.zoom);
  });

  test('a tile the treasury cannot pay is previewed too: the mark without its tick, the shortfall, Buy off', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openLate(page);
    const id = await buyingCity(page);
    await startBuying(page, id);
    const tile = await openTile(page, id);
    expect(tile, 'a tile in open map').not.toBeNull();
    // Spend the treasury down in the seat's view (as the advisor tour does): now no tile is affordable.
    await page.evaluate((price) => {
      const g = (window as unknown as GameWindow).legatum, s = g.getState(), v = structuredClone(s.views![s.seat]);
      v.economy = { ...v.economy, gold: price - 10 };
      g.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
    }, tile!.price);
    const tray = page.getByTestId('city-placement');
    await page.touchscreen.tap(tile!.x, tile!.y);
    await expect(tray.getByTestId('aim-sub')).toHaveText('You need 10 more Gold');
    await expect(tray.getByTestId('aim-confirm')).toBeDisabled();
    expect(await filled(page)).toBe(0);
    await expect.poll(() => markState(page)).toEqual({ mark: { tile: tile!.tile, ok: false }, hover: null });
    await shot(page, info, size, 'aim-short');
    // A second tap orders nothing.
    await page.touchscreen.tap(tile!.x, tile!.y);
    expect((await placeState(page)).buys).toEqual([]);
  });

  test('with the advisor on, its card keeps clear of the aim tray and the ringed tile, then rings Buy', async ({ page }, info) => {
    test.setTimeout(180_000);
    const known = { enabled: true, seen: ['welcome', 'report', 'howToWin'], practice: { move: 3, fortify: 3, skip: 3, explore: 3, endTurn: 3, closeResearch: 3 } };
    await page.addInitScript((k) => { if (!sessionStorage.getItem('seeded')) { localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify(k)); sessionStorage.setItem('seeded', '1'); } }, known);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^(Single Player|New game)/ }).tap();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Start game/ }).tap();
    await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
    await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 60_000 });
    const id = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]; return v.cities.find((c) => c.owner === v.me)!.id; });
    await page.evaluate((id) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.select({ kind: 'city', id }, true);
      s.set({ place: { city: id, building: null, intent: 'tile', pick: null, preview: null } });
    }, id);
    await expect(page.getByTestId('city-placement')).toBeVisible();
    await page.waitForTimeout(900); // the map's reveal glide settles first
    // Put Iron on a buyable tile in open map, above the tray, and leave the empire short of it (advisorTips.test.ts's
    // way): the advisor's Buy the Iron tile lesson guides the placement.
    const tray = await page.getByTestId('city-placement').boundingBox();
    const iron = await page.evaluate(({ id, floor }) => {
      const w = window as unknown as GameWindow, g = w.legatum, s = g.getState(), v: PlayerView = structuredClone(s.views![s.seat]);
      const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
      const city = v.cities.find((c) => c.id === id)!;
      v.turn = 30;
      v.economy = { ...v.economy, gold: 400 };
      for (const t of city.detail!.buyable_tiles) {
        const p = w.legatumMap.toScreen(t.tile), x = Math.round(p.x + b.left), y = Math.round(p.y + b.top);
        if (!(x > 40 && y > 160 && x < innerWidth - 40 && y < floor - 40 && document.elementFromPoint(x, y)?.closest('[data-game-map]'))) continue;
        const r = t.tile.r, idx = r * v.width + (t.tile.q + Math.floor(r / 2));
        v.tiles[idx] = { ...v.tiles[idx]!, resource: 'Iron' };
        v.supply = [{ resource: 'Iron', revealed_by: 'BronzeWorking', revealed: true, supplied: { total: 0, parts: [] }, used: { total: 0, parts: [] }, spare: 0 } as unknown as NonNullable<PlayerView['supply']>[number]];
        city.detail = { ...city.detail!, buyable_tiles: [t] };
        g.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
        return { tile: t.tile, x, y };
      }
      return null;
    }, { id, floor: tray!.y });
    expect(iron, 'a buyable tile in open map').not.toBeNull();
    const card = page.locator('[data-testid="advisor"][data-advisor-id="tip:resource:Iron"]');
    const ring = page.getByTestId('advisor-ring');
    await expect(card).toBeVisible();
    await expect(card).toContainText('the Iron tile');
    await expect(ring).toBeVisible();
    const clear = async (what: string) => {
      const c = (await card.boundingBox())!;
      const box = async (l: ReturnType<Page['locator']>) => (await l.count()) ? l.first().boundingBox() : null;
      for (const [name, b] of [['aim-confirm', await box(page.getByTestId('aim-confirm'))],
        ['city-placement-cancel', await box(page.getByTestId('city-placement-cancel'))], ['the ring', await box(ring)]] as const) {
        if (b) expect(overlap(c, b), `${what}: the advisor card over ${name}`).toBe(0);
      }
    };
    await clear('before a tap');
    await shot(page, info, size, 'advisor-aim');
    // The advised tile previewed: the lesson's last step is the tray's Buy, and the ring moves to it.
    await page.touchscreen.tap(iron!.x, iron!.y);
    await expect(page.getByTestId('aim-confirm')).toBeEnabled();
    // gate-allow: the touch Buy step is still 'Tap Buy.' at runtime; the source now builds it from click(touch).
    await expect(card).toContainText('Tap Buy.');
    await expect.poll(async () => { const r = await ring.boundingBox(), b = await page.getByTestId('aim-confirm').boundingBox(); return !!r && !!b && overlap(r, b) > 0; }).toBe(true);
    await clear('with the tile previewed');
    await shot(page, info, size, 'advisor-aim-buy');
  });

  test('the menu Cities row opens a list of cities and units: rows of icons and numbers, one quiet sort, a tap selects', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openLate(page);
    await page.getByTestId('menu-medallion').tap();
    await page.getByTestId('menu-cities').tap();
    const list = page.getByTestId('empire-list');
    await expect(list).toBeVisible();
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'list');
    // Not the desktop table: no dialog, no checkboxes or select boxes, no tracked capitals, nothing sideways.
    await expect(page.getByTestId('cities-overview')).toHaveCount(0);
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    await expect(list.locator('input, select, table')).toHaveCount(0);
    expect(await untracked(page, '[data-testid="empire-list"]')).toEqual([]);
    expect(await fits(page, '[data-testid="empire-list"]')).toEqual([]);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    const own = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]; return v.cities.filter((c) => c.owner === v.me).length; });
    const rows = list.getByTestId('list-city');
    await expect(rows).toHaveCount(own);
    // Each city is one row: two lines, its numbers as icons.
    for (const h of await rows.evaluateAll((els) => els.map((e) => e.getBoundingClientRect().height))) expect(h).toBeLessThanOrEqual(64);
    await expect(rows.first().locator('[data-fig]')).toHaveCount(await rows.first().locator('[data-fig]').count());
    expect(await rows.first().locator('[data-fig]').count()).toBeGreaterThanOrEqual(5);
    const box = await list.boundingBox();
    expect(box!.height).toBeLessThanOrEqual(size.height * 0.88 + 1);
    await shot(page, info, size, 'cities');

    // The one sort control steps to the next order, and the list follows it.
    const sort = list.getByTestId('list-sort');
    await expect(sort).toHaveText('Production');
    const prod = await rows.evaluateAll((els) => els.map((e) => Number(e.querySelector('[data-fig="production"]')!.textContent!.replace(/\D/g, ''))));
    expect(prod).toEqual([...prod].sort((a, b) => b - a));
    await sort.tap();
    await expect(sort).toHaveText('Population');
    const pop = await rows.evaluateAll((els) => els.map((e) => Number(e.querySelector('[data-fig="population"]')!.textContent!.replace(/\D/g, ''))));
    expect(pop).toEqual([...pop].sort((a, b) => b - a));

    // The bar counts exactly the rows drawn red ("2 need you"), and Needs you puts those rows first.
    const red = await rows.evaluateAll((els) => els.map((e) => !!e.querySelector('.m-ldoing.m-neg')));
    const needing = red.filter(Boolean).length;
    await expect(list.getByTestId('list-count')).toHaveText(needing ? `${needing} need${needing === 1 ? 's' : ''} you` : '');
    for (let i = 0; i < 8 && (await sort.textContent()) !== 'Needs you'; i++) await sort.tap();
    await expect(sort).toHaveText('Needs you');
    const firstRed = await rows.evaluateAll((els) => els.map((e) => !!e.querySelector('.m-ldoing.m-neg')));
    expect(firstRed).toEqual([...firstRed].sort((a, b) => Number(b) - Number(a)));
    await shot(page, info, size, 'cities-needs-you');

    // Army: the same kind of list; a tap selects the unit and puts the list away.
    await list.getByTestId('list-tab-army').tap();
    await expect(list).toHaveAttribute('data-tab', 'army');
    const units = list.getByTestId('list-unit');
    expect(await units.count()).toBeGreaterThan(0);
    expect(await fits(page, '[data-testid="empire-list"]')).toEqual([]);
    await shot(page, info, size, 'army');
    const first = units.first();
    const unitId = Number(await first.getAttribute('data-unit'));
    const air = (await first.getAttribute('data-air')) !== null;
    await first.tap();
    await expect(list).toHaveCount(0);
    const sel = await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection);
    expect(sel).toEqual({ kind: air ? 'air' : 'unit', id: unitId });

    // A city row selects the city: its tray is the bottom surface.
    await page.getByTestId('menu-medallion').tap();
    await page.getByTestId('menu-cities').tap();
    await expect(list).toHaveAttribute('data-tab', 'cities');
    const cityRow = list.getByTestId('list-city').nth(1);
    const cityId = Number(await cityRow.getAttribute('data-city'));
    await cityRow.tap();
    await expect(list).toHaveCount(0);
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'city');
    expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection)).toEqual({ kind: 'city', id: cityId });

    // × and Escape put it away.
    await page.getByTestId('menu-medallion').tap();
    await page.getByTestId('menu-cities').tap();
    await list.getByTestId('list-close').tap();
    await expect(list).toHaveCount(0);
    await page.getByTestId('menu-medallion').tap();
    await page.getByTestId('menu-cities').tap();
    await page.keyboard.press('Escape');
    await expect(list).toHaveCount(0);
  });

  test('a larger army lists its aircraft too, each a row of picture, name, health and what it is doing', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openLate(page, 'p892-fighter-t204-1432', '207');
    await page.getByTestId('menu-medallion').tap();
    await page.getByTestId('menu-cities').tap();
    const list = page.getByTestId('empire-list');
    await list.getByTestId('list-tab-army').tap();
    const units = list.getByTestId('list-unit');
    const mine = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]; return v.units.filter((u) => u.owner === v.me).length + (v.aircraft ?? []).filter((a) => a.owner === v.me).length; });
    await expect(units).toHaveCount(mine);
    expect(await list.locator('[data-testid="list-unit"][data-air]').count()).toBeGreaterThan(0);
    for (const h of await units.evaluateAll((els) => els.map((e) => e.getBoundingClientRect().height))) expect(h).toBeLessThanOrEqual(64);
    expect(await fits(page, '[data-testid="empire-list"]')).toEqual([]);
    expect(await untracked(page, '[data-testid="empire-list"]')).toEqual([]);
    const sort = list.getByTestId('list-sort');
    await expect(sort).toHaveText('Needs you');
    await sort.tap();
    await expect(sort).toHaveText('Health');
    const hp = await units.evaluateAll((els) => els.map((e) => Number(e.querySelector('.m-lhp')!.textContent!.replace(/\D/g, ''))));
    expect(hp).toEqual([...hp].sort((a, b) => a - b));
    await shot(page, info, size, 'army-large');
    await list.getByTestId('list-tab-cities').tap();
    await shot(page, info, size, 'cities-large');
  });
});
