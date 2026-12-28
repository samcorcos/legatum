// Bombardment (rules 141): a city at 0 health with nobody inside loses 1 population to each ranged hit,
// and the last hit destroys it; an empty barbarian camp can be shot for no Gold. Checks the quiet banner
// notches, the forecast card, the city card line and the turn report on the real WASM core.
// BOMBARD_SHOTS=<dir> picks where the screenshots go.
import type { Page } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { tileIndex } from '../src/hex';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { bombardFixture } from '../src/test/bombardFixture';
import { createState, idxOf, makeStandardSetup, refreshVision, spawnUnit } from '../src/test/fixtureEngine';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number }; camera: { x: number; y: number; zoom: number }; redraw(): void } };
const fx = bombardFixture();
const shots = process.env.BOMBARD_SHOTS ? path.resolve(process.env.BOMBARD_SHOTS) : path.resolve('../.progress/art/bombard');

async function point(page: Page, hex: Hex) {
  const at = () => page.evaluate((h) => {
    const p = (window as unknown as GameWindow).legatumMap.toScreen(h);
    const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    return { x: Math.round(p.x + b.left), y: Math.round(p.y + b.top) };
  }, hex);
  let last = await at();
  await expect.poll(async () => { const now = await at(); const still = now.x === last.x && now.y === last.y; last = now; return still; }).toBe(true);
  return last;
}

test.describe('desktop bombardment', () => {
test.beforeEach(async ({ page }) => {
  await openGame(page, coreFixture(fx.fixture), { turn: 2, names: ['Explorer'] });
  await mkdir(shots, { recursive: true });
});

async function aim(page: Page, id: number) {
  await page.evaluate((u) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id: u }, true), id);
  await page.keyboard.press('r');
}

async function hoverUntil(page: Page, hex: Hex, testId: string) {
  await expect.poll(async () => {
    const at = await point(page, hex);
    await page.mouse.move(at.x + 3, at.y + 3);
    await page.mouse.move(at.x, at.y, { steps: 3 });
    return page.getByTestId(testId).isVisible();
  }, { intervals: [500, 1000, 1000, 2000] }).toBe(true);
}

