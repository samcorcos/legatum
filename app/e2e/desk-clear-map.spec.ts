// The desktop-native frame (?desk=1, docs/design/desktop-native/02-spec.md, section 2): the map keeps its share of
// the window on the turn, with a unit selected and with a city selected, and the frame is where the spec puts it.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { gunzipSync } from 'node:zlib';
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { openLateRace } from './lateRaceSave';
import { setMapSeed } from './mapSeed';
import { dismissCelebrations, type GameWindow } from './tour/helpers';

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
    await expect(block).toHaveAttribute('aria-label', 'Next decision: Bern (choose production)');

    // Three fixed places: the strip along the top, the console along the foot with the minimap in its left corner
    // and the turn block at its right end.
    const box = async (selector: string) => (await page.locator(selector).boundingBox())!;
    expect(await box('.d-strip')).toMatchObject({ x: 0, y: 0, width: size.width, height: 32 });
    expect(await box('.d-console')).toMatchObject({ x: 0, y: size.height - 104, width: size.width, height: 104 });
    expect(await box('.d-turnbox')).toMatchObject({ x: size.width - 196, width: 196, height: 102 });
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

    // A report beside the city covers nothing here, so the minimap stays (the older layout hides it at this width).
    await page.evaluate(() => { const st = (window as unknown as GameWindow).legatum, v = st.getState().views!; st.setState({ report: { turn: 1, hash: '', events: v.map(() => []), lines: v.map(() => []) }, reportOpen: true }); });
    await expect(page.locator('.report')).toBeVisible();
    await expect(page.locator('.minimap')).toBeVisible();
    await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ report: null, reportOpen: false }));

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
    await page.locator('dialog').getByRole('button', { name: 'End turn anyway' }).click();
    await expect.poll(() => turn(page), { timeout: 60_000 }).toBe(2);
    await expect(page.locator('.d-turn [data-testid="turn-number"]')).toHaveText('2');
  });

  test('late in a game (turn 203, 8 empires) the strip fits, the menu is reachable and the report ends above the console', async ({ page }) => {
    test.setTimeout(150_000);
    await page.addInitScript(() => { if (location.protocol.startsWith('http')) localStorage.setItem('legatum.desk-shell', '1'); });
    await openLateRace(page);
    await page.keyboard.press('Escape');
    const strip = page.locator('.d-strip');
    // Nothing in the strip is pushed off the window or cut: it compacts instead.
    await expect.poll(() => strip.evaluate((el) => {
      const left = el.querySelector('.d-strip-left')!, name = el.querySelector('.d-research-name')!;
      return el.scrollWidth <= el.clientWidth && left.scrollWidth <= left.clientWidth + 1 && name.scrollWidth <= name.clientWidth;
    })).toBe(true);
    const inWindow = async (selector: string) => { const b = (await page.locator(selector).first().boundingBox())!; return b.x >= 0 && b.x + b.width <= size.width; };
    for (const part of ['.d-face.me', '.d-face:last-of-type', '[data-testid="cities-button"]', '.d-menu button:last-of-type']) expect(await inWindow(part), `${part} is inside the window`).toBe(true);
    // The turn block's count never wraps inside itself.
    expect(await page.locator('.d-turn-top > span').evaluateAll((spans) => spans.every((s) => s.getClientRects().length === 1))).toBe(true);
    // The turn report (today's panel) stops above the console, so the turn block stays whole.
    await page.keyboard.press('Shift+Enter');
    await page.locator('dialog').getByRole('button', { name: 'End turn anyway' }).click();
    await expect.poll(() => turn(page), { timeout: 90_000 }).toBe(204);
    // The turn's story plates and cards are answered first, as a player would; then L opens the report.
    const report = page.locator('.game .report');
    await expect.poll(async () => {
      const next = page.getByRole('button', { name: /^Continue/ });
      if (await next.count()) { await next.first().click(); return false; }
      await dismissCelebrations(page);
      if (await report.isVisible()) return true;
      await page.keyboard.press('l');
      return false;
    }, { timeout: 40_000, intervals: [700] }).toBe(true);
    const foot = await report.evaluate((el) => el.getBoundingClientRect().bottom);
    expect(foot).toBeLessThanOrEqual(size.height - 104);
    // The race rail holds today's race without cutting it on the right.
    await page.keyboard.press('Escape');
    await page.locator('.d-face.me').click();
    const body = page.locator('.d-rail-body');
    await expect(body.locator('.panel.vp')).toBeVisible();
    expect(await body.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
  });

  test('mid game with VP available from Age cards (turn 117) the strip still fits and research keeps its name', async ({ page }) => {
    test.setTimeout(150_000);
    const save = gunzipSync(readFileSync(fileURLToPath(new URL('./saves/sidebar-mid-t117.current.legatum.gz', import.meta.url)))).toString('utf8');
    await page.addInitScript((save) => {
      if (!location.protocol.startsWith('http')) return;
      localStorage.setItem('legatum.autosave.v1', save);
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    }, save);
    await page.goto('/?client=wasm&desk=1');
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('desk-turn-block')).toBeVisible({ timeout: 90_000 });
    await expect(page.locator('.loading-screen')).toHaveCount(0);
    await expect(page.locator('.d-strip [data-testid="point-ready"]')).toBeVisible();
    await expect.poll(() => page.locator('.d-strip').evaluate((el) => {
      const left = el.querySelector('.d-strip-left')!, name = el.querySelector('.d-research-name')!;
      return el.scrollWidth <= el.clientWidth && left.scrollWidth <= left.clientWidth + 1 && name.scrollWidth <= name.clientWidth && name.clientWidth > 0;
    })).toBe(true);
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
