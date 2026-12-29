// City pins (mapPins.ts): pinning on the Settle shading, a pin that blocks its neighbours, one a rival has spoiled,
// taking pins off, and a reload, at both desktop sizes and on a phone.
import { test, expect } from '../fixtures';
import type { Page } from '@playwright/test';
import { wallsFixture } from '../../src/test/wallsFixture';
import { coreFixture } from '../../src/test/coreFixture';
import type { Hex } from '../../src/types';
import { hexPoint, loadFixture, parkMouse, shot, SIZES, type GameWindow, type Size } from './helpers';

const stored = (page: Page) => page.evaluate(() => Object.values(JSON.parse(localStorage.getItem('legatum.city-pins.v1') ?? '{}') as Record<string, Hex[]>)[0] ?? []);
const recommended = (page: Page) => page.locator('.settle-recommendations [data-settle-rank="1"]');

/** Brings the best site to the middle of the map, and gives its tile and the point to press. */
async function bestSite(page: Page) {
  await recommended(page).click();
  const card = page.locator('.map-touch-card[data-settlement="true"]');
  await expect(card).toBeVisible();
  const hex = await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().focus!.hex);
  await card.getByRole('button', { name: /close/i }).first().click();
  return { hex, at: await hexPoint(page, hex) };
}

async function load(page: Page) {
  const { fixture } = wallsFixture();
  await loadFixture(page, coreFixture(fixture), fixture.turn);
}

for (const size of SIZES) test.describe(`city pins ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test('pin, block, remove and reload', async ({ page }) => {
    await load(page);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await parkMouse(page);
    await shot(page, size, '01-strip');
    const button = page.getByTestId('pins-button');
    await button.click();
    await expect(button).toHaveAttribute('aria-pressed', 'true');
    await expect(page.getByTestId('pins-help')).toBeVisible();
    await parkMouse(page);
    await shot(page, size, '02-pinning');

    const { hex, at } = await bestSite(page);
    await page.mouse.click(at.x, at.y);
    await expect.poll(() => stored(page)).toEqual([hex]);
    await parkMouse(page);
    await shot(page, size, '03-pinned');

    // The tile next door no longer fits a city, and says so.
    const next = await hexPoint(page, { q: hex.q + 1, r: hex.r });
    await page.mouse.move(next.x, next.y, { steps: 3 });
    await expect(page.getByTestId('tile-note')).toBeVisible();
    await shot(page, size, '04-too-close');
    await page.mouse.click(next.x, next.y);
    expect(await stored(page)).toEqual([hex]);

    // A right-click while pinning orders nothing, and a unit standing on a pin does not hide it.
    await page.evaluate((hex) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![0]);
      const unit = v.units.find((u) => u.owner === v.me)!;
      unit.pos = hex;
      store.setState({ views: [v, ...s.views!.slice(1)], selection: { kind: 'unit', id: unit.id } });
    }, hex);
    await page.mouse.click(next.x, next.y, { button: 'right' });
    expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().orders[0])).toEqual([]);
    await parkMouse(page);
    await shot(page, size, '07-unit-on-pin');
    // Clicking the pin's own picture takes it off, and the tile takes it back.
    const icon = await page.evaluate((hex) => {
      const map = (window as unknown as GameWindow).legatumMap, a = map.toScreen(hex), b = map.toScreen({ q: hex.q + 1, r: hex.r });
      return { x: (b.x - a.x) / Math.sqrt(3) * 0.48, y: (b.x - a.x) / Math.sqrt(3) * 0.26 };
    }, hex);
    const on = await hexPoint(page, hex);
    await page.mouse.click(on.x + icon.x, on.y + icon.y);
    await expect.poll(() => stored(page)).toEqual([]);
    await page.mouse.click(on.x, on.y);
    await expect.poll(() => stored(page)).toEqual([hex]);
    // The pin outlives pinning, and a reload.
    await page.keyboard.press('n');
    await expect(button).toHaveAttribute('aria-pressed', 'false');
    await parkMouse(page);
    await shot(page, size, '05-kept');
    await page.reload();
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('pins-button')).toBeVisible({ timeout: 60_000 });
    expect(await stored(page)).toEqual([hex]);

    // A pin on land that can't take a city turns red.
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), city = s.views![0].cities.find((c) => c.owner === s.views![0].me)!;
      const key = Object.keys(JSON.parse(localStorage.getItem('legatum.city-pins.v1')!))[0];
      const all = JSON.parse(localStorage.getItem('legatum.city-pins.v1')!);
      all[key].push({ q: city.pos.q + 1, r: city.pos.r });
      localStorage.setItem('legatum.city-pins.v1', JSON.stringify(all));
    });
    await page.reload();
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('pins-button')).toBeVisible({ timeout: 60_000 });
    await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); s.select(null); s.jumpTo(s.views![0].cities.find((c) => c.owner === s.views![0].me)!.pos); });
    await page.waitForTimeout(500);
    await parkMouse(page);
    await shot(page, size, '06-blocked');

    await page.keyboard.press('n');
    await page.getByRole('button', { name: 'Remove all pins (2)' }).click();
    expect(await stored(page)).toEqual([]);
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('pins-button')).toHaveAttribute('aria-pressed', 'false');

    // The desktop frame folds the lens bar away: its label says pinning is on.
    await page.goto('/?client=wasm&desk=1');
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.locator('.lens-toggle')).toBeVisible({ timeout: 60_000 });
    await page.keyboard.press('n');
    await expect(page.locator('.lens-toggle')).toHaveText('Pinning');
    await parkMouse(page);
    await shot(page, size, '08-desk');
  });
});

test.describe('city pins on a phone', () => {
  const size = { name: '390x664', width: 390, height: 664 } as unknown as Size;
  test.use({ viewport: { width: 390, height: 664 }, hasTouch: true, isMobile: true });
  test('pin and unpin by tapping', async ({ page }) => {
    await load(page);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await page.locator('.lens-toggle').tap();
    await shot(page, size, '01-sheet');
    await page.getByTestId('pins-button').tap();
    await expect(page.getByTestId('pins-hint')).toBeVisible();
    const hex = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const v = s.views![0], home = v.cities.find((c) => c.owner === v.me)!.pos;
      return home;
    });
    // The best spot is marked on the map; its button is in the sheet.
    await page.locator('.lens-toggle').tap();
    await recommended(page).tap();
    const best = await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().focus!.hex);
    expect(best).not.toEqual(hex);
    await page.locator('.map-touch-card').getByRole('button', { name: /close/i }).first().tap();
    const at = await hexPoint(page, best);
    await page.touchscreen.tap(at.x, at.y);
    await expect.poll(() => stored(page)).toEqual([best]);
    await shot(page, size, '02-pinned');
    await page.touchscreen.tap(at.x, at.y);
    await expect.poll(() => stored(page)).toEqual([]);
  });
});
