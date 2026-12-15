// A new player on a phone follows the advisor through turn 1 by tapping what it rings, and ends the turn.
// Before the phone layout (issue 1343) the selection panel covered the map and the Build card it asked for, and
// most games started on a phone never ended turn 1.
import { devices } from '@playwright/test';
import { test, expect } from './fixtures';
import { setMapSeed } from './mapSeed';
import type { GameWindow } from './tour/helpers';

const PHONES = ['iPhone 13', 'iPhone SE', 'Pixel 7'] as const;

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

  test('following the advisor ends turn 1, with the sheet and turn bar clear of each other', async ({ page }) => {
    test.setTimeout(120_000);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).tap();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Start game/ }).tap();
    await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    const card = page.getByTestId('advisor');
    const ring = page.getByTestId('advisor-ring');
    const dock = page.locator('.phone-turn-dock');
    await expect(dock).toBeVisible();
    await expect(page.locator('.phone-vp-strip')).toBeVisible();
    // Phones skip the welcome modal and land straight on the first live Turn-1 step.
    await expect(card).toBeVisible();
    await expect(card).not.toHaveAttribute('data-advisor-id', 'welcome');
    const vp = page.viewportSize()!;
    let last = '', repeats = 0;
    for (let step = 0; step < 40; step++) {
      if ((await page.getByTestId('turn-number').textContent()) !== '1') break;
      await expect(card).toBeVisible();
      // The sheet sits above the turn bar, never over it (poll so a newly mounted sheet finishes sliding in).
      const sheets = page.locator('.phone-sheet');
      await expect.poll(async () => {
        const sheet = await sheets.count() ? await sheets.first().boundingBox() : null;
        const bar = await dock.isVisible() ? await dock.boundingBox() : null;
        return !sheet || !bar || sheet.y + sheet.height <= bar.y + 1;
      }, { message: 'the sheet ends above the turn bar' }).toBe(true);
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