for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  test(`the forecast says a shot kills population, and the last hit destroys the city, at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await aim(page, fx.archer);
    await hoverUntil(page, fx.openPos, 'forecast-bombard');
    await expect(page.getByTestId('forecast-headline')).toHaveText('Kills 1 population');
    await expect(page.getByTestId('forecast-bombard')).toContainText('3 population; it will have 2');
    await page.screenshot({ path: path.join(shots, `forecast-kills-${width}.png`) });

    await aim(page, fx.lastArcher);
    await hoverUntil(page, fx.lastPos, 'forecast-bombard');
    await expect(page.getByTestId('forecast-headline')).toHaveText(/^Destroys /);
    await page.screenshot({ path: path.join(shots, `forecast-destroys-${width}.png`) });

    await aim(page, fx.campArcher);
    await hoverUntil(page, fx.campAt, 'forecast-bombard');
    await expect(page.getByTestId('forecast-headline')).toHaveText('Destroys the camp');
    await expect(page.getByTestId('forecast-bombard')).toContainText('No Gold');
    await page.screenshot({ path: path.join(shots, `forecast-camp-${width}.png`) });
  });

  test(`a right-click sends an Archer into an empty camp, and Ranged Attack shoots it, at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); s.set({ techOpen: false }); s.select({ kind: 'unit', id }, true); }, fx.campArcher);
    const ordered = () => page.evaluate((id) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return s.orders[s.seat].filter((o) => 'unit' in o && o.unit === id).map((o) => o.type);
    }, fx.campArcher);
    await expect.poll(async () => {
      const p = await point(page, fx.campAt);
      await page.mouse.move(p.x + 3, p.y + 3);
      await page.mouse.move(p.x, p.y, { steps: 3 });
      return page.locator('.tilecard').filter({ hasText: /barbarian camp/i }).isVisible();
    }, { intervals: [500, 1000, 1000, 2000] }).toBe(true);
    await expect(page.getByTestId('forecast-bombard')).toHaveCount(0);
    await expect(page.getByTestId('camp-prize')).toHaveText(/^Nobody guards it\. Move a military unit in for 50\s*Gold\.$/);
    await page.screenshot({ path: path.join(shots, `camp-walk-in-${width}.png`) });
    const at = await point(page, fx.campAt);
    await page.mouse.click(at.x, at.y, { button: 'right' });
    await expect.poll(ordered).toEqual(['MoveUnit']);
    await aim(page, fx.campArcher);
    const again = await point(page, fx.campAt);
    await page.mouse.click(again.x, again.y, { button: 'right' });
    await expect.poll(ordered).toEqual(['RangedAttack']);
  });

  test(`your own exposed city says so on its card, and a shot costs a rival city 1 population, at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await page.evaluate((h) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      s.select({ kind: 'city', id: v.cities.find((c) => c.pos.q === h.q && c.pos.r === h.r)!.id }, true);
    }, fx.ownPos);
    await expect(page.getByTestId('city-exposed')).toContainText('Undefended');
    // An idle city scrolls to its build list on open, but never hides this line under the sticky head.
    await expect.poll(() => page.evaluate(() => document.querySelector('[data-testid="city-exposed"]')!.getBoundingClientRect().top
      - document.querySelector('.cp-head')!.getBoundingClientRect().bottom)).toBeGreaterThanOrEqual(0);
    await page.screenshot({ path: path.join(shots, `city-exposed-${width}.png`) });

    await page.keyboard.press('Escape');
    await page.evaluate(({ archer, target, lastArcher, last }) => {
      (window as unknown as GameWindow).legatum.getState().editOrders((o) => [...o,
        { type: 'RangedAttack', unit: archer, target }, { type: 'RangedAttack', unit: lastArcher, target: last }]);
    }, { archer: fx.archer, target: fx.openPos, lastArcher: fx.lastArcher, last: fx.lastPos });
    await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); s.set({ selection: null }); s.toggleReady(); });
    await expect(page.getByTestId('turn-number')).toHaveText('3', { timeout: 30_000 });
    await page.screenshot({ path: path.join(shots, `report-${width}.png`) });
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ reportOpen: false }));
    const pop = await page.evaluate((h) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      return v.cities.find((c) => c.pos.q === h.q && c.pos.r === h.r)?.population;
    }, fx.openPos);
    expect(pop).toBe(2);
    const gone = await page.evaluate((h) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      return !v.cities.some((c) => c.pos.q === h.q && c.pos.r === h.r);
    }, fx.lastPos);
    expect(gone).toBe(true);
    // Its land goes with it: no border is left behind for a city that no longer exists.
    const owner = await page.evaluate((i) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      return v.tiles[i].owner;
    }, tileIndex(fx.lastPos, fx.fixture.width, fx.fixture.height));
    expect(owner).toBeNull();
    await page.waitForTimeout(6000);
    await page.screenshot({ path: path.join(shots, `after-replay-${width}.png`) });
    await page.screenshot({ path: path.join(shots, `after-turn-${width}.png`) });
  });
}
});

test.describe('phone bombardment', () => {
  test.use({ viewport: { width: 390, height: 664 }, hasTouch: true, isMobile: true });

  async function startPhone(page: Page) {
    await openGame(page, coreFixture(fx.fixture), { turn: 2, names: ['Explorer'], phone: true });
    await expect(page.locator('[data-game-map]')).toBeVisible();
    await mkdir(shots, { recursive: true });
  }

  const centre = (page: Page, hex: Hex) => page.evaluate((hex) => {
    const w = window as unknown as GameWindow, b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    const bottom = document.querySelector('.m-tray')?.getBoundingClientRect().top ?? innerHeight;
    const p = w.legatumMap.toScreen(hex);
    w.legatumMap.camera.x += (p.x - (innerWidth / 2 - b.left)) / w.legatumMap.camera.zoom;
    w.legatumMap.camera.y += (p.y - (Math.min(bottom, innerHeight) * 0.45 - b.top)) / w.legatumMap.camera.zoom;
    w.legatumMap.redraw();
    const q = w.legatumMap.toScreen(hex);
    return { x: q.x + b.left, y: q.y + b.top };
  }, hex);

  test('an Archer tapping an empty fallen city gets a strip that says it kills 1 population', async ({ page }) => {
    await startPhone(page);
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), fx.archer);
    await expect(page.getByTestId('mobile-unit-tray')).toBeVisible();
    await page.waitForTimeout(900);
    const at = await centre(page, fx.openPos);
    await page.touchscreen.tap(at.x, at.y);
    const strip = page.getByTestId('forecast-strip');
    await expect(strip).toBeVisible();
    await expect(strip).toContainText('Kills 1 population');
    await page.screenshot({ path: path.join(shots, 'phone-forecast.png') });
  });

  test('an Archer tapping an empty camp gets a route in, and a second tap orders it', async ({ page }) => {
    await startPhone(page);
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), fx.campArcher);
    await expect(page.getByTestId('mobile-unit-tray')).toBeVisible();
    await page.waitForTimeout(900);
    const at = await centre(page, fx.campAt);
    await page.touchscreen.tap(at.x, at.y);
    await page.waitForTimeout(600);
    await expect(page.getByTestId('forecast-strip')).toHaveCount(0);
    await expect(page.locator('.map-touch-head b')).toHaveText('Move into the Barbarian camp');
    await expect(page.getByTestId('camp-clear-note')).toHaveText(/^Clears the camp for 50\s*Gold\.$/);
    await page.screenshot({ path: path.join(shots, 'phone-camp-walk-in.png') });
    const again = await page.evaluate((hex) => {
      const p = (window as unknown as GameWindow).legatumMap.toScreen(hex), b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
      return { x: p.x + b.left, y: p.y + b.top };
    }, fx.campAt);
    await page.touchscreen.tap(again.x, again.y);
    await expect.poll(() => page.evaluate((id) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return s.orders[s.seat].filter((o) => 'unit' in o && o.unit === id).map((o) => o.type);
    }, fx.campArcher)).toEqual(['MoveUnit']);
  });

  test('your own exposed city says so on its page', async ({ page }) => {
    await startPhone(page);
    await page.evaluate((h) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      s.select({ kind: 'city', id: v.cities.find((c) => c.pos.q === h.q && c.pos.r === h.r)!.id });
    }, fx.ownPos);
    await page.getByTestId('city-tray-page').tap();
    const row = page.getByText('Undefended: each hit kills 1 population. Move a unit in: it takes the hits first.');
    await expect(row).toBeVisible();
    await row.scrollIntoViewIfNeeded();
    await expect(row).toBeInViewport({ ratio: 1 });
    await page.screenshot({ path: path.join(shots, 'phone-city.png') });
  });
});

test.describe('ranged line of sight', () => {
  test('desktop blocked ranged target is grey and explains the obstruction', async ({ page }, testInfo) => {
    const archer: Hex = { q: 6, r: 5 }, target: Hex = { q: 8, r: 5 }, forest: Hex = { q: 7, r: 5 };
    const setup = makeStandardSetup('7301', 'Switzerland', 'Switzerland', 'Ada', 'Rival');
    setup.width = 20; setup.height = 12;
    setup.players = setup.players.slice(0, 2).map((p, i) => ({ ...p, team: i, is_human: i === 0 }));
    const s = createState(setup);
    for (const r of s.diplomacy!.relations) r.state = 'War';
    s.terrain.fill('Grassland'); s.terrain[idxOf(s, forest)] = 'Forest';
    s.owner.fill(-1); s.tileCity.fill(-1); s.ruin.fill(0);
    s.units = []; s.cities = []; s.nextUnitId = 0; s.nextCityId = 0;
    for (const p of s.players) spawnUnit(s, p.id, 'Settler', { q: 1 + 12 * p.id, r: 10 }, false);
    const shooter = spawnUnit(s, 0, 'Archer', archer, false);
    spawnUnit(s, 0, 'Scout', { q: 8, r: 4 }, false);
    spawnUnit(s, 1, 'Spearman', target, false);
    refreshVision(s);
    await openGame(page, coreFixture(s), { turn: 1 });
    await page.evaluate(({ id, at }) => {
      const g = (window as unknown as GameWindow).legatum.getState();
      g.set({ techOpen: false });
      g.select({ kind: 'unit', id });
      g.jumpTo(at);
      g.setMode('ranged');
    }, { id: shooter.id, at: archer });
    await page.waitForTimeout(450);
    const p = await point(page, target);
    await page.mouse.move(p.x, p.y);
    await expect(page.locator('.tilecard')).toContainText("This unit can't shoot past the Forest");
    await page.screenshot({ path: testInfo.outputPath('terrain-targeting-desktop.png') });
    await page.mouse.click(p.x, p.y);
    await expect(page.locator('.toast[role="alert"]', { hasText: /This unit can't shoot past the Forest/ })).toBeVisible();
    expect(await page.evaluate(() => {
      const g = (window as unknown as GameWindow).legatum.getState();
      return g.orders[g.seat].filter((o) => o.type === 'RangedAttack');
    })).toEqual([]);
  });
});
