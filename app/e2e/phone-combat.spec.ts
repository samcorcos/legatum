// The phone shell's combat (docs/design/phone-native/02-spec.md, "Attack and the forecast" and "Air wing"; issue 2112).
// With a unit selected, each enemy it could attack carries a tag on the map (the expected result as a number); tapping
// one opens the forecast strip, a short tray with both health bars and one filled Attack. An aircraft's tray lists the
// city's aircraft as rows; Strike aims on the map, with a target list for targets off screen.
import type { Page } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { test, expect } from './fixtures';
import type { GameWindow } from './tour/helpers';
import type { Hex } from '../src/types';
import { coreFixture } from '../src/test/coreFixture';
import { captureOrdersFixture } from '../src/test/captureOrdersFixture';
import { siegeFixture } from '../src/test/siegeFixture';
import { spawnUnit } from '../src/test/fixtureEngine';
import { warPromptCoreSave } from '../src/test/warPromptFixture';

// The shell's floors (02-spec.md, section 4): a unit selected leaves at least 65% of the map clear at 390 while aiming, and
// 57% at 320 (the floor phone-promotion-tray.spec.ts holds the unit tray to there).
const SIZES = [{ width: 390, height: 664, floor: 65 }, { width: 320, height: 568, floor: 57 }] as const;
const load = (name: string) => gunzipSync(readFileSync(fileURLToPath(new URL(`./saves/${name}.current.legatum.gz`, import.meta.url)))).toString('utf8');
const out = fileURLToPath(new URL('../test-results/phone-combat/', import.meta.url));

type MapWindow = GameWindow & { legatumMap: { targetTags: { hex: Hex; text: string; tone: string }[] | null; camera: { x: number; y: number; zoom: number }; redraw(): void; perf: { frames: number; drawMs: number; measureFrames: boolean; reset(): void } } };

/** A save on the phone shell, nothing selected. */
async function open(page: Page, save: string, turn: number) {
  await page.addInitScript(({ save }) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, { save: load(save) });
  await page.goto('/?client=wasm&mobile=1');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
  await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; }), { timeout: 90_000 }).toBe(turn);
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
}

/** A fixture game (a core save) on the phone shell, nothing selected. */
async function openFixture(page: Page, game: string, turn: number) {
  await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
  await page.addInitScript((game) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 1, names: ['Ada'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, game);
  await page.goto('/?client=wasm&mobile=1');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
  await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; }), { timeout: 90_000 }).toBe(turn);
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); s.set({ techOpen: false }); s.select(null); });
}

/** A colour token as the browser resolves it, to compare with a computed colour. */
const token = (page: Page, name: string) => page.evaluate((name) => {
  const probe = document.body.appendChild(document.createElement('i'));
  probe.style.color = `var(${name})`;
  const c = getComputedStyle(probe).color;
  probe.remove();
  return c;
}, name);

