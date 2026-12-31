// The world market at both window sizes: a purchase, one its limit cuts short and what the report offers, a sale, and
// the standing rule.
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { dismissInterstitials, shownReport } from './turnActions';
import { coreFixture } from '../src/test/coreFixture';
import { marketState } from '../src/test/marketState';

const SHOTS = process.env.LEGATUM_SHOTS;
/** Every other advisor lesson (`DISCOVERY_IDS`, whose module needs the app's bundler), so selling is the one left. */
const LESSONS_BEFORE_MARKET = [
  'campaigns', 'cityAutomation', 'provinceFocus', 'autoExplore', 'tileImprovements', 'productionQueue', 'heal',
  'autoFire', 'modernize', 'airOperations', 'airHeal', 'teamPing', 'siege', 'projects', 'mapYields', 'tableView',
  'cities', 'diplomacy', 'deals', 'quickTrade', 'foodTrade', 'foodSharing', 'egyptGrow', 'pillage', 'promotion',
  'renameVeteran', 'rivers', 'alpinePasses', 'breachWalls', 'harrying', 'coalition', 'waypoints', 'stockpiles',
  'worksReserve', 'recursiveAiAgain',
];

for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  const shot = async (page: Page, name: string) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}-${width}x${height}.png`, animations: 'disabled' }); };
  test(`the world market: buy, a short order, sell and the standing rule (${width}×${height})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await openGame(page, coreFixture(marketState()), { turn: 120, waitTurn: false });

    // One click from a material's chip.
    await page.locator('.supply-iron').first().click();
    const link = page.getByTestId('stockpile-buy-Iron');
    await expect(link).toBeVisible();
    await expect(page.getByTestId('stockpile-sell-Iron')).toBeVisible();
    await shot(page, 'chip');
    await link.click();
    const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
    await expect(panel.getByRole('tab', { name: 'World market' })).toHaveAttribute('aria-selected', 'true');
    await expect(panel.getByTestId('market-row-Iron').getByRole('button')).toHaveAttribute('aria-pressed', 'true');

    // A purchase whose limit is too low says so before it is given.
    await panel.getByTestId('market-row-Machines').click();
    const amount = panel.getByRole('spinbutton', { name: 'Machines to buy' });
    await amount.fill('100');
    await expect(panel.getByTestId('market-forecast')).toContainText('Buys 100 Machines for about');
    await expect(panel.getByRole('button', { name: 'Buy 100 Machines' })).toBeInViewport({ ratio: 1 });
    await shot(page, 'buy');
    await panel.getByRole('button', { name: 'Get all 100' }).click();
    await shot(page, 'buy-get-all');
    await panel.getByRole('spinbutton', { name: 'Most Gold you’ll pay' }).fill('1500');
    await expect(panel.getByTestId('market-forecast')).toContainText('of the 100 Machines');
    await shot(page, 'buy-short');
    await panel.getByRole('button', { name: /^Buy about \d+ Machines$/ }).click();
    await expect(panel.getByTestId('market-ordered')).toContainText(/Ordered: about\s+\d+ of\s+100/);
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

    // The material's chip names both sales, and only the one by hand comes off what is free.
    await page.locator('.supply-iron').first().click();
    const tip = page.getByTestId('stockpile-tip-Iron');
    await expect(tip.getByTestId('stockpile-rule-sale')).toBeInViewport({ ratio: 1 });
    await expect(tip.getByTestId('stockpile-rule-sale')).toHaveText(/^Your market rule will sellabout \d+$/);
    await expect(tip).toContainText('Selling this turn−30');
    await shot(page, 'chip-with-rule');
    await page.locator('.supply-iron').first().click();
    await expect(tip).toHaveCount(0);

    // The Gold breakdown counts what the rule sells, but not the sale by hand.
    await page.locator('.gold-stat').click();
    await expect(page.locator('.bd-row', { hasText: 'Iron sales' })).toBeInViewport({ ratio: 1 });
    await expect(page.getByTestId('sales-note')).toBeInViewport({ ratio: 1 });
    await expect(page.getByTestId('desert-note')).toBeInViewport({ ratio: 1 });
    await shot(page, 'gold-breakdown');
    await page.locator('.gold-stat').click();
    await expect(page.getByTestId('sales-note')).toHaveCount(0);

    // This Turn names the short order; See why opens the report, and its button leads back with the rest filled in.
    await page.evaluate(() => (window as unknown as { legatum: { getState(): { toggleReady(): Promise<void> } } }).legatum.getState().toggleReady());
    await expect(page.getByTestId('urgent-news')).toContainText(/Bought\s+\d+\s+of\s+100\s+Machines/, { timeout: 60_000 });
    await shownReport(page);
    const more = page.getByTestId('report-buy-more');
    await expect(more).toBeVisible({ timeout: 60_000 });
    await more.scrollIntoViewIfNeeded();
    await expect(more.locator('..')).toContainText(/You got only\s+\d+\s+of\s+100/);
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
  await expect(page.getByTestId('stockpile-buy-Iron')).toHaveCount(0);
  await page.evaluate(() => (window as unknown as { legatum: { getState(): { set(s: object): void } } }).legatum.getState().set({ diplomacyOpen: true, diplomacyTab: 'market' }));
  await expect(page.getByRole('tab', { name: 'Empires' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByRole('tab', { name: 'World market' })).toHaveCount(0);
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/inca-1000x600.png`, animations: 'disabled' });
});

type Store = { legatum: { getState(): { views: { cities: { id: number; owner: number; detail?: { options: { item: { kind: string }; buy_cost: number | null; buy_blocker?: string | null }[] } }[] }[]; orders: object[][]; editOrders(f: (o: object[]) => object[]): void; set(s: object): void } } };
for (const [width, height] of [[1440, 900], [1000, 600]] as const) test(`a purchase that another order shrinks says so at once and before the turn ends (${width}×${height})`, async ({ page }) => {
  const shot = async (name: string) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}-${width}x${height}.png`, animations: 'disabled' }); };
  await page.setViewportSize({ width, height });
  await openGame(page, coreFixture(marketState({ change: (s) => { s.players[0]!.gold = 3_700; } })), { turn: 120, waitTurn: false });
  await page.evaluate(() => (window as unknown as Store).legatum.getState().set({ diplomacyOpen: true, diplomacyTab: 'market', marketDraft: { kind: 'Machines' } }));
  const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
  await panel.getByRole('spinbutton', { name: 'Machines to buy' }).fill('100');
  await panel.getByRole('button', { name: 'Get all 100' }).click();
  await panel.getByRole('button', { name: 'Buy 100 Machines' }).click();
  await page.keyboard.press('Escape');
  await expect(panel).toBeHidden();
  await page.evaluate(() => {
    const s = (window as unknown as Store).legatum.getState();
    const item = s.views[0]!.cities.find((c) => c.owner === 0)!.detail!.options.filter((o) => o.item.kind === 'Building' && !o.buy_blocker && (o.buy_cost ?? 0) > 300)
      .sort((a, b) => a.buy_cost! - b.buy_cost!)[0]!.item;
    s.editOrders((os) => [...os, { type: 'BuyItem', city: 0, item }]);
  });
  await expect(page.locator('.decision-notice')).toContainText('Your order for 100 Machines will now get only about');
  await expect(page.locator('[data-testid=market-alerts], [data-testid=desk-market-alert]').first()).toBeVisible();
  await shot('shrunk-notice');
  await page.evaluate(() => { const s = (window as unknown as Store).legatum.getState(); s.set({ notice: null, endTurnConfirmation: { seat: 0, view: s.views[0], orders: s.orders[0] } }); });
  await expect(page.getByTestId('end-turn-market')).toContainText('of the 100 Machines');
  await shot('end-turn-check');
});

