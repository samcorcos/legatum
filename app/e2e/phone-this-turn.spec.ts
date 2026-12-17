// The phone shell's This turn sheet (docs/design/phone-native/02-spec.md, section 9; issue 2040): one row per pending
// decision with a picture, a few words and where, each row going to its decision; last turn's report as rows; ending
// early is a second tap on the same button, with no dialog; exactly one filled button.
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { setMapSeed } from './mapSeed';
import type { GameWindow } from './tour/helpers';

const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
const turn = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; });

async function startTurnOne(page: Page) {
  await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })));
  await page.goto('/?client=wasm&mobile=1');
  await page.getByRole('button', { name: /^(Single Player|New game)/ }).tap();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
  await expect.poll(() => turn(page)).toBe(1);
  // The game opens on the capital's build tray: put it away, as tapping the map does.
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
}

/** Filled buttons on screen: ink-filled controls, not the selected side of a two-way control. */
const filled = (page: Page) => page.locator('.m-sheet .m-btn.pri:visible, .m-next:visible:not(.quiet)').count();

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`This turn at ${size.width}×${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true });

  test('lists each decision as a row that goes to it, and ends early on a second tap', async ({ page }) => {
    test.setTimeout(150_000);
    await startTurnOne(page);
    await page.locator('.m-turn').tap();
    const sheet = page.getByTestId('this-turn-sheet');
    await expect(sheet).toBeVisible();
    await expect(sheet.locator('h2')).toHaveText('Turn 1');
    const rows = sheet.locator('.m-rows .m-row');
    const n = await rows.count();
    expect(n).toBeGreaterThan(0);
    // Turn 1 has no report yet, so there is no tab for one (a dead tab looks live on a phone): the count is a heading.
    await expect(page.locator('.m-seg')).toHaveCount(0);
    await expect(sheet.getByTestId('need-count')).toHaveText(new RegExp(`^${n} needs? you$`));
    // Every row is one 44 px or taller tap target with a picture and a bold subject, and nothing spills sideways.
    for (let i = 0; i < n; i++) {
      const box = (await rows.nth(i).boundingBox())!;
      expect(box.height).toBeGreaterThanOrEqual(44);
      await expect(rows.nth(i).locator('.m-row-art')).toBeVisible();
      await expect(rows.nth(i).locator('b').first()).not.toBeEmpty();
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    // One surface at the foot: the command cluster is gone while the sheet is up, and one button is filled.
    await expect(page.locator('.m-turn')).toHaveCount(0);
    expect(await filled(page)).toBe(1);
    await expect(sheet.getByRole('button', { name: /^Next: / })).toBeVisible();
    // Both foot labels keep their padding when Next names a long unit (issue 2078): at 320 px the buttons stack.
    const foot = await sheet.locator('.m-sheet-foot').evaluate((el) => {
      const name = el.querySelector('[data-primary-action]')!.lastChild as Text;
      const was = name.data;
      name.data = 'Crossbowman';
      const out = [...el.querySelectorAll('.m-btn')].map((b) => {
        const r = document.createRange();
        r.selectNodeContents(b);
        const t = r.getBoundingClientRect(), box = b.getBoundingClientRect();
        return { left: t.left - box.left, right: box.right - t.right, height: box.height };
      });
      name.data = was;
      return out;
    });
    expect(foot).toHaveLength(2);
    for (const b of foot) {
      expect(b.left).toBeGreaterThanOrEqual(18);
      expect(b.right).toBeGreaterThanOrEqual(18);
      expect(b.height).toBeGreaterThanOrEqual(44);
    }

    // A dialog: it takes focus when it opens, and Escape puts it away (issue 2057).
    await expect(sheet).toHaveAttribute('aria-modal', 'true');
    expect(await sheet.evaluate((el) => el.contains(document.activeElement))).toBe(true);
    await page.keyboard.press('Escape');
    await expect(sheet).toHaveCount(0);
    await page.locator('.m-turn').tap();
    await expect(sheet).toBeVisible();
    // Holding focus does not take Return from the game: it still does the filled button's job.
    await page.keyboard.press('Enter');
    await expect(sheet).toHaveCount(0);
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection !== null || (window as unknown as GameWindow).legatum.getState().techOpen)).toBe(true);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ selection: null, techOpen: false }));
    await page.locator('.m-turn').tap();
    await expect(sheet).toBeVisible();

    // A row goes to its decision and puts the sheet away.
    await rows.first().tap();
    await expect(sheet).toHaveCount(0);
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection !== null || (window as unknown as GameWindow).legatum.getState().techOpen)).toBe(true);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ selection: null, techOpen: false }));

    // End turn anyway: the first tap only arms it, the second ends the turn (no dialog).
    await page.locator('.m-turn').tap();
    const anyway = sheet.getByTestId('phone-end-anyway');
    // Measure once the sheet's slide-in has settled.
    const y = async () => (await anyway.boundingBox())!.y;
    await expect.poll(async () => { const a = await y(); await page.waitForTimeout(120); return (await y()) === a; }).toBe(true);
    const before = (await anyway.boundingBox())!;
    await anyway.tap();
    await expect(anyway).toHaveText('Tap again to end turn');
    // Arming changes the label, never the button's place: the second tap lands on the same button (issue 2078).
    const after = (await anyway.boundingBox())!;
    expect([after.x, after.y, after.width]).toEqual([before.x, before.y, before.width]);
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    expect(await turn(page)).toBe(1);
    // Past the double-tap guard (mobile/kit/useTwoTap.ts): a second tap within about 350 ms is ignored.
    await page.waitForTimeout(400);
    await anyway.tap();
    await expect.poll(() => turn(page), { timeout: 90_000 }).toBe(2);
    await expect(page.locator('dialog[open]')).toHaveCount(0);

    // Last turn's report: the second view of the same sheet, with the turn stepper and its rows.
    await expect(page.locator('.m-turn')).toBeVisible({ timeout: 30_000 });
    await page.locator('.m-turn').tap();
    // Each side of the two-way control fits its own half, at both sizes.
    expect(await page.locator('.m-seg button').evaluateAll((bs) => bs.every((b) => b.scrollWidth <= b.clientWidth))).toBe(true);
    await sheet.getByRole('tab', { name: /^Last turn's report/ }).tap();
    await expect(sheet).toHaveAttribute('data-tab', 'report');
    await expect(sheet.locator('[data-report-turn="1"]')).toBeVisible();
    // One report so far: no stepper to step through.
    await expect(sheet.getByRole('group', { name: 'Turn' })).toHaveCount(0);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    await sheet.getByRole('tab', { name: /needs? you|All done/ }).tap();
    await expect(sheet).toHaveAttribute('data-tab', 'need');
    await sheet.getByRole('button', { name: 'Close This turn' }).tap();
    await expect(sheet).toHaveCount(0);
    await expect(page.locator('.m-turn')).toBeVisible();
  });
});