const snap = async (page: Page, width: number, name: string) => {
  await mkdir(out, { recursive: true });
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${out}${width}-${name}.png`, animations: 'disabled' });
};

/** Ink-filled controls that act (phone-promotion-tray.spec.ts): one per state at most. */
const filled = (page: Page) => page.locator('.m-btn.pri:visible:not(:disabled), .m-orb.pri:visible:not(:disabled), .m-next:visible:not(.quiet)').count();

/** Everything the shell floats over the map, as `mobile-shell.spec.ts` measures it: the share of the screen under none of it. */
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

/** Where a hex is on screen, and whether the map (not chrome) is under it. */
const onScreen = (page: Page, hex: Hex) => page.evaluate((hex) => {
  const p = (window as unknown as GameWindow).legatumMap.toScreen(hex), b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
  const x = p.x + b.left, y = p.y + b.top;
  return { x, y, map: x > 8 && y > 8 && x < innerWidth - 8 && y < innerHeight - 8 && !!document.elementFromPoint(x, y)?.closest('[data-game-map]') };
}, hex);

/** Put a hex at the middle of the space above the bottom surface, as a player's pan would. */
const centre = (page: Page, hex: Hex) => page.evaluate((hex) => {
  const w = window as unknown as MapWindow, b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
  const bottom = document.querySelector('.m-tray')?.getBoundingClientRect().top ?? innerHeight;
  const p = w.legatumMap.toScreen(hex);
  w.legatumMap.camera.x += (p.x - (innerWidth / 2 - b.left)) / w.legatumMap.camera.zoom;
  w.legatumMap.camera.y += (p.y - (Math.min(bottom, innerHeight) * 0.55 - b.top)) / w.legatumMap.camera.zoom;
  w.legatumMap.redraw();
}, hex);

/** Bring a hex out from under chrome (after any camera glide settles), then return where it is. */
async function reveal(page: Page, hex: Hex) {
  let at = await onScreen(page, hex);
  for (let i = 0; i < 4 && !at.map; i++) { await page.waitForTimeout(500); await centre(page, hex); await page.waitForTimeout(300); at = await onScreen(page, hex); }
  // A selection's camera glide can still be running: tap only once the hex holds still on screen.
  let last = { x: NaN, y: NaN };
  await expect.poll(async () => { at = await onScreen(page, hex); const still = Math.hypot(at.x - last.x, at.y - last.y) < 0.5; last = at; return still; }, { intervals: [150] }).toBe(true);
  return at;
}

/** No number row on a strip, and no aircraft row, is wider than its box (nothing cut at 320). */
const fits = (page: Page, selector: string) => page.locator(selector).evaluateAll((els) => els.filter((e) => e.scrollWidth > e.clientWidth + 1 || e.getBoundingClientRect().right > innerWidth).map((e) => e.textContent));

const tags = (page: Page) => page.evaluate(() => (window as unknown as MapWindow).legatumMap.targetTags);

/** Mean draw time of `n` forced redraws, in ms. */
const drawMean = (page: Page, n: number) => page.evaluate(async (n) => {
  const w = window as unknown as MapWindow, perf = w.legatumMap.perf;
  perf.reset(); perf.measureFrames = true;
  for (let i = 0; i < n; i++) { w.legatumMap.redraw(); await new Promise((r) => requestAnimationFrame(() => r(null))); }
  await new Promise((r) => requestAnimationFrame(() => r(null)));
  perf.measureFrames = false;
  return perf.frames ? perf.drawMs / perf.frames : 0;
}, n);

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`Phone combat at ${size.width}×${size.height}`, () => {
  test.use({ viewport: { width: size.width, height: size.height }, hasTouch: true, isMobile: true });

  test('A selected unit tags its targets; a tap opens the forecast strip with one filled Attack; × backs out', async ({ page }) => {
    test.setTimeout(180_000);
    // The 8.9.5 Bomber save (Athens, turn 172): at War, with Artillery and infantry facing the enemy.
    await open(page, 'p895-athens-bomber-1916', 172);
    // Own military units with an enemy at war nearby: the first whose selection draws a tag.
    const near = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      const d = (a: Hex, b: Hex) => (Math.abs(a.q - b.q) + Math.abs(a.r - b.r) + Math.abs(a.q + a.r - b.q - b.r)) / 2;
      const foes = [...v.units.filter((u) => u.military && u.owner !== v.me).map((u) => u.pos), ...v.cities.filter((c) => c.owner !== v.me).map((c) => c.pos)];
      return v.units.filter((u) => u.owner === v.me && u.military && foes.some((f) => d(f, u.pos) <= 3)).map((u) => u.id);
    });
    let unit: number | null = null;
    let drawn: NonNullable<Awaited<ReturnType<typeof tags>>> = [];
    for (const id of near.length ? near : await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]; return v.units.filter((u) => u.owner === v.me && u.military).map((u) => u.id); })) {
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), id);
      await page.waitForTimeout(150);
      const t = await tags(page);
      if (t && t.length) { unit = id; drawn = t; break; }
    }
    expect(unit, 'a unit of yours with a target in this save').not.toBeNull();
    // A unit with a perk waiting opens on its promotion tray: put the choice off for the turn.
    const promo = page.getByTestId('promo-tray-close');
    if (await promo.isVisible()) await promo.tap();
    // Tags are numbers with a mark, never prose: "−34", "−34 ✕", "Walls −12", "Stopped".
    for (const t of drawn) expect(t.text).toMatch(/^(−\d+( ✕)?|Walls −\d+|−\d+ pop|✕|Stopped)$/);
    await expect(page.getByTestId('mobile-unit-tray')).toBeVisible();
    await page.waitForTimeout(600);
    await snap(page, size.width, '1-tags');

    // Frame time is unchanged with tags drawn: they are worked out once per selection, so a frame only paints a few slips.
    // Measured against the same camera with a unit that has no target selected (its ring and reach drawn, no tags),
    // alternating, the best of three each, once the terrain around the jump is cached.
    const quiet = await page.evaluate(({ near, unit }) => { const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]; return v.units.find((u) => u.owner === v.me && u.military && !near.includes(u.id) && u.id !== unit)?.id ?? null; }, { near, unit: unit! });
    const pick = (id: number | null) => page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select(id == null ? null : { kind: 'unit', id }), id);
    await page.waitForTimeout(800);
    await drawMean(page, 10);
    const runs = { tags: [] as number[], none: [] as number[] };
    for (let i = 0; i < 3; i++) {
      await pick(quiet); await page.waitForTimeout(150);
      expect((await tags(page))?.length ?? 0).toBe(0);
      runs.none.push(await drawMean(page, 20));
      await pick(unit); await page.waitForTimeout(150);
      expect((await tags(page))?.length ?? 0).toBeGreaterThan(0);
      runs.tags.push(await drawMean(page, 20));
    }
    const withTags = Math.min(...runs.tags), without = Math.min(...runs.none);
    expect(withTags, `draw ${withTags.toFixed(2)} ms with tags against ${without.toFixed(2)} ms without`).toBeLessThanOrEqual(without * 1.25 + 2);
    if (await promo.isVisible()) await promo.tap();

    // Tap a tagged target that is on the map rather than under chrome (the nearest such; else bring the nearest out).
    let target = drawn[0].hex;
    let at = await onScreen(page, target);
    for (const t of drawn) { const p = await onScreen(page, t.hex); if (p.map) { target = t.hex; at = p; break; } }
    if (!at.map) at = await reveal(page, target);
    expect(at.map, 'the target is on the map, not under chrome').toBe(true);
    await page.touchscreen.tap(at.x, at.y);
    const strip = page.getByTestId('forecast-strip');
    await expect(strip).toBeVisible();
    await expect(page.getByTestId('mobile-unit-tray')).toHaveCount(0);
    await expect(page.locator('.map-touch-card')).toHaveCount(0);
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    // Both sides as health bars with numbers; one filled action, named for the attack.
    await expect(strip.getByTestId('strip-headline')).not.toBeEmpty();
    await expect(strip.getByTestId('strip-you-hp')).toBeVisible();
    await expect(strip.getByTestId('strip-them-hp')).toBeVisible();
    const order = strip.getByTestId('strip-order');
    await expect(order).toHaveText(/^(Attack|Ranged Attack|Bombard|Confirm)$/);
    expect(await filled(page)).toBe(1);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    expect(await fits(page, '[data-testid="forecast-strip"] .m-fhp')).toEqual([]);
    // Nothing under 12 px, every control a 44 px target.
    expect(await strip.evaluate((el) => [...el.querySelectorAll<HTMLElement>('*')].filter((e) => e.textContent?.trim() && parseFloat(getComputedStyle(e).fontSize) < 12).length)).toBe(0);
    // 44 px targets (43.99: a box can measure a hair under 44 at a fractional layout position).
    for (const b of await strip.locator('button').all()) expect((await b.boundingBox())!.height).toBeGreaterThanOrEqual(43.99);
    // A short tray: the map stays clear to the floor while aiming, and the target stays in view.
    if (size.width === 390) expect((await strip.boundingBox())!.height).toBeLessThanOrEqual(200);
    await page.waitForTimeout(600);
    expect(await clearMap(page)).toBeGreaterThanOrEqual(size.floor);
    expect((await onScreen(page, target)).map, 'the target is still in view above the strip').toBe(true);
    await snap(page, size.width, '2-forecast');

    // Why? opens the full breakdown; closing it returns to the strip.
    await strip.getByTestId('strip-why').tap();
    const why = page.getByTestId('forecast-why');
    await expect(why).toBeVisible();
    await page.waitForTimeout(500);
    // A kit sheet at the foot, clear of the top row; the desktop card inside never scrolls sideways.
    const top = (await page.locator('.m-top').boundingBox())!;
    const box = (await why.boundingBox())!;
    expect(Math.abs(box.y + box.height - size.height)).toBeLessThanOrEqual(2);
    expect(box.y).toBeGreaterThanOrEqual(top.y + top.height);
    expect(await why.locator('.m-sheet-body').evaluate((el) => {
      const right = el.getBoundingClientRect().right;
      return el.scrollWidth <= el.clientWidth + 1 && [...el.querySelectorAll('*')].every((e) => e.getBoundingClientRect().right <= right + 1);
    })).toBe(true);
    await snap(page, size.width, '3-why');
    await why.getByTestId('forecast-why-close').tap();
    await expect(why).toHaveCount(0);
    await expect(strip).toBeVisible();

    // × backs out to the unit's tray with nothing ordered.
    const before = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return (s.orders[s.seat] ?? []).length; });
    await strip.locator('.m-x').first().tap();
    await expect(strip).toHaveCount(0);
    await expect(page.getByTestId('mobile-unit-tray')).toBeVisible();
    expect(await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return (s.orders[s.seat] ?? []).length; })).toBe(before);

    // Tap again and give the order: it is queued and the strip goes.
    at = await reveal(page, target);
    await page.touchscreen.tap(at.x, at.y);
    await expect(strip).toBeVisible();
    await strip.getByTestId('strip-order').tap();
    await expect(strip).toHaveCount(0);
    await expect.poll(() => page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); return (s.orders[s.seat] ?? []).some((o) => 'unit' in o && o.unit === id); }, unit!)).toBe(true);
  });

  test('An aircraft opens the air tray; Strike aims with tags and a target list; a target opens the strike strip', async ({ page }) => {
    test.setTimeout(180_000);
    // The 8.9.5 Bomber save (Athens, turn 172): a Bomber with targets in reach.
    await open(page, 'p895-athens-bomber-1916', 172);
    const plane = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      const a = v.aircraft!.find((x) => x.owner === v.me && x.kind === 'Bomber')!;
      s.select({ kind: 'air', id: a.id }, true);
      return a.id;
    });
    const tray = page.getByTestId('air-tray');
    await expect(tray).toBeVisible();
    // The city's aircraft as rows, health as a number; no old card, no dialog.
    await expect(tray.getByTestId(`air-row-${plane}`)).toHaveAttribute('aria-pressed', 'true');
    await expect(tray.getByTestId(`air-row-${plane}`).locator('.m-num')).toHaveText(/^\d+$/);
    await expect(page.locator('.phone-sheet')).toHaveCount(0);
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    for (const b of await tray.locator('button').all()) expect((await b.boundingBox())!.height).toBeGreaterThanOrEqual(43.99);
    expect(await fits(page, '[data-testid="air-tray"] .m-plane small')).toEqual([]);
    await page.waitForTimeout(500);
    await snap(page, size.width, '4-air-tray');

    // Strike: one line while the map is the control, and the targets carry tags.
    const strike = tray.locator('.m-orb', { hasText: 'Strike' });
    await expect(strike).toBeVisible();
    await strike.tap();
    const aim = page.getByTestId('air-aim');
    await expect(aim).toBeVisible();
    await expect(aim).toContainText('Tap a target to strike');
    await expect.poll(async () => (await tags(page))?.length ?? 0).toBeGreaterThan(0);
    expect(await filled(page)).toBe(0);
    await page.waitForTimeout(500);
    expect(await clearMap(page)).toBeGreaterThanOrEqual(size.floor);
    await snap(page, size.width, '5-strike-aim');

    // List: every target in reach as a row with its result; a row at War aims at it.
    await aim.getByTestId('air-target-list').tap();
    const sheet = page.getByTestId('air-target-sheet');
    await expect(sheet).toBeVisible();
    const rows = sheet.getByTestId('air-target-row');
    expect(await rows.count()).toBeGreaterThan(0);
    // A damage tag is paper ink on red (its own kit class: the pregame pager's .m-tag is another thing).
    const listTag = sheet.locator('.m-ftag:not(.loss):not(.stopped):not(.kill)').first();
    await expect(listTag).toBeVisible();
    expect(await listTag.evaluate((el) => getComputedStyle(el).color)).toBe(await token(page, '--spend-ink'));
    await snap(page, size.width, '6-target-list');
    const war = sheet.locator('[data-testid="air-target-row"][data-relation="War"]').first();
    await expect(war).toBeVisible();
    await war.tap();
    await expect(sheet).toHaveCount(0);
    const strip = page.getByTestId('air-strike-strip');
    await expect(strip).toBeVisible();
    await expect(strip.getByTestId('strip-order')).toHaveText('Strike');
    expect(await filled(page)).toBe(1);
    expect(await fits(page, '[data-testid="air-strike-strip"] .m-fhp')).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await page.waitForTimeout(600);
    await snap(page, size.width, '7-strike-strip');

    // Strike queues the order and the tray comes back, the plane's order given.
    await strip.getByTestId('strip-order').tap();
    await expect.poll(() => page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); return (s.orders[s.seat] ?? []).some((o) => o.type === 'AirStrike' && o.plane === id); }, plane)).toBe(true);
    await expect(strip).toHaveCount(0);
    // As any order does, it moves on to the next decision; back on the Bomber, its tray offers Cancel order.
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'air', id }, true), plane);
    await expect(page.getByTestId('air-tray').locator('.m-orb', { hasText: 'Cancel order' })).toBeVisible();
    await snap(page, size.width, '8-air-ordered');
  });
  test('An aircraft with a perk waiting opens the promotion tray, never the old card; Choose takes it and the air tray returns', async ({ page }) => {
    test.setTimeout(150_000);
    // Waypost Seven (the siege fixture) with a Bomber in its hangar that has earned its first air perk (tour/air-promotions.spec.ts).
    const setup = siegeFixture({ approach: true });
    setup.fixture.players[0].techs.push('Flight', 'AirPower');
    const save = coreFixture(setup.fixture).replace(/"next_unit_id":\d+/, '"next_unit_id":910');
    await openFixture(page, save.replace(/^\{/, `{"aircraft":${JSON.stringify([{ id: 900, kind: 'Bomber', city: setup.own, hp: 100, xp: 20 }])},`), 2);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select({ kind: 'air', id: 900 }, true));
    const tray = page.getByTestId('promotion-tray');
    await expect(tray).toBeVisible();
    await expect(page.getByTestId('promotion-modal')).toHaveCount(0);
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    await expect(tray.locator('h2')).toHaveText(/^Promote \S/);
    await page.waitForTimeout(400);
    await snap(page, size.width, '9-air-promotion');
    const card = tray.locator('.m-perk-pick').first();
    const perk = (await card.getAttribute('data-testid'))!.replace('promo-choice-', '');
    await card.tap();
    expect(await filled(page)).toBe(1);
    await tray.getByTestId('promo-choose').tap();
    await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return (s.orders[s.seat] ?? []).find((o) => o.type === 'PromoteUnit') ?? null; })).toMatchObject({ unit: 900, perk });
    await expect(tray).toHaveCount(0);
    await expect(page.getByTestId('air-tray')).toBeVisible();
    await expect(page.getByTestId('promotion-modal')).toHaveCount(0);
  });

  test("An Archer in a besieged city tags the Spearmen beside it without covering the city's name", async ({ page }) => {
    test.setTimeout(150_000);
    // Waypost Seven under siege (three enemy Spearmen beside it), with an Archer of yours garrisoned in it.
    const setup = siegeFixture();
    const own = setup.fixture.cities.find((c) => c.id === setup.own)!;
    spawnUnit(setup.fixture, 0, 'Archer', own.pos, false);
    await openFixture(page, coreFixture(setup.fixture), setup.fixture.turn);
    const archer = await page.evaluate((pos) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      return v.units.find((u) => u.owner === v.me && u.kind === 'Archer' && u.pos.q === pos.q && u.pos.r === pos.r)!.id;
    }, own.pos);
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), archer);
    await expect.poll(async () => (await tags(page))?.length ?? 0).toBeGreaterThanOrEqual(3);
    await centre(page, own.pos);
    await page.waitForTimeout(600);
    await snap(page, size.width, '11-siege-tags');
  });

  test('On the turn War is declared, an Archer tapping the enemy city gets the Ranged Attack strip its tag promised', async ({ page }) => {
    test.skip(size.width !== 390, 'one size is enough for the order flow');
    test.setTimeout(150_000);
    // The Celts at Peace with the Swiss, an Archer in range of Harmonia (#2099: a surprise War opens before the shots land).
    await openFixture(page, warPromptCoreSave(false, true), 1);
    const city = { q: 19, r: 8 }; // Harmonia, fromOffset(23, 8)
    const archer = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      s.editOrders((o) => [...o, { type: 'DeclareWar', against: 1, breach: false }]);
      const u = v.units.find((u) => u.owner === v.me && u.kind === 'Archer')!;
      s.select({ kind: 'unit', id: u.id }, true);
      return u.id;
    });
    await expect.poll(async () => (await tags(page))?.find((t) => t.hex.q === city.q && t.hex.r === city.r)?.text ?? null).toMatch(/^−\d+$/);
    const tag = (await tags(page))!.find((t) => t.hex.q === city.q && t.hex.r === city.r)!;
    // The tray offers the shot, not only a charge.
    await expect(page.getByTestId('mobile-unit-tray').locator('.m-orb', { hasText: 'Ranged Attack' })).toBeVisible();
    const at = await reveal(page, city);
    expect(at.map).toBe(true);
    await page.touchscreen.tap(at.x, at.y);
    const strip = page.getByTestId('forecast-strip');
    await expect(strip).toBeVisible();
    await expect(strip.getByTestId('strip-order')).toHaveText('Ranged Attack');
    await expect(strip.getByTestId('strip-them-hp').locator('.m-neg')).toHaveText(tag.text);
    await page.waitForTimeout(300);
    await snap(page, size.width, '12-war-shot');
    await strip.getByTestId('strip-order').tap();
    const orders = () => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat]; });
    await expect.poll(async () => (await orders()).some((o) => o.type === 'RangedAttack' && o.unit === archer && o.target.q === city.q && o.target.r === city.r)).toBe(true);
    expect((await orders()).some((o) => (o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && o.unit === archer)).toBe(false);
  });

  test('A Celtic capture says the sack on the strip', async ({ page }) => {
    test.setTimeout(150_000);
    const { state, attackers } = captureOrdersFixture();
    state.players[0].faction = 'Celts';
    // Not an original capital (rules 160: those cannot burn, so the core sends no sack).
    state.cities[0].isCapital = false;
    await openFixture(page, coreFixture(state), 1);
    const target = state.cities[0].pos;
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), attackers[0]);
    await expect.poll(async () => (await tags(page))?.length ?? 0).toBeGreaterThan(0);
    const at = await reveal(page, target);
    expect(at.map).toBe(true);
    await page.touchscreen.tap(at.x, at.y);
    const strip = page.getByTestId('forecast-strip');
    await expect(strip).toBeVisible();
    await expect(strip.getByTestId('strip-headline')).toContainText('You will sack');
    await expect(strip.getByTestId('strip-line')).toHaveText(/^The city burns: \+\d+ Gold\.$/);
    // A burnt city keeps no garrison: no occupation lock is promised.
    const warn = strip.getByTestId('strip-warning');
    if (await warn.count()) await expect(warn).not.toContainText('Occupation');
    await expect(strip.getByTestId('strip-order')).toHaveText('Attack');
    expect(await filled(page)).toBe(1);
    await page.waitForTimeout(500);
    await snap(page, size.width, '10-sack');
  });
});
