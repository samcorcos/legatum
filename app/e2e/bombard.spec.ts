// Bombardment (rules 138): a city at 0 health with nobody inside loses 1 population to each ranged hit,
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
import { coreFixture } from '../src/test/coreFixture';
import { bombardFixture } from '../src/test/bombardFixture';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number } } };
const fx = bombardFixture();
const shots = process.env.BOMBARD_SHOTS ? path.resolve(process.env.BOMBARD_SHOTS) : path.resolve('../.progress/art/bombard');

test.beforeEach(async ({ page }) => {
  await page.addInitScript((game) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({
      format: 'legatum-save', version: 1, client: 'wasm', turn: 2,
      names: ['Explorer'], savedAt: new Date().toISOString(), game,
    }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, coreFixture(fx.fixture));
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('2');
  await mkdir(shots, { recursive: true });
});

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
