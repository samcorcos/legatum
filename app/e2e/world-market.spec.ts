// The world market at both window sizes: a purchase at the price shown, a sale, the two standing rules, the report and the news.
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { dismissInterstitials, shownReport } from './turnActions';
import { coreFixture } from '../src/test/coreFixture';
import { marketState } from '../src/test/marketState';
import { openDiplomacy, panel as sections, section } from './sections';

const SHOTS = process.env.LEGATUM_SHOTS;
/** The page of a material, from the list or from another one's page. */
async function material(page: Page, kind: string) {
  const back = sections(page).getByRole('button', { name: 'All materials' });
  if (await back.isVisible()) await back.click();
  await sections(page).getByTestId(`trade-good-${kind}`).click();
}
/** Every other advisor lesson (`DISCOVERY_IDS`, whose module needs the app's bundler), so selling is the one left. */
const LESSONS_BEFORE_MARKET = [
  'provinceFocus', 'joinProvince', 'autoExplore', 'tileImprovements', 'productionQueue', 'heal',
  'autoFire', 'modernize', 'airOperations', 'airHeal', 'teamPing', 'siege', 'projects', 'mapYields', 'tableView',
  'cities', 'diplomacy', 'deals', 'quickTrade', 'foodTrade', 'foodSharing', 'egyptGrow', 'pillage', 'promotion',
  'renameVeteran', 'rivers', 'alpinePasses', 'breachWalls', 'harrying', 'coalition', 'waypoints', 'stockpiles', 'works',
  'recursiveAiAgain', 'keepStock', 'marketNews',
];

for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  const shot = async (page: Page, name: string) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}-${width}x${height}.png`, animations: 'disabled' }); };
  test(`the world market: buy, sell and the standing rule (${width}×${height})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await openGame(page, coreFixture(marketState()), { turn: 120, waitTurn: false });

    // One click from a material's chip.
    await page.locator('.supply-iron').first().click();
    const link = page.getByTestId('stockpile-buy-Iron');
    await expect(link).toBeVisible();
    await expect(page.getByTestId('stockpile-sell-Iron')).toBeVisible();
    await shot(page, 'chip');
    await link.click();
    const panel = sections(page);
    await expect(panel.getByRole('heading', { name: 'Iron', exact: true })).toBeVisible();
    await expect(panel.getByRole('group', { name: 'Buy or sell' }).getByRole('button', { name: 'Buy', exact: true })).toHaveAttribute('aria-pressed', 'true');

    // The button says what the order costs, and past the most a turn the ticket says why it is refused.
    await material(page, 'Machines');
    const amount = panel.getByRole('spinbutton', { name: 'Machines to buy' });
    await amount.fill('51');
    await expect(panel.getByRole('alert')).toContainText('You can buy 1 to 50 Machines a turn.');
    await panel.getByRole('button', { name: '50, the most a turn' }).click();
    const buy = panel.getByRole('button', { name: /^Buy 50 Machines for [\d,]+ Gold$/ });
    await expect(buy).toBeInViewport({ ratio: 1 });
    await shot(page, 'buy');
    const paid = /for\s+([\d,]+)/i.exec(await buy.innerText())![1]!;
    await buy.click();
    await expect(panel.getByTestId('market-ordered')).toContainText(new RegExp(`Buying\\s+50\\s+Machines\\s+for\\s+${paid}\\s+Gold`));
    await shot(page, 'ordered');

    // A sale and the standing rule on another material.
    await material(page, 'Iron');
    await panel.getByRole('group', { name: 'Buy or sell' }).getByRole('button', { name: 'Sell' }).click();
    await panel.getByRole('spinbutton', { name: 'Iron to sell' }).fill('30');
    // A button that took another's place ignores clicks for a moment (`SWAP_MS`).
    await page.waitForTimeout(450);
    await panel.getByRole('button', { name: /^Sell 30 Iron for/ }).click();
    await expect(panel.getByTestId('market-ordered')).toContainText(/Selling\s+30\s+Iron/);
    await page.waitForTimeout(450);
    await panel.getByRole('checkbox', { name: 'Sell extra' }).check();
    await expect(panel.getByTestId('market-standing-forecast')).toContainText('This turn:');
    await shot(page, 'sell-and-rule');

    // The rule that keeps a stock says what it buys this turn.
    await material(page, 'Coal');
    await panel.getByRole('group', { name: 'Buy or sell' }).getByRole('button', { name: 'Buy' }).click();
    await page.waitForTimeout(450);
    await panel.getByRole('checkbox', { name: 'Keep a stock' }).check();
    await panel.getByRole('spinbutton', { name: 'Keep at least this much Coal' }).fill('100');
    await expect(panel.getByTestId('market-keep-forecast')).toContainText(/This turn:\s+\d+\s+Coal/);
    await expect(panel.getByTestId('market-keep-forecast')).toBeInViewport({ ratio: 1 });
    await shot(page, 'keep-rule');
    await page.keyboard.press('Escape');

    // The material's chip names both sales, and only the one by hand comes off what is free.
    await page.locator('.supply-iron').first().click();
    const tip = page.getByTestId('stockpile-tip-Iron');
    await expect(tip.getByTestId('stockpile-rule-sale')).toBeInViewport({ ratio: 1 });
    await expect(tip.getByTestId('stockpile-rule-sale')).toHaveText(/^Your market rule will sell\d+$/);
    await expect(tip).toContainText('Selling this turn−30');
    await shot(page, 'chip-with-rule');
    await page.locator('.supply-iron').first().click();
    await expect(tip).toHaveCount(0);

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

    // The news names who traded what; an empire you have not met has no name.
    await dismissInterstitials(page);
    await openDiplomacy(page);
    await section(page, 'Trade');
    await shot(page, 'after-trades');
    const list = panel.getByRole('button', { name: 'All materials' });
    if (await list.isVisible()) await list.click();
    await panel.getByRole('button', { name: 'News' }).click();
    await expect(panel.getByTestId('market-news')).toContainText(/Machines rose from [\d.]+ to [\d.]+ Gold\./);
    await expect(panel.getByTestId('market-news')).toContainText('You bought 50.');
    await shot(page, 'news');
  });
}

