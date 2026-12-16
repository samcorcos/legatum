// The desktop-native frame (?desk=1, docs/design/desktop-native/02-spec.md, section 2): the map keeps its share of
// the window on the turn, with a unit selected and with a city selected, and the frame is where the spec puts it.
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { setMapSeed } from './mapSeed';
import type { GameWindow } from './tour/helpers';

const SIZES = [{ width: 1000, height: 600 }, { width: 1440, height: 900 }] as const;
const FLOOR = { turn: 75, unit: 65, city: 55 };

/** The share of the window where a click lands on the map itself, in percent, sampled on an 8 px grid. */
const clearMap = (page: Page) => page.evaluate(() => {
  let clear = 0, all = 0;
  for (let y = 4; y < innerHeight; y += 8) for (let x = 4; x < innerWidth; x += 8) { all++; if (document.elementFromPoint(x, y)?.matches('canvas.map-canvas')) clear++; }
  return (clear * 100) / all;
});

const turn = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; });
const select = (page: Page, what: 'nothing' | 'Scout' | 'city') => page.evaluate((what) => {
  const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
  s.select(what === 'nothing' ? null : what === 'city' ? { kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id } : { kind: 'unit', id: v.units.find((u) => u.owner === v.me && u.kind === what)!.id }, true);
}, what);

async function start(page: Page) {
  await page.goto('/?client=wasm&desk=1');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('desk-turn-block')).toBeVisible({ timeout: 60_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await expect.poll(() => turn(page)).toBe(1);
}

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`desktop frame at ${size.width}×${size.height}`, () => {
  test.use({ viewport: size });

  test('the frame is in place and the map keeps its share of the window', async ({ page }) => {
    test.setTimeout(150_000);
    await page.addInitScript(() => { if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })); });
    await start(page);
    const block = page.getByTestId('desk-turn-block');
    await expect(page.locator('.topbar, .right-sidebar, .seatbar .cta')).toHaveCount(0);
    // What the advisor's lessons point at is on the frame: Cities at the top, the lens on the minimap.
    await expect(page.locator('.d-strip [data-testid="cities-button"]')).toBeVisible();
    await expect(page.locator('.minimap .lens-toggle')).toBeVisible();
    await expect(block).toHaveAttribute('aria-label', 'Next decision: Choose production: Bern');

    // Three fixed places: the strip along the top, the console along the foot with the minimap in its left corner
    // and the turn block at its right end.
    const box = async (selector: string) => (await page.locator(selector).boundingBox())!;
    expect(await box('.d-strip')).toMatchObject({ x: 0, y: 0, width: size.width, height: 32 });
    expect(await box('.d-console')).toMatchObject({ x: 0, y: size.height - 104, width: size.width, height: 104 });
    expect(await box('.d-turn')).toMatchObject({ x: size.width - 196, width: 196, height: 102 });
    const corner = async () => { const m = await box('.minimap'); return { x: m.x, bottom: m.y + m.height }; };
    expect(await corner()).toEqual({ x: 0, bottom: size.height });

    await select(page, 'nothing');
    await expect.poll(() => clearMap(page), { message: 'clear map on the turn' }).toBeGreaterThanOrEqual(FLOOR.turn);

    await select(page, 'Scout');
    await expect(page.locator('.unit-panel')).toBeVisible();
    expect(await corner(), 'the minimap does not move for a selection').toEqual({ x: 0, bottom: size.height });
    await expect.poll(() => clearMap(page), { message: 'clear map with a unit selected' }).toBeGreaterThanOrEqual(FLOOR.unit);

    await select(page, 'city');
    await expect(page.locator('.city-panel')).toBeVisible();
    expect(await corner(), 'the minimap does not move for a city').toEqual({ x: 0, bottom: size.height });
    await expect.poll(() => clearMap(page), { message: 'clear map with a city selected' }).toBeGreaterThanOrEqual(FLOOR.city);

    // The rail is never open by default; This turn opens it and Esc closes it.
    await select(page, 'nothing');
    await expect(page.getByTestId('desk-rail')).toHaveCount(0);
    await page.getByTestId('desk-this-turn').click();
    expect(await box('[data-testid="desk-rail"]')).toMatchObject({ x: size.width - 284, y: 32, width: 284, height: size.height - 136 });
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('desk-rail')).toHaveCount(0);

    // The faces in the strip open today's Victory race in the same rail; a second click closes it.
    await page.locator('.d-face.me').click();
    await expect(page.getByTestId('desk-rail').locator('.panel.vp')).toBeVisible();
    await page.locator('.d-face.me').click();
    await expect(page.getByTestId('desk-rail')).toHaveCount(0);

    // The turn block is the one primary: it names the next decision and Return walks to it; with decisions left,
    // Shift+Return asks first and then ends the turn.
    await expect(block).toContainText(/1 of 4/);
    await page.keyboard.press('Enter');
    await expect.poll(() => page.evaluate(() => !!(window as unknown as GameWindow).legatum.getState().selection)).toBe(true);
    await page.keyboard.press('Escape');
    await page.keyboard.press('Shift+Enter');
    await page.getByRole('button', { name: 'End turn anyway' }).click();
    await expect.poll(() => turn(page), { timeout: 60_000 }).toBe(2);
    await expect(page.locator('.d-turn [data-testid="turn-number"]')).toHaveText('2');
  });

  test('following the advisor ends turn 1', async ({ page }) => {
    test.setTimeout(150_000);
    await start(page);
    const card = page.getByTestId('advisor'), ring = page.getByTestId('advisor-ring');
    await expect(card).toBeVisible();
    let last = '', repeats = 0;
    for (let step = 0; step < 40 && (await turn(page)) === 1; step++) {
      await expect(card).toBeVisible();
      const text = await card.innerText();
      // The card never covers the console or the strip (inside Research or a placement it is part of that screen).
      await expect.poll(() => card.evaluate((el) => {
        if (el.matches('.in-dialog, .in-placement')) return true;
        const c = el.getBoundingClientRect();
        return c.top >= document.querySelector('.d-strip')!.getBoundingClientRect().bottom && c.bottom <= document.querySelector('.d-console')!.getBoundingClientRect().top;
      }), { message: `the advisor's card is clear of the frame: ${text}` }).toBe(true);
      const box = await ring.count() ? await ring.boundingBox() : null;
      const key = `${text}|${box ? `${Math.round(box.x + box.width / 2)},${Math.round(box.y + box.height / 2)}` : ''}`;
      repeats = key === last ? repeats + 1 : 0;
      last = key;
      if (box && repeats < 2) {
        const x = box.x + box.width / 2, y = box.y + box.height / 2;
        expect(x > 0 && y > 0 && x < size.width && y < size.height, `the ring is on screen: ${text}`).toBe(true);
        // A step that asks for a right-click on the map gets one.
        await page.mouse.click(x, y, { button: /right-click/i.test(text) ? 'right' : 'left' });
      } else {
        const button = card.getByRole('button').first();
        expect(await button.count(), `a step with no ring has a button: ${text}`).toBeGreaterThan(0);
        await button.click();
      }
      await page.waitForTimeout(700);
    }
    await expect.poll(() => turn(page), { timeout: 30_000 }).toBe(2);
  });
});