/** Whether the ring's left edge can be seen, at a point that lies inside `within`; else what is wrong. */
const ringSeen = (page: Page, within?: string) => page.evaluate((within) => {
  const ring = document.querySelector<HTMLElement>('[data-testid=advisor-ring]');
  if (!ring) return 'no ring';
  const r = ring.getBoundingClientRect(), x = r.left + 2, y = r.top + r.height / 2;
  const box = within ? document.querySelector(within)?.getBoundingClientRect() : null;
  if (within && !(box && x > box.left && x < box.right && y > box.top && y < box.bottom)) return 'the point is outside the tip';
  ring.style.pointerEvents = 'auto';
  const top = document.elementFromPoint(x, y);
  ring.style.pointerEvents = '';
  return top === ring ? 'seen' : `under ${top?.className}`;
}, within);

test('the lesson on selling rings the chip, then the button in its open tip', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 600 });
  // Still: at the top of its swell the ring reaches past the tip, where nothing could cover it.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const seenHints = ['welcome', 'report', 'howToWin', 'researchQueue', ...LESSONS_BEFORE_MARKET];
  await openGame(page, coreFixture(marketState()), { turn: 120, waitTurn: false, hints: true, seenHints });
  const card = page.getByTestId('advisor');
  await expect(async () => {
    await page.evaluate(() => (window as unknown as { legatum: { getState(): { select(s: null): void } } }).legatum.getState().select(null));
    if (await card.getAttribute('data-advisor-id', { timeout: 1_000 }) !== 'market') await card.getByRole('button', { name: /^(Got it|Not now)/ }).first().click({ timeout: 1_000 });
    await expect(card).toHaveAttribute('data-advisor-id', 'market', { timeout: 500 });
  }).toPass({ timeout: 30_000 });
  await expect(card).toContainText('Step 1 of 2');
  await expect.poll(() => ringSeen(page)).toBe('seen');
  await page.locator('.supply-iron').click();
  await expect(card).toContainText('Click Sell Iron.');
  await expect.poll(() => ringSeen(page, '.tip-pinned')).toBe('seen');
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/lesson-ring-1000x600.png` });
  // The lesson's button opens the form that sells.
  await page.getByTestId('stockpile-sell-Iron').click();
  await expect(page.getByRole('spinbutton', { name: 'Iron to sell' })).toBeVisible();
});

for (const [name, two, trade, unpaid, quiet] of [['three alerts and no news', false, true, true, true], ['three alerts and more news', true, true, true, false], ['two alerts and more news', true, true, false, false], ['two alerts and one piece of news', false, true, false, false], ['one alert and one piece of news', false, false, false, false]] as const) test(`the console keeps its words apart with ${name}`, async ({ page }) => {
  const shot = async (state: string) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/desk-${unpaid ? 'three' : trade ? 'two' : 'one'}-alert-${quiet ? 'no-news-' : two ? '' : 'one-news-'}${state}1000x600.png`, animations: 'disabled' }); };
  await page.setViewportSize({ width: 1000, height: 600 });
  await openGame(page, coreFixture(marketState()), { turn: 120, waitTurn: false, url: '/?client=wasm&desk=1' });
  const buy = (kind: string, amount: number, max_gold: number) => ({ type: 'MarketBuy', kind, amount, max_gold });
  await page.evaluate((orders) => {
    const s = (window as unknown as { legatum: { getState(): { editOrders(f: (o: object[]) => object[]): void; toggleReady(): Promise<void> } } }).legatum.getState();
    s.editOrders((os) => [...os, ...orders]);
    void s.toggleReady();
  }, [buy('Machines', 100, 1_500), ...(two ? [buy('Steel', 90, 50)] : [])]);
  await expect(page.getByTestId('desk-urgent-news')).toBeVisible({ timeout: 60_000 });
  await dismissInterstitials(page);
  // Render only: a report with nothing urgent in it.
  if (quiet) await page.evaluate(() => {
    const s = (window as unknown as { legatum: { getState(): { report: { lines: { urgent?: object }[][] }; set(s: object): void } } }).legatum.getState();
    s.set({ report: { ...s.report, lines: s.report.lines.map((lines) => lines.map((l) => ({ ...l, urgent: undefined }))) } });
  });
  // Render only: a running deal whose road is blocked, and a Peace payment that has just come up short.
  await page.evaluate(([order, trade, unpaid]) => {
    const s = (window as unknown as { legatum: { getState(): { views: { me: number; turn: number; diplomacy: object }[]; set(s: object): void; editOrders(f: (o: object[]) => object[]): void } } }).legatum.getState();
    const views = structuredClone(s.views);
    if (trade) Object.assign(views[0]!.diplomacy, { blocked_partners: [1], gpt_deals: [{ from: 1, to: 0, gold_per_turn: 6, turns_left: 9 }] });
    if (unpaid) Object.assign(views[0]!.diplomacy, { concessions: [{ proposal: 0, payer: 1, recipient: views[0]!.me, signed_turn: views[0]!.turn - 2, gold: 0, resource: { resource: 'Iron', amount: 6 }, returned: [], paid: [6, 2] }] });
    s.set({ views });
    s.editOrders((os) => [...os, order]);
  }, [buy('Machines', 100, 1_500), trade, unpaid] as const);
  await expect(page.getByTestId('desk-market-alert')).toBeVisible();
  await expect(page.getByTestId('desk-urgent-news')).toHaveCount(quiet ? 0 : 1);
  // With no news to open the report from, the report's own button stays.
  if (quiet) await expect(page.locator('.d-tools .last-turn')).toBeInViewport({ ratio: 1 });
  await expect(page.getByTestId('desk-market-alert')).toHaveText(/≈\d+\sof\s100 Machines$/);
  await expect(page.getByRole('button', { name: /^Cut short: about \d+ of 100 Machines$/ })).toBeVisible();
  await expect(page.getByTestId('desk-trade-alert')).toHaveCount(trade ? 1 : 0);
  await expect(page.getByTestId('desk-payment-alert')).toHaveCount(unpaid ? 1 : 0);
  await expect(page.getByTestId('desk-urgent-more')).toHaveCount(two && !unpaid ? 1 : 0);
  await expect(page.locator('.d-chips > .d-more')).toBeVisible();
  /** Chips and buttons of the console that lie over each other, or out of the console. */
  const clashes = () => page.evaluate(() => {
    const console = document.querySelector('.d-console')!.getBoundingClientRect();
    const boxes = [...document.querySelectorAll('.d-chip, .d-more, .d-tools button, .d-tools .ping-hint, .d-turnbox')].map((el) => ({ name: el.textContent, r: el.getBoundingClientRect() })).filter((b) => b.r.width);
    return [...boxes.filter((b) => b.r.top < console.top - 1.5 || b.r.bottom > console.bottom + 1.5).map((b) => `${b.name} is outside`),
      ...boxes.flatMap((a, i) => boxes.slice(i + 1).filter((b) => a.r.left < b.r.right - 1.5 && a.r.right > b.r.left + 1.5 && a.r.top < b.r.bottom - 1.5 && a.r.bottom > b.r.top + 1.5).map((b) => `${a.name} / ${b.name}`))];
  });
  expect(await page.getByTestId('desk-market-alert').locator('b').evaluate((b) => b.scrollHeight - b.clientHeight), 'the whole name fits').toBeLessThanOrEqual(1);
  await shot('');
  expect(await clashes()).toEqual([]);

  // Render only: a human teammate, who has just pinged. Their button is nowhere else, so it keeps its place.
  await page.evaluate(() => {
    const s = (window as unknown as { legatum: { getState(): { views: { team: number; turn: number; players: object[] }[]; set(s: object): void } } }).legatum.getState();
    const views = structuredClone(s.views), view = views[0]!;
    Object.assign(view.players[2]!, { team: view.team, is_human: true });
    s.set({ views, canPing: () => true, pings: [{ from: 2, team: view.team, hex: { q: 6, r: 5 }, turn: view.turn, seq: 1 }] });
  });
  await expect(page.getByTestId('ping-go')).toBeInViewport({ ratio: 1 });
  await expect(page.getByTestId('ping-button')).toBeInViewport({ ratio: 1 });
  await shot('ping-');
  expect(await clashes()).toEqual([]);
  /** The room between the last chip and the links and Ping, and how far any of those (or a key hint) sticks out of their column. */
  const [gap, past] = await page.evaluate(() => {
    const tools = document.querySelector('.d-tools')!.getBoundingClientRect(), parts = [...document.querySelectorAll('.d-tools button, .d-tools .kbd')].map((el) => el.getBoundingClientRect()).filter((r) => r.width);
    return [Math.min(...parts.map((r) => r.left)) - document.querySelector('.d-chips > .d-more')!.getBoundingClientRect().right, Math.max(...parts.map((r) => Math.max(tools.left - r.left, r.right - tools.right)))];
  });
  expect(gap, 'room beside the last chip').toBeGreaterThanOrEqual(4);
  expect(past, 'nothing sticks out of the column').toBeLessThanOrEqual(0.5);
  expect(await page.getByTestId('ping-go').locator('span').last().evaluate((el) => el.getBoundingClientRect().height / parseFloat(getComputedStyle(el).lineHeight)), 'lines on the ping button').toBeLessThan(2.5);
  // In a wide window the links are there too.
  await page.setViewportSize({ width: 1440, height: 900 });
  await expect(page.getByTestId('desk-this-turn')).toBeVisible();
  expect(await clashes()).toEqual([]);
  await page.setViewportSize({ width: 1000, height: 600 });
  await page.getByTestId('ping-button').click();
  await expect(page.getByTestId('ping-hint')).toBeInViewport({ ratio: 1 });
  await expect(page.getByTestId('ping-go')).toBeInViewport({ ratio: 1 });
  await shot('pinging-');
  expect(await clashes()).toEqual([]);
});