for (const [width, height] of [[1440, 900], [1000, 600]] as const) test(`a deal shows the market’s price for the same amount (${width}×${height})`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await openGame(page, coreFixture(marketState()), { turn: 120, waitTurn: false });
  await openDiplomacy(page);
  await section(page, 'Trade');
  await material(page, 'Machines');
  // An AI empire with plenty to spare names its price, and how it stands beside the market's.
  const rome = sections(page).locator('[data-testid="best-offer"], [data-testid="empire-price"]').filter({ hasText: 'Rome' });
  await expect(rome).toContainText(/Gold (less than|better than|worse than) the market|The same as the market/);
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/trade-${width}x${height}.png`, animations: 'disabled' });
  await page.evaluate((s) => (window as unknown as { legatum: { getState(): { set(s: object): void } } }).legatum.getState().set(s), { diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Trade', gold: 0, resources: [{ resource: 'Machines', amount: -30 }, { resource: 'Iron', amount: 20 }] } });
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
  await page.keyboard.press('Escape');
  await openDiplomacy(page);
  await section(page, 'Trade');
  const trade = sections(page).getByTestId('empire-trade');
  await expect(trade.getByTestId('trade-good-Iron')).toBeVisible();
  await expect(trade.getByRole('columnheader', { name: /^Price/ })).toHaveCount(0);
  await expect(trade.getByRole('button', { name: 'News' })).toHaveCount(0);
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/inca-1000x600.png`, animations: 'disabled' });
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

