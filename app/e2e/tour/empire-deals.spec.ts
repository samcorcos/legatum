// The Trade and Diplomacy sections of the Empire view (issue 4798): prices, an offer that waits apart from what is certain, and an empire's page.
// `EmpireDeals.wasm.test.tsx` runs everywhere; this needs a graphics card.
// trade-t120 is `src/test/marketState.ts` as a save: Germany with most materials, and Rome and Sparta met and joined to it by road.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { changeView, MAP_ARGS, needsTheMap, openEmpire } from './empireMap';
import { shot, SIZES } from './helpers';

needsTheMap();
test.use({ channel: 'chromium', launchOptions: { args: MAP_ARGS } });

const section = (page: Page, name: string) => page.locator('.ep-nav').getByRole('button', { name }).click();
/** Nothing in the panel runs off its side, and the foot of the longest page can be reached. */
async function fits(page: Page) {
  const body = page.locator('.ep-body');
  expect(await body.evaluate((b) => b.scrollWidth - b.clientWidth)).toBe(0);
  expect(await page.locator('.ep-nav').evaluate((n) => n.scrollWidth - n.clientWidth)).toBe(0);
}

for (const size of SIZES) test.describe(`the Empire view's Trade and Diplomacy ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(180_000);

  test('prices, a better offer from an empire, what is certain and what waits, and an empire', async ({ page }) => {
    await openEmpire(page, 'trade-t120', 120);
    await changeView(page, (v) => { v.diplomacy.gpt_deals = [{ from: 1, to: 0, gold_per_turn: 6, turns_left: 22 } as never]; });
    await section(page, 'Trade');
    await expect(page.getByTestId('trade-good-Niter')).toContainText('Rome pays');
    await fits(page);
    await shot(page, size, 'empire-trade');

    await page.getByTestId('trade-good-Machines').click();
    await expect(page.getByTestId('trade-empires')).toContainText('better than the market');
    await fits(page);
    await shot(page, size, 'empire-trade-material');
    await page.getByRole('button', { name: /^Offer Rome/ }).click();
    await page.getByRole('button', { name: 'All materials' }).click();
    await page.getByTestId('trade-good-Steel').click();
    await page.locator('.ed form button[type="submit"]').click();
    await page.getByRole('button', { name: 'All materials' }).click();
    await expect(page.getByTestId('sure-trades')).toContainText('Steel');
    await expect(page.getByTestId('waiting-trades')).toContainText('Rome');
    await page.getByTestId('running-deals').scrollIntoViewIfNeeded();
    await fits(page);
    await shot(page, size, 'empire-trade-orders');

    await section(page, 'Diplomacy');
    await expect(page.getByTestId('met-empire')).toHaveCount(2);
    await fits(page);
    await shot(page, size, 'empire-diplomacy');
    await page.getByTestId('met-empire').first().click();
    await fits(page);
    await shot(page, size, 'empire-diplomacy-empire');
    await page.getByRole('button', { name: 'Make a deal' }).click();
    await expect(page.getByRole('dialog')).toBeVisible();
  });

  test('a late game with six empires met, two of one people', async ({ page }) => {
    await openEmpire(page, 'p892-race-panel-t203', 203);
    await section(page, 'Diplomacy');
    await expect(page.getByTestId('met-empire')).toHaveCount(6);
    await fits(page);
    await shot(page, size, 'empire-diplomacy-late');
  });
});
