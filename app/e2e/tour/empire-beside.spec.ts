// The sections beside the map (issue 5068, #5368): two of them before the Industrial Age, all five on the 2D map after it, and the same for someone who watches.
// On the 2D map, so it needs no graphics card. `empire-beside-3d.spec.ts` has the 3D map.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { startOnline } from '../startOnline';
import { openSave, openSaveFile, readSaveFile } from '../autosave';
import { active, key, withMissions } from '../missionSave';
import { endPlanning } from '../turnActions';
import { clearOverlays } from '../../e2e-hosted/clearOverlays';
import type { PlayerView } from '../../src/types';
import { everyday } from './empireEveryday';
import { beginIndustrialAge, changeView } from './empireMap';
import { parkMouse, shot, SIZES, type GameWindow } from './helpers';

const url = '/?client=wasm';
const EARLY = ['p892-alliance-loop-t20', 20] as const, LATE = ['trade-t120', 120] as const;
async function open(page: Page, [save, turn]: readonly [string, number], more = '', hints = {}) {
  await openSaveFile(page, `${save}.current.legatum.gz`, { waitTurn: turn, timeout: 90_000, url: url + more, ...hints });
  await clearOverlays(page);
}
const panel = (page: Page) => page.locator('.empire-panel');
const tabs = (page: Page) => page.locator('.ep-nav > [data-section]');
const tab = (page: Page, name: string) => page.locator(`.ep-nav > [data-section="${name}"]`).click();
const select = (page: Page, selection: { kind: 'unit' | 'city'; id: number } | null) => page.evaluate((to) => (window as unknown as GameWindow).legatum.getState().select(to), selection);
const orders = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat]!.map((o) => o.type); });
/** Nothing in the panel runs off its side, and it hides the small map and the race. */
async function stands(page: Page) {
  await expect(panel(page)).toHaveCSS('transform', 'matrix(1, 0, 0, 1, 0, 0)');
  expect(await page.locator('.ep-body').evaluate((b) => b.scrollWidth - b.clientWidth)).toBe(0);
  expect(await page.locator('.ep-nav').evaluate((n) => n.scrollWidth - n.clientWidth)).toBe(0);
  await expect(page.locator('.minimap')).toBeHidden();
  await expect(page.locator('.leader-ribbon-dock')).toHaveCount(0);
  await expect(page.locator('.turn-action-dock .cta')).toBeVisible();
}

/** Beside an empire's crest, every line of words starts where its name does. */
async function linedUp(page: Page) {
  const out = await page.locator('.ed-best > span, .ed-list > li > span:not(.ed-offer-top):has(> .empire-mark)').evaluateAll((all) => all.flatMap((e) => {
    const from = e.querySelector('b')!.getClientRects()[0]!.left;
    return [...e.childNodes].filter((n) => n.textContent!.trim() && !(n instanceof Element && n.matches('.empire-mark'))).flatMap((n) => {
      const r = document.createRange(); r.selectNodeContents(n);
      return [...r.getClientRects()].filter((c) => c.width > 2 && c.left < from - 1).map(() => n.textContent);
    });
  }));
  expect(out).toEqual([]);
}
/** The treasury next turn is what the top bar has: the Gold there, and its Gold per turn. */
async function goldAgrees(page: Page) {
  const num = (t: string) => Number(t.replace(/[^\d−-]/g, '').replace('−', '-'));
  const stat = page.locator('.topbar .gold-stat');
  await expect.poll(async () => {
    const [all, held] = [await stat.innerText(), await stat.locator('b').first().innerText()];
    return num(held) + num(/\(([^)]*)\)/.exec(all)![1]!) - num(await page.locator('.ed-gold b').innerText());
  }).toBe(0);
}

