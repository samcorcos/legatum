// The world market at both window sizes: a purchase at the price shown, a sale, the standing rule and the report.
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { shownReport } from './turnActions';
import { coreFixture } from '../src/test/coreFixture';
import { marketState } from '../src/test/marketState';

const SHOTS = process.env.LEGATUM_SHOTS;

for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  const shot = async (page: Page, name: string) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}-${width}x${height}.png`, animations: 'disabled' }); };
  test(`the world market: buy, sell and the standing rule (${width}×${height})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await openGame(page, coreFixture(marketState()), { turn: 120, waitTurn: false });

    // One click from a material's chip.
    await page.locator('.supply-iron').first().click();
    const link = page.getByTestId('stockpile-market-Iron');
    await expect(link).toBeVisible();
    await shot(page, 'chip');
    await link.click();
    const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
    await expect(panel.getByRole('tab', { name: 'World market' })).toHaveAttribute('aria-selected', 'true');
    await expect(panel.getByTestId('market-row-Iron').getByRole('button')).toHaveAttribute('aria-pressed', 'true');

    // The button says what the order costs, and past the most a turn the ticket says why it is refused.
    await panel.getByTestId('market-row-Machines').click();
    const amount = panel.getByRole('spinbutton', { name: 'Machines to buy' });
    await amount.fill('51');
    await expect(panel.getByRole('alert')).toContainText('You can buy 1 to 50 Machines a turn.');
    await panel.getByRole('button', { name: '50, the most a turn' }).click();
    const buy = panel.getByRole('button', { name: /^Buy 50 Machines for [\d,]+ Gold$/ });
    await expect(buy).toBeInViewport({ ratio: 1 });
    await shot(page, 'buy');
    const paid = /for\s+([\d,]+)\s+Gold/.exec(await buy.innerText())![1]!;
    await buy.click();
    await expect(panel.getByTestId('market-ordered')).toContainText(new RegExp(`Buying\\s+50\\s+Machines\\s+for\\s+${paid}\\s+Gold`));
    await shot(page, 'ordered');

    // A sale and the standing rule on another material.
    await panel.getByTestId('market-row-Iron').click();
    await panel.getByRole('group', { name: 'Buy or sell' }).getByRole('button', { name: 'Sell' }).click();
    await panel.getByRole('spinbutton', { name: 'Iron to sell' }).fill('30');
    await panel.getByRole('button', { name: /^Sell 30 Iron for/ }).click();
    await panel.getByRole('checkbox', { name: 'Every turn, sell Iron above' }).check();
    await expect(panel.getByTestId('market-standing-forecast')).toContainText('This turn:');
    await shot(page, 'sell-and-rule');
    await page.keyboard.press('Escape');

    // The Gold breakdown counts what the rule sells, but not the sale by hand.
    await page.locator('.gold-stat').click();
    await expect(page.locator('.bd-row', { hasText: 'Iron sales' })).toBeInViewport({ ratio: 1 });
    await expect(page.getByTestId('desert-note')).toBeInViewport({ ratio: 1 });
    await shot(page, 'gold-breakdown');
    await page.locator('.gold-stat').click();
    await expect(page.locator('.bd-row', { hasText: 'Iron sales' })).toHaveCount(0);

    // The report names the purchase and its price: exactly what the button said.
    await page.evaluate(() => (window as unknown as { legatum: { getState(): { toggleReady(): Promise<void> } } }).legatum.getState().toggleReady());
    const report = await shownReport(page);
    await expect(report).toContainText(new RegExp(`You bought\\s+50\\s+Machines\\s+for\\s+${paid}\\s+Gold`), { timeout: 60_000 });
    await shot(page, 'report');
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
  // An AI empire with plenty to spare names its price.
  await expect(panel.getByTestId('trade-res-row').first()).toContainText('Rome');
  await expect(panel.getByTestId('trade-res-row').first()).not.toContainText('Not interested');
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/quick-deals-${width}x${height}.png`, animations: 'disabled' });
  await set({ diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Trade', gold: 0, resources: [{ resource: 'Machines', amount: -30 }, { resource: 'Iron', amount: 20 }] } });
  const table = page.locator('dialog.nt');
  await expect(table.getByTestId('term-market')).toHaveCount(2);
  await expect(table.getByTestId('term-market').first()).toBeInViewport({ ratio: 1 });
  await expect(table).not.toContainText('at any price');
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/deal-table-${width}x${height}.png`, animations: 'disabled' });
});

test('the Inca have no world market', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 600 });
  await openGame(page, coreFixture(marketState({ faction: 'Inca' })), { turn: 120, waitTurn: false });
  await page.locator('.supply-iron').first().click();
  await expect(page.getByTestId('stockpile-tip-Iron')).toBeVisible();
  await expect(page.getByTestId('stockpile-market-Iron')).toHaveCount(0);
  await page.evaluate(() => (window as unknown as { legatum: { getState(): { set(s: object): void } } }).legatum.getState().set({ diplomacyOpen: true, diplomacyTab: 'market' }));
  await expect(page.getByRole('tab', { name: 'Empires' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByRole('tab', { name: 'World market' })).toHaveCount(0);
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/inca-1000x600.png`, animations: 'disabled' });
});