test('the surplus tip rings the chip, then the button in its open tip', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 600 });
  // Still: at the top of its swell the ring reaches past the tip, where nothing could cover it.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const seenHints = ['welcome', 'report', 'howToWin', 'researchQueue', ...LESSONS_BEFORE_MARKET];
  // Remove Berlin's Forge, keep Gold low so tip:gold doesn't claim the turn while Berlin is selected on load,
  // and stock 173 Niter (133 spare after offered builds, >= 200 Gold for 50).
  const state = marketState({ change: (s) => { s.cities[0]!.buildings = ['Workshop']; s.players[0]!.gold = 50; s.players[0]!.stock = { Niter: 173 }; } });
  // Pre-log mission:begin 5 turns ago (past TIP_GAP, within cooldown) so surplus is the active tip.
  await openGame(page, coreFixture(state), { turn: 120, waitTurn: false, hints: { enabled: true, seen: seenHints, tips: { 'mission:begin': 115, '#mission': 1 } } });
  const card = page.getByTestId('advisor');
  await expect(async () => {
    await page.evaluate(() => (window as unknown as { legatum: { getState(): { select(s: null): void } } }).legatum.getState().select(null));
    await expect(card).toHaveAttribute('data-advisor-id', 'tip:surplus:Niter', { timeout: 500 });
  }).toPass({ timeout: 30_000 });
  await expect(card).toContainText('Step 1 of 2');
  await expect.poll(() => ringSeen(page)).toBe('seen');
  await page.locator('.supply-niter').click();
  await expect(card).toContainText('Click Sell Niter.');
  await expect.poll(() => ringSeen(page, '.tip-pinned')).toBe('seen');
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/lesson-ring-1000x600.png` });
  // The tip's button opens the form that sells, and the card stays up pointing at Sell.
  await page.getByTestId('stockpile-sell-Niter').click();
  await expect(page.getByRole('spinbutton', { name: 'Niter to sell' })).toBeVisible();
  await expect(card).toHaveAttribute('data-advisor-id', 'tip:surplus:Niter');
});

for (const [name, news, unpaid] of [['two alerts and no news', 0, true], ['two alerts and more news', 2, true], ['one alert and more news', 2, false], ['one alert and one piece of news', 1, false]] as const) test(`the console keeps its words apart with ${name}`, async ({ page }) => {
  const shot = async (state: string) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/desk-${unpaid ? 'two' : 'one'}-alert-${news}-news-${state}1000x600.png`, animations: 'disabled' }); };
  await page.setViewportSize({ width: 1000, height: 600 });
  await openGame(page, coreFixture(marketState()), { turn: 120, waitTurn: false, url: '/?client=wasm&desk=1' });
  await page.evaluate(() => (window as unknown as { legatum: { getState(): { toggleReady(): Promise<void> } } }).legatum.getState().toggleReady());
  await expect(page.locator('.d-tools .last-turn')).toBeEnabled({ timeout: 60_000 });
  await dismissInterstitials(page);
  // Render only: news that needs you, a running deal whose road is blocked, and a Peace payment that has just come up short.
  await page.evaluate(([news, unpaid]) => {
    const s = (window as unknown as { legatum: { getState(): { report: { lines: { text?: string; urgent?: object }[][] }; views: { me: number; turn: number; diplomacy: object }[]; set(s: object): void } } }).legatum.getState();
    const lines = s.report.lines.map((of) => of.map((l) => ({ ...l, urgent: undefined as object | undefined })));
    for (let i = 0; i < news; i++) lines[0]!.push({ ...lines[0]![0]!, text: 'Your Scout stopped exploring', urgent: { kind: 'stopped', label: 'Scout stopped exploring' } });
    const views = structuredClone(s.views);
    Object.assign(views[0]!.diplomacy, { blocked_partners: [1], gpt_deals: [{ from: 1, to: 0, gold_per_turn: 6, turns_left: 9 }] });
    if (unpaid) Object.assign(views[0]!.diplomacy, { concessions: [{ proposal: 0, payer: 1, recipient: views[0]!.me, signed_turn: views[0]!.turn - 2, gold: 0, resource: { resource: 'Iron', amount: 6 }, returned: [], paid: [6, 2] }] });
    s.set({ views, report: { ...s.report, lines } });
  }, [news, unpaid] as const);
  await expect(page.getByTestId('desk-trade-alert')).toBeVisible();
  await expect(page.getByTestId('desk-urgent-news')).toHaveCount(news ? 1 : 0);
  // With no news to open the report from, the report's own button stays.
  if (!news) await expect(page.locator('.d-tools .last-turn')).toBeInViewport({ ratio: 1 });
  await expect(page.getByTestId('desk-payment-alert')).toHaveCount(unpaid ? 1 : 0);
  await expect(page.getByTestId('desk-urgent-more')).toHaveCount(news > 1 && !unpaid ? 1 : 0);
  await expect(page.locator('.d-chips > .d-more')).toBeVisible();
  /** Chips and buttons of the console that lie over each other, or out of the console. */
  const clashes = () => page.evaluate(() => {
    const console = document.querySelector('.d-console')!.getBoundingClientRect();
    const boxes = [...document.querySelectorAll('.d-chip, .d-more, .d-tools button, .d-tools .ping-hint, .d-turnbox')].map((el) => ({ name: el.textContent, r: el.getBoundingClientRect() })).filter((b) => b.r.width);
    return [...boxes.filter((b) => b.r.top < console.top - 1.5 || b.r.bottom > console.bottom + 1.5).map((b) => `${b.name} is outside`),
      ...boxes.flatMap((a, i) => boxes.slice(i + 1).filter((b) => a.r.left < b.r.right - 1.5 && a.r.right > b.r.left + 1.5 && a.r.top < b.r.bottom - 1.5 && a.r.bottom > b.r.top + 1.5).map((b) => `${a.name} / ${b.name}`))];
  });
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