for (const size of SIZES) test.describe(`the sections beside the map ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(300_000);

  test('the Overview shows a mission under way, and with nine materials too', async ({ page }) => {
    const file = JSON.parse(readSaveFile('trade-t120.current.legatum.gz')) as { game: string };
    await openSave(page, JSON.stringify({ ...file, game: withMissions(file.game, 0, { [key(1, 1)]: active(0, 'Berlin', 4, [0, 0]) }, 5) }), { waitTurn: 120, timeout: 90_000, url });
    await clearOverlays(page);
    await select(page, null);
    await page.keyboard.press('c');
    await tab(page, 'Overview');
    const row = panel(page).getByTestId('side-mission-1-1');
    await expect(row).toBeVisible();
    await expect(row).toContainText(/\d of \d · Berlin/);
    await stands(page);
    await parkMouse(page);
    await shot(page, size, 'beside-mission-under-way');
    await changeView(page, (v) => {
      const like = v.stockpiles![0]!;
      v.stockpiles = (['Iron', 'Niter', 'Coal', 'Oil', 'Silicon', 'Steel', 'Munitions', 'Machines', 'Microchips'] as const)
        .map((kind, i) => ({ ...like, kind, revealed: true, held: i * 155, set_aside: 0, set_aside_by: [], income: { total: i % 4, parts: [] }, coming: [i % 4, 2 * (i % 4)], deposits: [] }));
    });
    await expect(page.locator('.ep-materials tbody tr')).toHaveCount(9);
    await expect(row).toBeVisible();
    expect(await page.locator('.ep-body').evaluate((b) => b.querySelector('.ep-materials')!.getBoundingClientRect().bottom - b.getBoundingClientRect().bottom)).toBeLessThanOrEqual(1);
    await shot(page, size, 'beside-mission-and-nine-materials');
    await row.click();
    await expect(page.getByRole('dialog')).toBeVisible();
  });

  test('before the Industrial Age: two sections, opened and closed by the player', async ({ page }) => {
    await open(page, EARLY);
    await changeView(page, (v) => { v.world_age = 2; });
    await select(page, null);
    await page.getByTestId('cities-button').click();
    await expect(tabs(page)).toHaveText([/^Cities/, /^Army/]);
    await stands(page);
    await parkMouse(page);
    await shot(page, size, 'beside-cities-early');
    await tab(page, 'Army');
    await stands(page);
    await shot(page, size, 'beside-army-early');

    // Choosing a unit there closes it.
    await page.locator('tbody .ea-name button').first().click();
    await page.locator('.ea-unit .ec-name > div > button').first().click();
    await expect(panel(page)).toBeHidden();
    await expect(page.locator('.unit-panel')).toBeVisible();
    await select(page, null);

    // A rival’s face opens it in Diplomacy.
    await page.locator('.lr-medallion[data-team]:not([data-mine]), .lr-medallion').nth(1).click();
    await expect(tabs(page)).toHaveText([/^Diplomacy/, /^Trade/]);
    await stands(page);
    await parkMouse(page);
    await shot(page, size, 'beside-rival-early');
    await page.getByRole('button', { name: /All empires/ }).click();
    await shot(page, size, 'beside-diplomacy-early');
    await tab(page, 'Trade');
    await stands(page);
    await shot(page, size, 'beside-trade-early');

    await page.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(panel(page)).toBeHidden();
    await expect(page.locator('.minimap')).toBeVisible();
    await expect(page.locator('.leader-ribbon-dock')).toBeVisible();
  });

  test('on the 2D map from the Industrial Age: all five', async ({ page }) => {
    await open(page, LATE);
    await beginIndustrialAge(page);
    await select(page, null);
    await page.keyboard.press('c');
    await expect(tabs(page)).toHaveText([/^Overview/, /^Cities/, /^Army/, /^Trade/, /^Diplomacy/]);
    await stands(page);
    for (const name of ['Cities', 'Overview', 'Army', 'Trade', 'Diplomacy']) {
      await tab(page, name);
      await stands(page);
      await parkMouse(page);
      await shot(page, size, `beside-${name.toLowerCase()}-late`);
    }
    await tab(page, 'Trade');
    await page.getByTestId('trade-good-Machines').click();
    await stands(page);
    await shot(page, size, 'beside-material-late');
    // Two empires of the longest name.
    await changeView(page, (v) => { for (const p of v.players.slice(1, 3)) p.faction = 'Switzerland'; });
    await page.getByRole('button', { name: /All materials/ }).click();
    // The list says by how much an empire's price beats selling to the market: its own price is what buying costs.
    await expect(page.getByTestId('trade-good-Steel').locator('.ed-notes .good')).toHaveText(/^Switzerland.* pays [\d,]+.*for 10, [\d,]+.*more than the market$/);
    await stands(page);
    await parkMouse(page);
    await shot(page, size, 'beside-trade-long-name');
    // A city told to make Gold counts at once, here as in the top bar.
    await goldAgrees(page);
    const before = await page.locator('.ed-gold b').innerText();
    await page.evaluate(() => { const g = (window as unknown as GameWindow).legatum, s = g.getState(), v = s.views![s.seat]!, city = v.cities.find((c) => c.owner === v.me && c.detail)!;
      g.setState({ orders: s.orders.map((o, i) => (i === s.seat ? [{ type: 'SetProduction', city: city.id, item: { kind: 'Project', project: 'Gold' } }] : o)) as never }); });
    await expect(page.locator('.ed-gold b')).not.toHaveText(before);
    await goldAgrees(page);
    await page.evaluate(() => { const g = (window as unknown as GameWindow).legatum, s = g.getState(); g.setState({ orders: s.orders.map(() => []) }); });
    await expect(page.locator('.ed-gold b')).toHaveText(before);
    await page.getByTestId('trade-good-Steel').click();
    await expect(page.getByTestId('best-offer')).toBeVisible();
    await linedUp(page);
    await shot(page, size, 'beside-material-long-name');
    await page.getByRole('button', { name: /All materials/ }).click();
    await page.getByTestId('trade-good-Steel').click();
    // A build that waits in a city takes its Steel when the turn ends, and the page says so beside what is free.
    await changeView(page, (v) => {
      const city = v.cities.find((c) => c.owner === v.me && c.detail && !c.detail.resistance)!, knight = { kind: 'Unit', unit: 'Knight' } as const;
      Object.assign(city.detail!, { producing: null, production_queue: [knight] });
      v.stock_plan!.cities = [...v.stock_plan!.cities.filter((c) => c.id !== city.id), { id: city.id, buildings: [], converting: false, next: [{ costs: [{ kind: 'Steel', amount: 10 }], start: 'Ready', makes: null }] }];
    });
    await expect(page.getByTestId('builds-take')).toHaveText(/^Waiting builds will take \d+\.$/);
    await page.getByTestId('builds-take').scrollIntoViewIfNeeded();
    await stands(page);
    await shot(page, size, 'beside-material-builds-take');
    await tab(page, 'Cities');
    await page.getByTestId('empire-city').first().locator('button').first().click();
    await expect(page.locator('.city-panel')).toBeVisible();
    await expect(panel(page)).toBeVisible();
    await shot(page, size, 'beside-city-open-late');
    await page.keyboard.press('Escape');
    await expect(panel(page)).toBeHidden();
    await expect(page.locator('.city-panel')).toBeVisible();
  });

  test('the advisor stands clear of every column of a table, with a unit open', async ({ page }) => {
    await open(page, LATE, '', { hints: true, seenHints: ['welcome', 'report'] });
    await beginIndustrialAge(page);
    const unit = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!; return v.units.find((u) => u.owner === v.me && u.military && u.moves_left > 0)!.id; });
    await select(page, { kind: 'unit', id: unit });
    await page.keyboard.press('c');
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await page.getByRole('button', { name: 'All columns' }).click();
    await page.getByRole('button', { name: 'Close', exact: true }).click();
    await select(page, { kind: 'unit', id: unit });
    await page.keyboard.press('c');
    const card = page.getByTestId('advisor');
    const names = '.empire-panel :is(.ep-nav > button, .ec-name button, .ea-name button)';
    for (const width of size.width === 1000 ? [1000, 1279, 1280] : [1440]) {
      await page.setViewportSize({ width, height: width === 1000 ? 600 : width === 1440 ? 900 : 720 });
      for (const name of ['Cities', 'Army']) {
        await tab(page, name);
        await expect(panel(page)).toHaveCSS('width', width < 1280 ? '352px' : '560px');
        await expect(page.locator('.unit-panel')).toBeVisible();
        await expect(card).toBeVisible();
        await page.waitForTimeout(1800);
        await parkMouse(page);
        await shot(page, size, `beside-advisor-${name.toLowerCase()}-${width}`);
        const [a, p] = [(await card.boundingBox())!, (await panel(page).boundingBox())!];
        expect(a.x + a.width, `${name} at ${width}`).toBeLessThanOrEqual(p.x);
        expect(await page.locator(names).evaluateAll((all) => all.filter((b) => {
          const r = b.getBoundingClientRect(), at = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
          return at?.closest('[data-testid="advisor"], .advisor-figure');
        }).length)).toBe(0);
      }
    }
    // The unit closed, every column is back.
    await page.setViewportSize({ width: size.width, height: size.height });
    await select(page, null);
    await expect(panel(page)).toHaveCSS('width', '560px');
    // A city beside every column, and the advisor speaking.
    if (size.width > 1280) return;
    await page.setViewportSize({ width: 1280, height: 720 });
    await tab(page, 'Cities');
    await page.getByTestId('empire-city').first().locator('button').first().click();
    await expect(page.locator('.city-panel')).toBeVisible();
    await expect(panel(page)).toHaveCSS('width', '560px');
    await page.waitForTimeout(1800);
    await shot(page, size, 'beside-advisor-city-1280');
    if (await card.isVisible()) expect((await card.boundingBox())!.x + (await card.boundingBox())!.width).toBeLessThanOrEqual((await panel(page).boundingBox())!.x);
  });

  test.describe('on a touch screen', () => {
    test.use({ hasTouch: true });
    test('five sections with a large mark on each fit beside the close button', async ({ page }) => {
      await open(page, LATE);
      await beginIndustrialAge(page);
      await select(page, null);
      await page.getByTestId('cities-button').click();
      await expect(tabs(page)).toHaveCount(5);
      expect(await page.evaluate(() => matchMedia('(pointer: coarse)').matches)).toBe(true);
      await tabs(page).evaluateAll((all) => all.forEach((b) => {
        const n = { Cities: '12', Army: '24', Diplomacy: '3' }[(b as HTMLElement).dataset.section!];
        b.querySelector('.ep-count')?.remove();
        if (n) b.append(Object.assign(document.createElement('b'), { className: 'ep-count', textContent: n }));
      }));
      await stands(page);
      const [nav, close] = await Promise.all([page.locator('.ep-nav').boundingBox(), page.locator('.ep-close').boundingBox()]);
      expect(close!.x + close!.width).toBeLessThanOrEqual(nav!.x + nav!.width);
      await shot(page, size, 'beside-five-touch');
    });
  });

  test('the market’s news in Trade, a material’s latest trades, and every rule in its row', async ({ page }) => {
    await open(page, LATE, '', { hints: true, seenHints: ['welcome', 'report', 'howToWin'] });
    await changeView(page, (v) => {
      v.world_age = 5;
      const turn = v.turn, [rival, other] = v.players.filter((p) => p.id !== v.me).map((p) => p.id);
      const say = (kind: string, news: unknown[]) => { v.market!.find((m) => m.kind === kind)!.news = news as never; };
      say('Iron', [{ turn: turn - 1, from: 460, to: 507, trades: [[rival, 50], [v.me, -5]] }, { turn: turn - 3, from: 455, to: 460, trades: [[null, 10]] }, { turn: turn - 4, from: 480, to: 455, trades: [[other, -40]] }, { turn: turn - 9, from: 470, to: 480, trades: [[rival, 10]] }]);
      say('Coal', [{ turn: turn - 1, from: 620, to: 600, trades: [[other, -20]] }]);
    });
    await select(page, null);
    await page.evaluate(() => { const g = (window as unknown as GameWindow).legatum, s = g.getState();
      const mine = [{ type: 'SetStandingBuy', kind: 'Coal', rule: { keep: 100, price: 9 } }, { type: 'SetSellAbove', kind: 'Coal', above: 150 }, { type: 'SetStandingBuy', kind: 'Steel', rule: { keep: 40, price: 20 } }];
      g.setState({ orders: s.orders.map((o, i) => (i === s.seat ? mine : o)) as never, errors: s.errors.map((e, i) => (i === s.seat ? [{ index: 2, message: 'Not now.' }] : e)) }); });
    await page.getByTestId('cities-button').click();
    await tab(page, 'Trade');
    await stands(page);
    await expect(page.getByTestId('trade-good-Coal')).toContainText('Keeps at least 100');
    await expect(page.getByTestId('trade-good-Coal')).toContainText('Sells above 150');
    await expect(page.getByTestId('trade-good-Steel').locator('.ed-notes .bad')).toHaveText('Can’t keep at least 40');
    await expect(page.getByTestId('trade-good-Steel').locator('.ed-notes .bad')).toHaveCSS('color', 'rgb(163, 57, 42)');
    await page.waitForTimeout(1200);
    await parkMouse(page);
    await shot(page, size, 'beside-trade-three-figures');
    // A dot stands between marks, never between the two amounts of one: "·18 more" reads like a minus.
    expect(await page.locator('.ed-notes td > span *').evaluateAll((all) => all.filter((e) => getComputedStyle(e, '::before').content !== 'none').map((e) => e.textContent))).toEqual([]);
    await goldAgrees(page);
    // An offer after two marks starts its own line, so its price is never split from its name.
    const offer = page.locator('.ed-notes span + .good').first();
    if (await offer.count()) {
      const [before, line] = await offer.evaluate((e) => [e.previousElementSibling!.getBoundingClientRect().bottom, e.getBoundingClientRect().top]);
      expect(line).toBeGreaterThanOrEqual(before! - 1);
    }
    await page.getByRole('button', { name: 'News', exact: true }).click();
    await stands(page);
    await expect(page.getByTestId('market-news').locator('li')).toHaveCount(5);
    await shot(page, size, 'beside-trade-news');
    await page.getByRole('button', { name: /All materials/ }).click();
    await page.getByTestId('trade-good-Machines').click();
    await page.getByRole('group', { name: 'Buy or sell' }).getByRole('button', { name: 'Buy', exact: true }).click();
    await expect(page.getByTestId('best-offer')).toBeVisible();
    await expect(page.getByTestId('market-order')).toBeInViewport({ ratio: 1 });
    await shot(page, size, 'beside-trade-material-buy-best');
    await page.getByRole('button', { name: /All materials/ }).click();
    await page.getByTestId('trade-good-Iron').click();
    // With a Best empire offer showing, the world market's Buy and Sell buttons still stay fully in view at 1000×600 (#5361).
    await expect(page.getByTestId('market-order')).toBeInViewport({ ratio: 1 });
    await page.getByRole('group', { name: 'Buy or sell' }).getByRole('button', { name: 'Sell', exact: true }).click();
    await expect(page.getByTestId('best-offer')).toBeVisible();
    await expect(page.getByTestId('market-order')).toBeInViewport({ ratio: 1 });
    await shot(page, size, 'beside-trade-material-sell-best');
    await page.getByRole('group', { name: 'Buy or sell' }).getByRole('button', { name: 'Buy', exact: true }).click();
    await expect(page.getByTestId('market-order')).toBeInViewport({ ratio: 1 });
    const latest = page.getByTestId('market-latest');
    await expect(latest.locator('p')).toHaveCount(3);
    await shot(page, size, 'beside-trade-material');
    await latest.scrollIntoViewIfNeeded();
    await stands(page);
    await shot(page, size, 'beside-trade-latest');
    // War declared, on the rival's own page: a note that stands alone has no mark before it.
    await page.evaluate(() => { const g = (window as unknown as GameWindow).legatum, s = g.getState(), v = s.views![s.seat]!;
      const war = v.diplomacy.actions.find((a) => a.order.type === 'DeclareWar' && !a.blocked_reason)!.order as { against: number };
      g.setState({ orders: s.orders.map((o, i) => (i === s.seat ? [war] : o)) as never, errors: s.errors.map(() => []), diplomacyTeam: war.against }); });
    await tab(page, 'Diplomacy');
    const note = page.locator('.ed .for-you-line.note').filter({ hasText: 'War starts now.' });
    await expect(note).toBeVisible();
    await expect(note.locator('.for-you-mark')).toBeHidden();
    await note.scrollIntoViewIfNeeded();
    await shot(page, size, 'beside-war-declared');
  });

  test('a price each turn has its total, beside the longest name and every relation', async ({ page }) => {
    await open(page, LATE);
    await beginIndustrialAge(page);
    // An income to promise from, and an empire that takes 5 Gold a turn: nobody in this save has Gold a turn to spare.
    await changeView(page, (v) => {
      for (const p of v.players) if (p.id !== v.me) p.faction = 'Switzerland';
      v.economy.gold_per_turn.total = 40; v.diplomacy.offer_gpt_cap = 40;
    });
    await page.evaluate(() => { const { client } = (window as unknown as GameWindow).legatum.getState();
      Object.assign(client as object, { dealQuote: (_me: number, _to: number, _kind: string, gpt = 0) => ({ status: 'done', value: { gold: 80 - 16 * gpt, acceptable: true, affordable: true } }) }); });
    await select(page, null);
    await page.keyboard.press('c');
    await tab(page, 'Trade');
    await page.getByTestId('trade-good-Machines').click();
    await page.getByRole('button', { name: /^Gold a turn/ }).click();
    const prices = page.getByTestId('trade-empires');
    await page.getByRole('group', { name: 'Buy or sell' }).getByRole('button', { name: 'Buy', exact: true }).click();
    await expect(prices).toContainText(/Asks 5.*a turn, 150.*over 30 turns/);
    await stands(page);
    const cut = await page.getByTestId('empire-price').evaluateAll((all) => all.filter((li) => !li.querySelector('.empire-relation')
      || [...li.querySelectorAll('*')].some((e) => e.getBoundingClientRect().right > li.getBoundingClientRect().right + 1)).map((li) => li.textContent));
    expect(cut).toEqual([]);
    await linedUp(page);
    await prices.scrollIntoViewIfNeeded();
    await parkMouse(page);
    await shot(page, size, 'beside-material-each-turn');
    // Both empires in the list: the mark after the longer name wraps, and lines up with it.
    await page.getByRole('button', { name: /All materials/ }).click();
    await page.getByTestId('trade-good-Steel').click();
    await page.getByRole('group', { name: 'Buy or sell' }).getByRole('button', { name: 'Sell', exact: true }).click();
    await page.getByRole('button', { name: /^Gold a turn/ }).click();
    if (await prices.locator('summary').count()) await prices.locator('summary').click();
    await expect(page.getByTestId('empire-price').filter({ hasText: 'Leonidas' })).toBeVisible();
    await linedUp(page);
    await prices.scrollIntoViewIfNeeded();
    await parkMouse(page);
    await shot(page, size, 'beside-material-list-long-name');
  });

  test('in the Classical Age: a treaty, Steel and a standing sale', async ({ page }) => {
    await open(page, LATE);
    await changeView(page, (v) => { v.world_age = 2; });
    await select(page, null);
    await page.locator('.lr-medallion').nth(1).click();
    await expect(page.getByRole('button', { name: /All empires/ })).toBeVisible();
    await stands(page);
    await parkMouse(page);
    await shot(page, size, 'beside-rival-late');
    await page.getByRole('button', { name: /^Open Borders: .*Open the deal/ }).click();
    await page.getByRole('button', { name: 'Propose deal' }).click();
    await expect.poll(() => orders(page)).toContain('ProposeTreaty');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(page.getByRole('button', { name: /All empires/ })).toBeVisible();

    await tab(page, 'Trade');
    await page.getByTestId('trade-good-Steel').click();
    await page.getByRole('button', { name: 'Sell', exact: true }).click();
    await page.getByRole('checkbox', { name: 'Sell extra' }).check();
    await expect.poll(() => orders(page)).toContain('SetSellAbove');
    await page.getByRole('button', { name: 'Buy', exact: true }).click();
    await page.getByTestId('market-order').click();
    await expect.poll(() => orders(page)).toContain('MarketBuy');
    // The sale's rule stands below the order and says why it waits, so no second line does.
    const sale = page.getByTestId('market-sell');
    await expect(sale.getByRole('checkbox', { name: 'Sell extra' })).toBeChecked();
    await expect(sale).toContainText('Paused this turn, because you are buying Steel.');
    await expect(page.getByTestId('buying-over-sale')).toHaveCount(0);
    await sale.scrollIntoViewIfNeeded();
    await stands(page);
    await shot(page, size, 'beside-buying-over-sale');
  });

  for (const age of ['Classical', 'Industrial'] as const) test(`an ordinary turn in the ${age} Age: Gold given, Iron bought, cities compared, a unit upgraded`, async ({ page }) => {
    await open(page, LATE);
    await everyday(page, age, (name) => shot(page, size, `${name}-${age.toLowerCase()}`));
  });

  test('in the Classical Age: an upgrade from the Army section', async ({ page }) => {
    await open(page, LATE);
    await changeView(page, (v) => { v.world_age = 2; });
    await select(page, null);
    await page.getByTestId('cities-button').click();
    await tab(page, 'Army');
    await page.locator('.ep-body').getByRole('button', { name: /^Upgrade/ }).first().click();
    await expect.poll(() => orders(page)).toContain('UpgradeUnit');
    await stands(page);
    await shot(page, size, 'beside-army-upgraded');
    await expect(page.getByRole('dialog')).toHaveCount(0);
  });

  test('for someone who only watches: every section, and nothing to order', async ({ page }) => {
    await open(page, LATE);
    await changeView(page, (v) => { v.world_age = 2; });
    await page.evaluate(() => {
      const game = (window as unknown as { legatum: { getState(): { observer: object; views: PlayerView[]; seat: number }; setState(s: object): void } }).legatum, s = game.getState();
      game.setState({ selection: null, observer: { ...s.observer, active: true, perspective: s.views[s.seat]!.me } });
    });
    await page.getByTestId('cities-button').click();
    await expect(tabs(page)).toHaveCount(5);
    for (const name of ['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy']) {
      await tab(page, name);
      await expect(page.locator('.ep-body')).not.toContainText(/\byou(rs?)?\b/i);
      await expect(page.locator('.ep-body').getByRole('button', { name: /^(Buy|Sell|Offer|Upgrade|Declare|Make)/ })).toHaveCount(0);
      await parkMouse(page);
      await shot(page, size, `beside-watching-${name.toLowerCase()}`);
    }
  });

  for (const hasTouch of [false, true]) test.describe(hasTouch ? 'by touch' : 'by mouse', () => {
    test.use({ hasTouch, empireIntro: 'show' });
    test('the advisor says once that the panel has five sections', async ({ page }) => {
      await open(page, EARLY);
      await changeView(page, (v) => { v.world_age = 2; v.diplomacy.proposals = []; });
      await select(page, null);
      const talk = page.getByTestId('advisor-talk'), card = page.locator('.map-touch-card');
      if (hasTouch) {
        await page.touchscreen.tap(size.width * 0.4, size.height * 0.4);
        await expect(card).toBeVisible();
      }
      await beginIndustrialAge(page);
      await expect(talk).toContainText('The side panel now has five sections');
      await expect(talk).toContainText(hasTouch ? 'Tap Cities in the top bar' : 'or press C');
      if (hasTouch) await expect(card).toBeHidden();
      await page.waitForTimeout(700);
      await parkMouse(page);
      await shot(page, size, `beside-introduced-${hasTouch ? 'touch' : 'mouse'}`);
      await talk.getByRole('option', { name: 'Open the panel' }).click();
      await expect(talk).toHaveCount(0);
      await expect(tabs(page)).toHaveCount(5);
      await stands(page);
      await page.keyboard.press('Escape');
      await expect(panel(page)).toBeHidden();
      await page.waitForTimeout(700);
      await expect(talk).toHaveCount(0);
    });
  });

  test.describe('with his introduction on the screen', () => {
    test.use({ empireIntro: 'show' });
    test('with his tips on, the advisor says one thing at a time in the first turns of the Industrial Age', async ({ page }) => {
      await open(page, EARLY, '', { hints: true });
      const industrial = async () => { await changeView(page, (v) => { v.world_age = 2; v.diplomacy.proposals = []; }); await select(page, null); await beginIndustrialAge(page); };
      const talk = page.getByTestId('advisor-talk'), card = page.getByTestId('advisor');
      /** Watches for three seconds, and says what was on the screen. */
      const watch = async () => {
        let talked = false, tipped = false;
        for (let i = 0; i < 15; i++) {
          const [a, b] = await page.evaluate(() => ['advisor-talk', 'advisor'].map((id) => [...document.querySelectorAll(`[data-testid="${id}"]`)].some((e) => e.checkVisibility({ visibilityProperty: true, opacityProperty: true }))));
          expect(a && b, 'the introduction and a tip at once').toBe(false);
          talked ||= a!; tipped ||= b!;
          await page.waitForTimeout(200);
        }
        return { talked, tipped };
      };
      await industrial();
      await expect(talk).toContainText('The side panel now has five sections');
      expect(await watch()).toEqual({ talked: true, tipped: false });
      await shot(page, size, 'beside-introduced-tips-on');
      await page.keyboard.press('Escape');
      await expect(talk).toHaveCount(0);
      // Nothing everyday follows him in the same turn. It starts again in the next ones.
      expect(await watch()).toEqual({ talked: false, tipped: false });
      let tipped = false;
      for (let turn = 1; turn <= 2; turn++) {
        await endPlanning(page);
        await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]!.turn; }), { timeout: 60_000 }).toBe(EARLY[1] + turn);
        await clearOverlays(page);
        await industrial();
        const now = await watch();
        expect(now.talked).toBe(false);
        tipped ||= now.tipped;
        await expect(card.filter({ hasText: 'five sections' })).toHaveCount(0);
      }
      expect(tipped, 'his tips are back').toBe(true);
      await shot(page, size, 'beside-two-turns-later');
    });

    for (const way of ['C', 'the Cities button']) test(`the advisor stops speaking of the sections when ${way} opens them`, async ({ page }) => {
      await open(page, EARLY, '', { hints: true, seenHints: ['welcome', 'report'] });
      await changeView(page, (v) => { v.world_age = 2; v.diplomacy.proposals = []; });
      await select(page, null);
      await beginIndustrialAge(page);
      const talk = page.getByTestId('advisor-talk');
      await expect(talk).toContainText('The side panel now has five sections');
      await expect(talk).toBeVisible();
      if (way === 'C') await page.keyboard.press('c'); else await page.getByTestId('cities-button').click();
      await expect(panel(page)).toBeVisible();
      // Not only out of sight: open and unseen, he would take the next Escape.
      await expect(talk).toHaveCount(0);
      await stands(page);
      await page.keyboard.press('Escape');
      await expect(panel(page)).toBeHidden();
      // His ordinary advice is back, and the introduction is not.
      await expect(page.locator('[data-testid="advisor"], .advisor-figure').first()).toBeVisible();
      await expect(talk).toHaveCount(0);
    });
  });

  test('a narrow window: choosing a city closes the panel', async ({ page }) => {
    await page.setViewportSize({ width: 900, height: 600 });
    await open(page, LATE);
    await select(page, null);
    await page.getByTestId('cities-button').click();
    await expect(panel(page)).toBeVisible();
    await shot(page, size, 'beside-cities-900');
    await page.getByTestId('empire-city').first().locator('button').first().click();
    await expect(panel(page)).toBeHidden();
    await expect(page.locator('.city-panel')).toBeVisible();
    await parkMouse(page);
    await shot(page, size, 'beside-city-900');
  });

  test('the desktop frame shows the panel or its rail, never both', async ({ page }) => {
    await open(page, LATE, '&desk=1');
    await select(page, null);
    const rail = page.getByTestId('desk-rail');
    await page.getByTestId('desk-this-turn').click();
    await expect(rail).toBeVisible();
    await page.getByTestId('cities-button').click();
    await expect(rail).toHaveCount(0);
    await expect(panel(page)).toHaveCSS('transform', 'matrix(1, 0, 0, 1, 0, 0)');
    // Its last row stays clear of the console.
    const foot = (await page.locator('.ep-body').boundingBox())!, top = (await page.locator('.d-console').boundingBox())!.y;
    expect(foot.y + foot.height).toBeLessThanOrEqual(top + 1);
    await parkMouse(page);
    await shot(page, size, 'beside-desk-cities');
    // The turn report, a notice and the connection banner have the map's part to themselves, however wide the panel is.
    await page.evaluate(() => {
      const game = (window as unknown as { legatum: { getState(): { views: unknown[] }; setState(s: object): void } }).legatum, each = () => game.getState().views.map(() => []);
      game.setState({ report: { turn: 119, hash: '', events: each(), lines: each() } });
    });
    await page.keyboard.press('l');
    const report = page.locator('.report'), clear = async () => {
      const [r, p] = [(await report.boundingBox())!, (await panel(page).boundingBox())!];
      expect(r.width).toBeGreaterThan(270);
      expect(r.x + r.width).toBeLessThanOrEqual(p.x);
      expect(parseFloat(await page.locator('.game').evaluate((g) => { const b = g.appendChild(document.createElement('i')); b.style.cssText = 'position:absolute;width:var(--conn-right)'; const w = getComputedStyle(b).width; b.remove(); return w; }))).toBe(Math.round(p.width));
    };
    await expect(report).toBeVisible();
    await clear();
    await shot(page, size, 'beside-desk-report');
    await page.getByRole('button', { name: 'All columns' }).click();
    await expect(panel(page)).toHaveCSS('width', '560px');
    await clear();
    await shot(page, size, 'beside-desk-report-wide');
    // With a unit open too, the panel is narrow where the window is, and the report keeps its width.
    await page.keyboard.press('Escape');
    await select(page, await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!; return { kind: 'unit' as const, id: v.units.find((u) => u.owner === v.me)!.id }; }));
    await page.keyboard.press('c');
    await expect(panel(page)).toHaveCSS('width', size.width < 1280 ? '352px' : '560px');
    await page.keyboard.press('l');
    await expect(report).toBeVisible();
    await clear();
    await shot(page, size, 'beside-desk-report-unit');
    await select(page, null);
    await page.getByRole('button', { name: 'Fewer columns' }).click();
    await page.keyboard.press('Escape');
    await expect(report).toHaveCount(0);
    await page.getByTestId('desk-this-turn').click();
    await expect(panel(page)).toBeHidden();
    await expect(rail).toBeVisible();
    await parkMouse(page);
    await shot(page, size, 'beside-desk-rail');
  });

  test('a guest in an online game has the same, and keeps it into the next turn', async ({ page: host, guestPage: guest, relay }) => {
    expect(relay).toBeTruthy();
    for (const p of [host, guest]) await p.addInitScript(() => {
      localStorage.setItem('legatum.intro.v1', 'off');
      Object.assign(globalThis, { __legatumAdvisorEnabled: false });
    });
    await startOnline(host, guest);
    await select(guest, null);
    await guest.getByTestId('cities-button').click();
    await expect(tabs(guest)).toHaveText([/^Cities/, /^Army/]);
    await stands(guest);
    await expect(guest.getByTestId('empire-city')).toHaveCount(1);
    await parkMouse(guest);
    await shot(guest, size, 'beside-online-guest');
    for (const p of [host, guest]) expect(await p.evaluate(() => (window as unknown as { legatum: { getState(): { client: { setReady(r: boolean): boolean } } } }).legatum.getState().client.setReady(true))).toBe(true);
    await expect(guest.getByTestId('turn-number')).toHaveText('2', { timeout: 30_000 });
    await expect(tabs(guest)).toHaveCount(2);
    await expect(guest.getByTestId('empire-city')).toHaveCount(1);
  });
});
