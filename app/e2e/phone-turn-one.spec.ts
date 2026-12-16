// A new player on a phone follows the advisor through turn 1 by tapping what it rings, and ends the turn.
// Before the phone layout (issue 1343) the selection panel covered the map and the Build card it asked for, and
// most games started on a phone never ended turn 1.
// The map owns the screen (issue 2013): the clear-map floors below are legatum-ui's, measured as the share of a 4 px
// grid where the topmost element is the map's canvas.
import { devices, type Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { setMapSeed } from './mapSeed';
import type { GameWindow } from './tour/helpers';

const PHONES = ['iPhone 13', 'iPhone SE', 'Pixel 7'] as const;
// Percent of the screen left to the map with nothing selected, a unit selected and a city's build tray open.
// The rule's floors are for 390x664 (iPhone 13); the 320x568 iPhone SE holds what it reaches today.
const CLEAR_MAP_FLOORS = { 'iPhone 13': [70, 65, 50], 'iPhone SE': [70, 62, 46], 'Pixel 7': [70, 65, 50] } as const;
const clearMap = (page: Page) => page.evaluate(() => {
  let map = 0, all = 0;
  for (let y = 2; y < innerHeight; y += 4) for (let x = 2; x < innerWidth; x += 4) {
    all++;
    if (document.elementFromPoint(x, y)?.tagName === 'CANVAS') map++;
  }
  return 100 * map / all;
});

test.describe.configure({ mode: 'parallel' });
for (const name of PHONES) test.describe(`phone turn 1 on ${name}`, () => {
  const { defaultBrowserType: _, ...device } = devices[name];
  test.use(device);
  test('the advisor highlights Research without covering the neighboring top-bar cells', async ({ page }) => {
    test.setTimeout(120_000);
    await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: true, seen: ['welcome'] })));
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).tap();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Start game/ }).tap();
    await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    // Leave the empty research queue as the only pending decision.
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum;
      const s = store.getState(), views = s.views!.slice(), v = structuredClone(views[s.seat]);
      v.units = [];
      for (const city of v.cities) if (city.detail) city.detail.producing = { kind: 'Unit', unit: 'Spearman' };
      views[s.seat] = v;
      store.setState({ views, selection: null, techOpen: false });
    });
    await expect(page.getByTestId('advisor')).toContainText('Tap Research at the top.');
    const ring = page.getByTestId('advisor-ring');
    for (const reducedMotion of ['no-preference', 'reduce'] as const) {
      await page.emulateMedia({ reducedMotion });
      await expect.poll(() => ring.evaluate((el) => {
        const r = el.getBoundingClientRect(), chip = document.querySelector('.topbar .research-chip')!.getBoundingClientRect();
        const shadow = getComputedStyle(el).boxShadow;
        return r.left >= chip.left && r.right <= chip.right && r.top >= chip.top && r.bottom <= chip.bottom
          && (shadow === 'none' || shadow.includes('inset'));
      })).toBe(true);
    }
    // A selected city keeps its phone sheet behind Research. Its two-row advisor layout must stay outside the dialog.
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum;
      const { views, seat } = store.getState();
      store.setState({ selection: { kind: 'city', id: views![seat].cities.find((c) => c.detail)!.id } });
    });
    await page.locator('.topbar .research-chip').tap();
    const research = page.locator('dialog.tech-modal[open]');
    await expect(research).toBeVisible();
    await research.locator('.tree-node.available').first().tap();
    const lesson = research.getByTestId('advisor');
    await expect(lesson).toHaveAttribute('data-advisor-id', 'researchQueue');
    await expect(page.locator('.phone-sheet')).toBeAttached();
    await expect.poll(() => lesson.evaluate((el) => {
      const [seal, step, actions] = [':scope > .advisor-seal', '.advisor-step', '.advisor-actions']
        .map((selector) => el.querySelector(selector)!.getBoundingClientRect());
      const middle = seal.top + seal.height / 2;
      return seal.right <= step.left && step.right <= actions.left
        && step.top <= middle && middle <= step.bottom && actions.top <= middle && middle <= actions.bottom;
    }), { message: 'the seal, queue instruction and action share one row' }).toBe(true);
  });

  test('the map keeps its share of the screen: nothing selected, a unit selected, a city building', async ({ page }) => {
    test.setTimeout(120_000);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).tap();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Start game/ }).tap();
    await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    const ids = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      return { unit: v.units.find((u) => u.owner === v.me)!.id, city: v.cities.find((c) => c.detail)!.id };
    });
    const select = (selection: { kind: 'unit' | 'city'; id: number } | null) =>
      page.evaluate((selection) => (window as unknown as GameWindow).legatum.setState({ selection }), selection);
    const [mapTurn, unitSelected, cityBuild] = CLEAR_MAP_FLOORS[name];
    const advisor = page.getByTestId('advisor');
    const dock = page.locator('.phone-turn-dock');
    const tray = page.locator('.left-dock .phone-sheet');
    const walk = tray.locator('.phone-turn-main');

    await select(null);
    await expect(dock).toBeVisible();
    await expect(advisor).toBeVisible();
    await expect.poll(() => clearMap(page), { message: `Map Turn leaves the map ${mapTurn}%` }).toBeGreaterThanOrEqual(mapTurn);
    // The advisor is one floating line, never a card over the map.
    expect((await advisor.boundingBox())!.height, 'the advisor line is at most 40 px tall').toBeLessThanOrEqual(40);

    for (const [selection, floor, label] of [[{ kind: 'unit', id: ids.unit }, unitSelected, 'Unit Selected'], [{ kind: 'city', id: ids.city }, cityBuild, 'City Build']] as const) {
      await select(selection);
      // The tray stands in the dock's place and carries the dock's walking primary: one bottom bar, never two.
      await expect(tray).toBeVisible();
      await expect(dock).toHaveCount(0);
      await expect(walk).toBeVisible();
      await expect(walk).toHaveAccessibleName(/^Next decision/);
      await expect.poll(() => clearMap(page), { message: `${label} leaves the map ${floor}%` }).toBeGreaterThanOrEqual(floor);
      expect((await advisor.boundingBox())!.height, 'the advisor line is at most 40 px tall').toBeLessThanOrEqual(40);
      // A short tray has no brass edge and no handle row: its close button shares the title's row.
      expect(await tray.evaluate((el) => {
        const title = el.querySelector('.phone-peek-title, .build-city')!.getBoundingClientRect();
        const close = el.querySelector('.phone-sheet-close')!.getBoundingClientRect();
        const mid = close.top + close.height / 2;
        return { edge: getComputedStyle(el).borderTopWidth, sameRow: title.top <= mid && mid <= title.bottom, tap: Math.min(close.width, close.height) };
      })).toEqual({ edge: '1px', sameRow: true, tap: 44 });
      const closeTray = tray.getByRole('button', { name: /^Close / });
      if (label === 'City Build') {
        // × brings the dock back, with This turn.
        await closeTray.tap();
        await expect(tray).toHaveCount(0);
        await expect(dock.getByRole('button', { name: 'This Turn' })).toBeVisible();
      }
    }
  });

  test('following the advisor ends turn 1, with one bottom bar at a time and the advisor as one line', async ({ page }) => {
    test.setTimeout(120_000);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).tap();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Start game/ }).tap();
    await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    const card = page.getByTestId('advisor');
    const ring = page.getByTestId('advisor-ring');
    const dock = page.locator('.phone-turn-dock');
    // The game opens on the capital's build tray, which carries the turn's primary in the dock's place.
    await expect(page.locator('.phone-turn-main')).toBeVisible();
    await expect(page.locator('.phone-vp-strip')).toBeVisible();
    // Phones skip the welcome modal and land straight on the first live Turn-1 step.
    await expect(card).toBeVisible();
    await expect(card).not.toHaveAttribute('data-advisor-id', 'welcome');
    const vp = page.viewportSize()!;
    let last = '', repeats = 0;
    for (let step = 0; step < 40; step++) {
      if ((await page.getByTestId('turn-number').textContent()) !== '1') break;
      await expect(card).toBeVisible();
      // One bottom bar at a time: an open selection tray replaces the dock and carries its walking primary; with
      // nothing selected the dock is back (poll: the tray and the dock swap in one render, after the tap settles).
      await expect.poll(async () => {
        const tray = await page.locator('.left-dock .phone-sheet').count() > 0;
        const walk = await page.locator('.left-dock .phone-sheet .phone-turn-main').count();
        return tray ? !(await dock.count()) && walk === 1 : await dock.isVisible() && walk === 0;
      }, { message: 'the tray replaces the turn dock and carries its primary' }).toBe(true);
      // On the map the advisor is one line, at most 40 px tall (Research and tile placement keep their own strips).
      if (await card.evaluate((el) => el.classList.contains('advisor-line'))) {
        expect((await card.boundingBox())!.height, 'the advisor line is at most 40 px tall').toBeLessThanOrEqual(40);
      }
      // The card never scrolls: every button on it is in view (a tap would scroll a hidden one into view and hide the bug).
      expect(await card.evaluate((el) => el.scrollHeight <= el.clientHeight + 1), 'the advisor card does not scroll').toBe(true);
      const box = await ring.count() ? await ring.boundingBox() : null;
      const text = await card.innerText();
      const key = `${text}|${box ? `${Math.round(box.x + box.width / 2)},${Math.round(box.y + box.height / 2)}` : ''}`;
      repeats = key === last ? repeats + 1 : 0;
      last = key;
      if (box && repeats < 2) {
        const x = box.x + box.width / 2, y = box.y + box.height / 2;
        expect(x > 0 && y > 0 && x < vp.width && y < vp.height, `the ring is on screen: ${text}`).toBe(true);
        await page.touchscreen.tap(x, y);
      } else {
        // A lesson with nothing to tap, or one a tap does not finish (the rivers lesson rings the selected unit's own
        // tile), is closed with its own button, as a player would.
        const button = card.getByRole('button').first();
        expect(await button.count(), `a step with no ring has a button: ${text}`).toBeGreaterThan(0);
        const b = (await button.boundingBox())!;
        expect(await button.evaluate((el, [x, y]) => el.contains(document.elementFromPoint(x, y)), [b.x + b.width / 2, b.y + b.height / 2]),
          `the card's button is uncovered: ${text}`).toBe(true);
        await button.tap();
      }
      await page.waitForTimeout(700);
    }
    await expect(page.getByTestId('turn-number')).toHaveText('2', { timeout: 30_000 });
  });
});
