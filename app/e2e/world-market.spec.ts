// The world market at both window sizes: a purchase, one its limit cuts short and what the report offers, a sale, and
// the standing rule.
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { marketState } from '../src/test/marketState';

const SHOTS = process.env.LEGATUM_SHOTS;

for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  const shot = async (page: Page, name: string) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}-${width}x${height}.png` }); };
  test(`the world market: buy, a short order, sell and the standing rule (${width}×${height})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await openGame(page, coreFixture(marketState()), { turn: 120, waitTurn: false });

    // One click from a material's chip.
    await page.locator('.supply-iron').first().click();
    const link = page.getByTestId('stockpile-market-Iron');
    await expect(link).toBeVisible();
    await expect(page.locator('.tip-bubble, [role=tooltip]').first()).toHaveCSS('opacity', '1');
    await shot(page, 'chip');
    await link.click();
    const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
    await expect(panel.getByRole('tab', { name: 'World market' })).toHaveAttribute('aria-selected', 'true');
    await expect(panel.getByTestId('market-row-Iron').getByRole('button')).toHaveAttribute('aria-pressed', 'true');

    // A purchase whose limit is too low says so before it is given.
    await panel.getByTestId('market-row-Machines').click();
    const amount = panel.getByRole('spinbutton', { name: 'Machines to buy' });
    await amount.fill('100');
    await expect(panel.getByTestId('market-forecast')).toContainText('You get all 100 unless');
    await expect(panel.getByRole('button', { name: 'Buy 100 Machines' })).toBeInViewport({ ratio: 1 });
    await shot(page, 'buy');
    await panel.getByRole('button', { name: 'Get all 100' }).click();
    await shot(page, 'buy-get-all');
    await panel.getByRole('spinbutton', { name: 'Most Gold you’ll pay' }).fill('1500');
    await expect(panel.getByTestId('market-forecast')).toContainText('Machines, not 100');
    await shot(page, 'buy-short');
    await panel.getByRole('button', { name: 'Buy up to 100 Machines' }).click();
    await expect(panel.getByTestId('market-ordered')).toContainText('Ordered: 100 Machines');
    await shot(page, 'ordered');

    // A sale and the standing rule on another material.
    await panel.getByTestId('market-row-Iron').click();
    await panel.getByRole('group', { name: 'Buy or sell' }).getByRole('button', { name: 'Sell' }).click();
    await panel.getByRole('spinbutton', { name: 'Iron to sell' }).fill('30');
    await panel.getByRole('button', { name: 'Sell 30 Iron' }).click();
    await panel.getByRole('checkbox', { name: 'Every turn, sell all Iron above' }).check();
    await expect(panel.getByTestId('market-standing-forecast')).toContainText('This turn:');
    await shot(page, 'sell-and-rule');
    await page.keyboard.press('Escape');

    // The report opens with the short order, and its button leads back with the rest filled in.
    await page.evaluate(() => (window as unknown as { legatum: { getState(): { toggleReady(): Promise<void> } } }).legatum.getState().toggleReady());
    const more = page.getByTestId('report-buy-more');
    await expect(more).toBeVisible({ timeout: 60_000 });
    await more.scrollIntoViewIfNeeded();
    await expect(page.locator('.rline').filter({ hasText: /You got\s+\d+ of\s+100/ })).toBeVisible();
    await shot(page, 'report');
    const left = /\d+/.exec(await more.innerText())![0];
    await more.click();
    await expect(amount).toHaveValue(left);
    await shot(page, 'buy-the-rest');
  });
}

for (const [width, height] of [[1440, 900], [1000, 600]] as const) test(`deals show the market’s price for the same amount (${width}×${height})`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await openGame(page, coreFixture(marketState()), { turn: 120, waitTurn: false });
  const set = (state: object) => page.evaluate((s) => (window as unknown as { legatum: { getState(): { set(s: object): void } } }).legatum.getState().set(s), state);
  await set({ diplomacyOpen: true, diplomacyTab: 'trade', dealsTab: 'buy' });
  const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
  await panel.getByTestId('trade-res-machines').click();
  await expect(panel.getByTestId('trade-market')).toContainText('World market price for');
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/quick-deals-${width}x${height}.png` });
  await set({ diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Trade', gold: 0, resources: [{ resource: 'Machines', amount: -30 }, { resource: 'Iron', amount: 20 }] } });
  const table = page.locator('dialog.nt');
  await expect(table.getByTestId('term-market')).toHaveCount(2);
  await expect(table.getByTestId('term-market').first()).toBeInViewport({ ratio: 1 });
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/deal-table-${width}x${height}.png` });
});

test('the Inca have no world market', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 600 });
  await openGame(page, coreFixture(marketState({ faction: 'Inca' })), { turn: 120, waitTurn: false });
  await page.locator('.supply-iron').first().click();
  await expect(page.getByTestId('stockpile-tip-Iron')).toBeVisible();
  await expect(page.getByTestId('stockpile-market-Iron')).toHaveCount(0);
  await page.evaluate(() => (window as unknown as { legatum: { getState(): { set(s: object): void } } }).legatum.getState().set({ diplomacyOpen: true, diplomacyTab: 'market' }));
  await expect(page.getByText('The Inca use no Gold, so they can’t use the world market.')).toBeVisible();
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/inca-1000x600.png` });
});
