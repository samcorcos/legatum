// The Trade and Diplomacy sections of the Empire view (issue 4798): prices, an offer that waits apart from what is certain, and an empire's page.
// `EmpireDeals.wasm.test.tsx` runs everywhere; this needs a graphics card.
// trade-t120 is `src/test/marketState.ts` as a save: Germany with most materials, and Rome and Sparta met and joined to it by road.
import type { Page } from '@playwright/test';
import type { useGame } from '../../src/store';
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
    await expect(page.getByTestId('best-offer')).toContainText('less than the market');
    await fits(page);
    await shot(page, size, 'empire-trade-material');
    await page.getByRole('button', { name: /^Offer Rome/ }).click();
    await page.getByRole('button', { name: 'All materials' }).click();
    await page.getByTestId('trade-good-Steel').click();
    await page.getByTestId('market-order').click();
    await page.getByRole('button', { name: 'All materials' }).click();
    // A rule that keeps a stock, set on the material's page and named in its row.
    await page.getByTestId('trade-good-Coal').click();
    // An empire pays more than the market for it, so its page opens on selling.
    await page.getByRole('group', { name: 'Buy or sell' }).getByRole('button', { name: 'Buy', exact: true }).click();
    await page.getByRole('checkbox', { name: 'Keep a stock' }).check();
    await page.getByRole('spinbutton', { name: 'Keep at least this much Coal' }).fill('100');
    await expect(page.getByTestId('market-keep-forecast')).toContainText('This turn:');
    await page.getByTestId('market-keep').scrollIntoViewIfNeeded();
    await fits(page);
    await shot(page, size, 'empire-trade-keep-stock');
    await page.getByRole('button', { name: 'All materials' }).click();
    await expect(page.getByTestId('trade-good-Coal')).toContainText('Keeps at least 100');
    await shot(page, size, 'empire-trade-rule-in-list');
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

  test('offers both ways with two empires of a long name', async ({ page }) => {
    await openEmpire(page, 'trade-t120', 120);
    await changeView(page, (v) => {
      for (const p of v.players.slice(1, 3)) p.faction = 'Switzerland';
      const offer = { kind: 'Trade', gold_per_turn: 0, respond_by: 122 };
      v.diplomacy.proposals = [
        { ...offer, id: 901, from: 1, to: 0, proposer: 1, members: [0, 1], needs: [0], gold: 40, resources: [{ resource: 'Coal', amount: -10 }] },
        { ...offer, id: 902, from: 0, to: 2, proposer: 0, members: [0, 2], needs: [2], gold: -60, resources: [{ resource: 'Iron', amount: 20 }] },
      ] as never;
      for (const accept of [true, false]) v.diplomacy.actions.push({ order: { type: 'RespondToProposal', proposal: 901, accept }, effective_turn: 121, cost: 0, blocked_reason: null } as never);
      v.diplomacy.actions.push({ order: { type: 'WithdrawProposal', proposal: 902 }, effective_turn: 121, cost: 0, blocked_reason: null } as never);
    });
    await section(page, 'Trade');
    await expect(page.getByTestId('waiting-trades')).toContainText('Switzerland');
    // The offer keeps 20 of the 160 Iron: the list and the top bar say the same.
    await expect(page.getByTestId('trade-good-Iron').locator('td').first()).toHaveText('140');
    await expect(page.getByTestId('supply-Iron')).toHaveText('140');
    await fits(page);
    await shot(page, size, 'empire-trade-offers');
    await section(page, 'Diplomacy');
    await fits(page);
    await shot(page, size, 'empire-diplomacy-offers');
    // An answer the game refuses is red, its reason too.
    await page.evaluate(() => { const g = (window as unknown as { legatum: typeof useGame }).legatum, s = g.getState();
      g.setState({ orders: s.orders.map((o, i) => (i === s.seat ? [{ type: 'RespondToProposal', proposal: 901, accept: true }] : o)), errors: s.errors.map((e, i) => (i === s.seat ? [{ index: 0, message: 'You have no Coal to spare.' }] : e)) }); });
    const red = await page.evaluate(() => { const e = document.body.appendChild(document.createElement('i')); e.style.color = 'var(--bad)'; const { color } = getComputedStyle(e); e.remove(); return color; });
    await expect(page.getByTestId('answer-row').getByTestId('diplomacy-queued')).toHaveCSS('color', red);
    await fits(page);
    await shot(page, size, 'empire-diplomacy-refused');
    await page.evaluate(() => { const g = (window as unknown as { legatum: typeof useGame }).legatum, s = g.getState(); g.setState({ orders: s.orders.map(() => []), errors: s.errors.map(() => []) }); });
    await page.getByTestId('met-empire').first().click();
    await fits(page);
    await shot(page, size, 'empire-diplomacy-offer');

    // An offer that promises nearly all your Gold, and some that runs for turns.
    await changeView(page, (v) => {
      v.diplomacy.proposals = [{ id: 903, kind: 'Trade', from: 0, to: 1, proposer: 0, members: [0, 1], needs: [1], respond_by: 122, gold: 6180, gold_per_turn: 6, resources: [{ resource: 'Iron', amount: 20 }, { resource: 'Machines', amount: -10 }] }] as never;
    });
    await expect(page.locator('.ep-body')).toContainText('a turn for 30 turns, and get 10 Machines.');
    await fits(page);
    await shot(page, size, 'empire-diplomacy-terms');
    await section(page, 'Trade');
    await page.getByTestId('trade-good-Iron').click();
    await expect(page.locator('.ep-body')).toContainText('20 promised in offers.');
    // An empire pays more than the market for it, so its page opens on selling.
    await page.getByRole('group', { name: 'Buy or sell' }).getByRole('button', { name: 'Buy', exact: true }).click();
    await expect(page.locator('.ep-body')).toContainText('This may leave too little Gold for an offer you made.');
    await fits(page);
    await shot(page, size, 'empire-trade-warning');
  });

  test('a late game with six empires met, two of one people', async ({ page }) => {
    await openEmpire(page, 'p892-race-panel-t203', 203);
    await section(page, 'Diplomacy');
    await expect(page.getByTestId('met-empire')).toHaveCount(6);
    await fits(page);
    await shot(page, size, 'empire-diplomacy-late');
  });
});
