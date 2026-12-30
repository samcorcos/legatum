// The advisor as a person you can ask (#4350): the question on the card, the answer, and where the figure waits.
import type { Page } from '@playwright/test';
import { openSaveFile } from '../autosave';
import { test, expect } from '../fixtures';
import { setMapSeed } from '../mapSeed';
import { endPlanning } from '../turnActions';
import { SIZES, shot, type GameWindow, type Size } from './helpers';

const SAVE = 'sidebar-mid-t117.current.legatum.gz';
const open = (page: Page, url?: string) => openSaveFile(page, SAVE, { waitTurn: 117, timeout: 90_000, hints: true, seenHints: ['welcome', 'report'], url });
const deselect = (page: Page) => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
/** Puts every suggestion off, so the advisor has nothing to say. */
async function nothingToSay(page: Page) {
  const card = page.getByTestId('advisor');
  await expect(card).toBeVisible();
  await deselect(page);
  await expect(async () => {
    while (await card.isVisible()) await card.getByRole('button', { name: /^(Got it|Not now)/ }).first().click({ timeout: 2000 });
    await page.waitForTimeout(300);
    await expect(card).toBeHidden({ timeout: 100 });
  }).toPass({ timeout: 30_000 });
}
/** The figure waits just above the turn button, over none of the page's other controls. */
async function expectClear(page: Page, dock: string) {
  const figure = page.getByTestId('advisor-resting');
  await expect(figure).toBeVisible();
  const box = (await figure.boundingBox())!, turn = (await page.locator(dock).boundingBox())!;
  expect(box.y + box.height).toBeLessThanOrEqual(turn.y);
  const covered = await page.locator('.minimap, .left-dock > *, .leader-ribbon, .ms-side, .report').evaluateAll((els, b) => els.filter((el) => {
    const r = el.getBoundingClientRect();
    return r.width && r.left < b.x + b.width && r.right > b.x && r.top < b.y + b.height && r.bottom > b.y;
  }).map((el) => el.className), box);
  expect(covered).toEqual([]);
}

for (const size of SIZES as readonly Size[]) test.describe(`the advisor is a person ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(120_000);
  test('waits above the turn button, clear of an open city, and opens the questions', async ({ page }) => {
    await open(page);
    await nothingToSay(page);
    await expectClear(page, '.hud-bottom-right');
    await shot(page, size, '01-waiting');
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id });
    });
    await page.waitForTimeout(600);
    await expectClear(page, '.hud-bottom-right');
    await shot(page, size, '02-waiting-city');
    await page.getByTestId('advisor-resting').click();
    await expect(page.getByRole('combobox')).toBeFocused();
    await expect(page.locator('dialog.command-bar')).toBeVisible();
  });
  test('waits above the turn box in the desktop frame', async ({ page }) => {
    await open(page, '/?client=wasm&desk=1');
    await nothingToSay(page);
    await expectClear(page, '.d-turnbox');
    await shot(page, size, '03-waiting-desk');
  });
  test('answers why a Settler goes there, and again a turn later', async ({ page }) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await setMapSeed(page, '4545');
    await page.getByRole('button', { name: /^Start game/ }).click();
    const card = page.getByTestId('advisor'), ask = page.getByTestId('advisor-reply'), bar = page.locator('dialog.command-bar');
    for (const turn of [1, 2]) {
      await expect(page.getByTestId('turn-number')).toHaveText(String(turn), { timeout: 60_000 });
      await expect(card).toBeVisible();
      // Render only: a game opens with no Settler, so the player's Scout stands in for a new one.
      await page.evaluate(() => {
        const game = (window as unknown as GameWindow).legatum, s = game.getState(), views = structuredClone(s.views!), v = views[s.seat];
        const settler = v.units.find((u) => u.owner === v.me && u.kind === 'Scout')!;
        Object.assign(settler, { kind: 'Settler', military: false, created_turn: v.turn });
        game.setState({ views });
        game.getState().select({ kind: 'unit', id: settler.id });
      });
      // Put off whatever comes before it.
      await expect(async () => {
        if (!await ask.filter({ hasText: /^Why (settle here|move there)/ }).isVisible()) await card.getByRole('button', { name: /^(Got it|Not now|Continue)/ }).first().click({ timeout: 1000 });
        await expect(ask).toHaveText(/^Why (settle here|move there)\?$/, { timeout: 300 });
      }).toPass({ timeout: 30_000, intervals: [50] });
      await expect(ask).toHaveText(/^Why (settle here|move there)\?$/);
      await expect(page.getByTestId('advisor-ring')).toBeVisible();
      await shot(page, size, `04-settler-${turn}`);
      const question = (await ask.textContent())!;
      await ask.click();
      await expect(bar).toContainText(question);
      if (question === 'Why settle here?') await expect(bar).toContainText('can change as you explore');
      await expect(page.getByRole('combobox')).toBeFocused();
      // Not `shot`: its text check trips on the bar's own spaced key hints.
      await page.screenshot({ path: `test-results/advisor-answer-${size.name}-${turn}.png` });
      await expect(bar.getByText('can change as you explore')).toBeInViewport({ ratio: 1 });
      await page.keyboard.press('Escape');
      await page.keyboard.press('Escape');
      await expect(bar).toBeHidden();
      if (turn === 1) await endPlanning(page);
    }
  });
});
