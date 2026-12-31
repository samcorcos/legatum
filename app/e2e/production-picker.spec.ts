// The production picker under per-item banking (Civ 6): greyed-out items say why and add no
// order; banked progress shows on the cards. Runs the real engine (WASM) on an injected save.
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { beginWonder } from '../src/test/fixtureEngine';
import { researchFixture } from '../src/test/researchFixture';
import { wallsFixture } from '../src/test/wallsFixture';
import { neighbors, tileIndex } from '../src/hex';
import { TECHS } from '../src/data';
import { loadFixture, selectThing } from './tour/helpers';

type GameWindow = Window & { legatum: typeof useGame };

async function openCity(page: Page, edit: (city: ReturnType<typeof wallsFixture>['fixture']['cities'][number]) => void, turn = 2, editState?: (fixture: ReturnType<typeof wallsFixture>['fixture']) => void) {
  const setup = wallsFixture();
  edit(setup.fixture.cities.find((c) => c.id === setup.own)!);
  editState?.(setup.fixture);
  setup.fixture.turn = turn;
  const game = coreFixture(setup.fixture);
  await page.setViewportSize({ width: 1000, height: 600 });
  await openGame(page, game, { turn });
  await page.evaluate((id) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.set({ techOpen: false });
    s.select({ kind: 'city', id }, true);
  }, setup.own);
  return page.locator('.city-panel');
}

const productionOrders = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState();
  return s.orders[s.seat].filter((o) => o.type === 'SetProduction' || o.type === 'SetProductionQueue' || o.type === 'BuyItem');
});

test('a population-1 city greys out its Settler, says why with the growth forecast, and clicking it adds no order', async ({ page }) => {
  const panel = await openCity(page, (c) => Object.assign(c, { population: 1, producing: null, prod: 0, food: 0, productionQueue: [], productionBanked: [] }));
  const card = panel.locator('.production-choice[data-item="u:Settler"]');
  const build = card.getByRole('button', { name: 'Build Settler', exact: true });
  await expect(card).toHaveAttribute('data-unavailable', 'true');
  await expect(build).toHaveAttribute('aria-disabled', 'true');
  await expect(card.locator('.prod-unavailable')).toHaveText(/^Needs 2 population · .+ grows to 2 in \d+ turns?$/);
  await expect(card.locator('.prod-effect')).toHaveText('Founds a city. Costs 1 population.');
  // Looks disabled before hover: dashed frame, no "Build →", not-allowed cursor, Buy disabled.
  const look = await build.evaluate((el) => ({ border: getComputedStyle(el).borderTopStyle, cursor: getComputedStyle(el).cursor }));
  expect(look).toEqual({ border: 'dashed', cursor: 'not-allowed' });
  await expect(card.locator('.prod-go')).toHaveText('Not yet');
  await expect(card.locator('.btn-buy')).toBeDisabled();
  // aria-disabled controls stay clickable for the mouse (to explain); Playwright needs force for them.
  await build.click({ force: true });
  await card.locator('button.prod').click({ force: true, modifiers: ['Shift'] });
  expect(await productionOrders(page)).toEqual([]);
  await expect(card.locator('.production-notice')).toHaveText(/^Can't build Settler yet: needs 2 population\. .+ grows to 2 in \d+ turns?\.$/);
  // The panel stays open on the refusal (Build of a valid item would advance to the next decision).
  await expect(panel).toBeVisible();
});

test('kept progress shows on its card and in the city, and switching says what is kept', async ({ page }) => {
  const panel = await openCity(page, (c) => Object.assign(c, { population: 3, producing: { kind: 'Unit', unit: 'Spearman' }, prod: 12, productionQueue: [],
    productionBanked: [{ item: { kind: 'Unit', unit: 'Settler' }, progress: 38 }] }));
  await expect(panel.locator('.production-choice[data-item="u:Settler"] .prod-cost')).toHaveText(/^38\/\d+ kept$/);
  await expect(panel.locator('.production-choice[data-item="u:Spearman"] .prod-cost')).toHaveText(/^12\/\d+ so far$/);
  await expect(panel.getByTestId('city-banked')).toHaveText(/^Kept Settler\u00a038\/\d+$/);
  await panel.getByRole('button', { name: 'Build Settler', exact: true }).click();
  expect(await productionOrders(page)).toEqual([expect.objectContaining({ type: 'SetProductionQueue', queue: [{ kind: 'Unit', unit: 'Settler' }] })]);
  await page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
    s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id }, true);
  });
  // gate-allow: the article now comes from data.ts theName(), which still prints "the" before these names
  await expect(panel.getByTestId('production-switch')).toHaveText(/^.+ keeps the 12 Production already put into the Spearman; Settler resumes at 38\/\d+\.$/);
});

test('Walls Buy is disabled with the Production-only reason while Build remains available', async ({ page }) => {
  const panel = await openCity(page, (c) => { c.buildings = []; }, 2, (f) => { f.players[0].techs.push('Masonry'); });
  const card = panel.locator('.production-choice[data-item="b:Walls"]');
  const buy = card.locator('.btn-buy');
  await expect(buy).toBeDisabled();
  await expect(card.locator('.production-refusal')).toHaveText("Walls can't be bought.");
  await expect(card.getByRole('button', { name: 'Build Walls' })).toBeEnabled();
  await buy.click({ force: true });
  expect(await productionOrders(page)).toEqual([]);
});

test('turn 1 at 1000x600: an idle capital opens on its build choice, and a build card shows even at scroll 0', async ({ page }) => {
  // The first city a player sees: population 1, nothing queued, no Walls (wallsFixture's capital has a Walls and Citadel).
  const panel = await openCity(page, (c) => Object.assign(c, { population: 1, buildings: [], producing: null, prod: 0, food: 0, productionQueue: [], productionBanked: [] }), 1);
  const geometry = () => panel.evaluate((el) => {
    const box = el.getBoundingClientRect(), head = el.querySelector('.cp-head')!.getBoundingClientRect();
    const title = el.querySelector('.cp-choose-title')!.getBoundingClientRect();
    const cards = [...el.querySelectorAll('.production-choice')].map((c) => c.getBoundingClientRect());
    return { scrollTop: el.scrollTop, panelBottom: box.bottom, headBottom: head.bottom, title: { top: title.top, bottom: title.bottom }, cards: cards.map((c) => ({ top: c.top, bottom: c.bottom })) };
  });
  // An idle city with nothing queued brings "Choose what X builds" up under the sticky head, with a card in view.
  const arrived = await geometry();
  expect(arrived.title.top).toBeGreaterThanOrEqual(arrived.headBottom - 1);
  expect(arrived.cards.some((c) => c.top >= arrived.headBottom && c.bottom <= arrived.panelBottom)).toBe(true);
  // The tile line is labelled (gross tile yields, not income) and the claim rule is a tooltip, not a paragraph.
  await expect(panel.getByTestId('city-tiles')).toHaveText('Tiles');
  await expect(panel.getByTestId('claim-rule')).toHaveCount(0);
  // Even with the panel scrolled to the top, the title and a whole build card fit under the territory bar.
  await panel.evaluate((el) => { el.scrollTop = 0; });
  const top = await geometry();
  expect(top.scrollTop).toBe(0);
  expect(top.cards.some((c) => c.bottom <= top.panelBottom && c.top >= top.headBottom)).toBe(true);
  await page.screenshot({ path: 'test-results/production-picker/turn1-city-scroll0.png' });
});

test('turn 1: the Improvements group comes after Buildings, and the Units cards sit at scroll 0', async ({ page }) => {
  const setup = wallsFixture();
  const city = setup.fixture.cities.find((c) => c.id === setup.own)!;
  Object.assign(city, { population: 1, producing: null, prod: 0, food: 0, productionQueue: [], productionBanked: [] });
  const f = setup.fixture;
  f.resource ??= f.terrain.map(() => null);
  const near = neighbors(city.pos)[0];
  f.resource[tileIndex(near, f.width, f.height)] = 'Wheat';
  f.turn = 1;
  await page.setViewportSize({ width: 1000, height: 600 });
  await openGame(page, coreFixture(f), { turn: 1 });
  await page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); s.set({ techOpen: false }); s.select({ kind: 'city', id }, true); }, setup.own);
  const panel = page.locator('.city-panel');
  const group = page.getByTestId('improvements-group');
  await expect(group).toBeAttached();
  // At scroll 0 the first build cards are in view; the group comes after the Buildings heading in the page.
  await panel.evaluate((el) => { el.scrollTop = 0; });
  await expect(panel.locator('.production-choice').first()).toBeInViewport();
  const order = await panel.evaluate((el) => {
    const pos = (n: Element | null) => n ? [...el.querySelectorAll('*')].indexOf(n) : -1;
    const heads = [...el.querySelectorAll('.cp-sub')];
    return { buildings: pos(heads.find((h) => h.textContent === 'Buildings') ?? null), group: pos(el.querySelector('[data-testid="improvements-group"]')) };
  });
  expect(order.group).toBeGreaterThan(order.buildings);
  await page.waitForTimeout(400);
  await page.screenshot({ path: 'test-results/production-picker-turn1.png', animations: 'disabled' });
  await group.scrollIntoViewIfNeeded();
  await page.waitForTimeout(300);
  await page.screenshot({ path: 'test-results/production-picker-turn1-group.png', animations: 'disabled' });
});

for (const faction of ['Switzerland', 'India'] as const) {
  test(`${faction}: the world wonders section says the mission asks for one and fits at 1000x600`, async ({ page }) => {
    const panel = await openCity(page,
      (c) => Object.assign(c, { population: 8, producing: null, prod: 0, food: 0, productionQueue: [], productionBanked: [], buildings: ['Factory'] }),
      2,
      (f) => { f.players[0].faction = faction; f.players[0].gold = 100_000; f.players[0].techs = [...TECHS]; beginWonder(f, 0); });
    const works = panel.locator('.cp-great-works');
    await expect(works.getByRole('heading', { name: /World wonders/ })).toBeVisible();
    await expect(works).not.toContainText('No Gold purchases');
    const site = works.locator('.production-choice.wonder-site').first();
    const cardFit = await site.evaluate((row) => {
      const card = row.querySelector('button.prod')!;
      const box = (el: Element) => el.getBoundingClientRect();
      const effect = row.querySelector('.prod-effect')!;
      const cost = box(card.querySelector('.prod-cost')!), turns = box(card.querySelector('.prod-turns')!), action = box(card.querySelector('.prod-go')!), summary = box(effect);
      // A wonder is a normal build card: the action on the first row, cost and turns on the second, then the summary line.
      return { summaryAfterAction: summary.top >= Math.max(action.bottom, cost.bottom, turns.bottom) - 1, costBeforeAction: cost.top >= action.bottom - 1,
        turnsBeforeAction: turns.top >= action.bottom - 1, fitsSideways: row.scrollWidth - row.clientWidth <= 1 && card.scrollWidth - card.clientWidth <= 1,
        summaryWhole: new Set([...effect.getClientRects()].map((r) => Math.round(r.top))).size <= 2 && getComputedStyle(effect).textOverflow !== 'ellipsis',
        positions: [cost.top, cost.bottom, turns.top, turns.bottom, action.top, action.bottom, summary.top, summary.bottom] };
    });
    expect(cardFit.summaryAfterAction && cardFit.costBeforeAction && cardFit.turnsBeforeAction && cardFit.fitsSideways && cardFit.summaryWhole,
      `World wonder card positions: ${cardFit.positions.join(', ')}`).toBe(true);
    await expect(works.locator('.prod-buy-why')).toHaveCount(0);
    await expect(works.locator('.btn-buy')).toHaveCount(0);
    await works.locator('.hint').hover();
    await expect(works.locator('.hint')).toContainText('Your mission here asks for one. Choose Build, then pick a highlighted tile.');
    await page.mouse.move(5, 5);
    for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
      await page.setViewportSize({ width, height });
      await site.scrollIntoViewIfNeeded();
      await expect(site).toBeVisible();
      await page.screenshot({ path: `test-results/wonder-card-${faction.toLowerCase()}-${width}x${height}.png`, animations: 'disabled' });
    }
  });
}

test.describe('build card summaries and unit class labels', () => {
  const SIZES = [{ width: 1000, height: 600 }, { width: 1440, height: 900 }] as const;
  const SUMMARY_SHOTS = path.resolve('test-results/build-card-text'); // gate-allow: a folder name
  const CLASS_SHOTS = path.resolve('test-results/unit-class-label');

  async function openResearchCapital(page: Page, techThrough: (typeof TECHS)[number] | null) {
    const state = researchFixture('India');
    const city = state.cities.find((c) => c.owner === 0 && c.isCapital)!;
    city.buildings = [];
    if (techThrough) state.players[0].techs = TECHS.slice(0, TECHS.indexOf(techThrough) + 1);
    await loadFixture(page, coreFixture(state), 2);
    await selectThing(page, 'city', city.id);
    const panel = page.locator('.city-panel');
    await expect(panel.locator('.production-choice').first()).toBeVisible();
    return panel;
  }

  async function scrollToBuildList(panel: ReturnType<Page['locator']>) {
    await panel.evaluate((el) => {
      const target = el.querySelector('.cp-choose-title')!.getBoundingClientRect();
      const head = el.querySelector('.cp-head')!.getBoundingClientRect();
      el.scrollTop += target.top - head.bottom - 8;
    });
  }

  for (const size of SIZES) {
    test.describe(`${size.width}x${size.height}`, () => {
      test.use({ viewport: size });

      for (const era of ['modern', 'ancient'] as const) {
        test(`${era} production list keeps descriptions behind More`, async ({ page }) => {
          const panel = await openResearchCapital(page, era === 'modern' ? 'AirPower' : null);
          const cutNames = await panel.locator('.production-choice .prod-name').evaluateAll((els) =>
            els.map((el) => ({ text: el.textContent?.trim(), over: el.scrollWidth - el.clientWidth })).filter((x) => x.over > 0));
          expect(cutNames, `no card name spills out of its column at ${size.width}x${size.height}`).toEqual([]);
          await scrollToBuildList(panel);
          await page.evaluate(() => document.fonts.ready.then(() => undefined));
          await page.mouse.move(1, 330);
          await page.waitForTimeout(400);
          const dir = path.join(SUMMARY_SHOTS, 'after');
          mkdirSync(dir, { recursive: true });
          await page.screenshot({ path: path.join(dir, `${era}-${size.width}x${size.height}.png`), animations: 'disabled' });

          const fighter = panel.locator('.production-choice[data-item="u:Fighter"]');
          if (era === 'modern') {
            await expect(fighter.locator('.prod-effect')).toContainText('Guards 5 tiles against air strikes');
            for (const item of ['Fighter', 'Bomber']) {
              const summary = panel.locator(`.production-choice[data-item="u:${item}"] .production-more > summary`);
              expect(await summary.evaluate((el) => el.scrollWidth <= el.clientWidth + 1), `${item} summary fits at ${size.width}x${size.height}`).toBe(true);
            }
            await expect(fighter.locator('.production-more-text')).toBeHidden();
            const more = fighter.locator('.production-more > summary');
            await more.focus();
            await page.keyboard.press('Enter');
            await expect(fighter.locator('.production-more-text')).toBeVisible();
            await expect(fighter.locator('.production-more-text')).toContainText("Its targets can't hit back");
            await more.click();
            await expect(fighter.locator('.production-more-text')).toBeHidden();
            await fighter.getByRole('button', { name: 'Build Fighter' }).hover();
            await expect(page.locator('[role="tooltip"]:not([hidden])')).toContainText("Its targets can't hit back");
          }
          const lines = await panel.locator('.production-choice .production-more > summary').evaluateAll((els) => els.filter((el) => el.getBoundingClientRect().height > 0).map((el) => {
            const style = getComputedStyle(el), effect = el.querySelector('.prod-effect')!, toggle = el.querySelector('.more-toggle')!.getBoundingClientRect();
            const rows = new Set([...effect.getClientRects()].map((r) => Math.round(r.top))).size;
            const first = [...effect.getClientRects()][0];
            return { text: effect.textContent, rows, ellipsis: getComputedStyle(effect).textOverflow === 'ellipsis', toggleOnFirstLine: toggle.top < first.bottom && toggle.bottom > first.top,
              contentHeight: el.getBoundingClientRect().height - Number.parseFloat(style.paddingTop) - Number.parseFloat(style.paddingBottom), lineHeight: Number.parseFloat(style.lineHeight) };
          }));
          expect(lines.every(({ rows, ellipsis, toggleOnFirstLine, contentHeight, lineHeight }) => rows <= 2 && !ellipsis && toggleOnFirstLine && contentHeight <= rows * lineHeight + 3), JSON.stringify(lines)).toBe(true);
          expect(lines.filter((l) => l.rows === 1).length, `a good share of summaries share one line with More; two-line ones: ${JSON.stringify(lines.filter((l) => l.rows > 1).map((l) => l.text))}`).toBeGreaterThanOrEqual(lines.length * 0.4);
        });
      }

      test(`production list names each unit's class at ${size.width}x${size.height}`, async ({ page }) => {
        const panel = await openResearchCapital(page, 'Gunpowder');
        await scrollToBuildList(panel);
        const label = (unit: string) => panel.locator(`.production-choice[data-item="u:${unit}"] [data-testid="class-label"]`);
        await expect(label('Spearman')).toHaveText('Melee line');
        await expect(label('Horseman')).toHaveText('Mounted');
        const ranged = panel.locator('.production-choice[data-item^="u:"]').filter({ has: page.locator('[data-testid="class-label"]', { hasText: /^Ranged$/ }) }).first();
        await expect(ranged).toBeVisible();
        await expect(panel.locator('[data-better="u:Arquebusier"] [data-testid="class-label"]')).toHaveText('Ranged');
        await expect(panel.locator('.production-choice[data-item="u:Scout"] [data-testid="class-label"]')).toHaveCount(0);
        for (const el of await panel.locator('[data-testid="class-label"]').all()) {
          const fits = await el.evaluate((n) => { const card = n.closest('.prod, .upgrade-line')!.getBoundingClientRect(), r = n.getBoundingClientRect(); return r.right <= card.right + 1 && r.left >= card.left - 1; });
          expect(fits).toBe(true);
        }
        await page.evaluate(() => document.fonts.ready.then(() => undefined));
        await page.mouse.move(1, 330);
        await page.waitForTimeout(300);
        mkdirSync(CLASS_SHOTS, { recursive: true });
        await page.screenshot({ path: path.join(CLASS_SHOTS, `list-${size.width}x${size.height}.png`), animations: 'disabled' });
        await ranged.locator('.prod').hover();
        const tip = page.locator('[role="tooltip"]:not([hidden])');
        await expect(tip).toContainText('Ranged. Beats the melee line; weak to mounted units.');
        await page.waitForTimeout(300);
        await page.screenshot({ path: path.join(CLASS_SHOTS, `tooltip-${size.width}x${size.height}.png`), animations: 'disabled' });
      });
    });
  }
});

test('Strategic Industry shows all five Farms and the cost of ammonia in the city picker', async ({ page }) => {
  const panel = await openCity(page, c => {
    c.buildings = ['Mill', 'Factory'];
    c.producing = null;
    c.population = 8;
  }, 150, f => {
    Object.assign(f.setup, { industry: true, rule_experiments: { industry: true } });
    f.players[0].techs = TECHS.slice(0, TECHS.indexOf('MassMobilisation') + 1);
    f.players[0].stock = { Niter: 10 };
    const city = f.cities.find(c => c.owner === 0)!;
    f.resource ??= f.terrain.map(() => null);
    f.improved ??= f.terrain.map(() => 0);
    f.resource[tileIndex(city.pos, f.width, f.height)] = 'Iron';
    for (const [i, resource] of (['Coal', 'Oil'] as const).entries()) {
      const tile = tileIndex({ q: city.pos.q + i + 2, r: city.pos.r }, f.width, f.height);
      f.owner[tile] = 0;
      f.tileCity[tile] = city.id;
      f.resource[tile] = resource;
    }
    for (const [index, pos] of neighbors(city.pos).entries()) {
      const i = tileIndex(pos, f.width, f.height);
      f.resource[i] = index === 0 ? 'Niter' : index === 1 ? 'Wheat' : null;
      f.improved[i] = 1;
    }
  });
  for (const [width, height] of [[1000, 600], [1440, 900]]) {
    await page.setViewportSize({ width, height });
    for (const kind of ['FertilizerWorks', 'HaberBoschPlant']) {
      const card = panel.locator(`.production-choice[data-item="b:${kind}"]`);
      await expect(card).toContainText(kind === 'FertilizerWorks' ? /10.*Food/ : /2 Niter a turn.*−1 Steel a turn/);
      await card.evaluate(el => el.scrollIntoView({ block: 'center' }));
      await expect(card.locator('button.prod')).toBeEnabled();
      if (process.env.NITER_SHOTS) await page.screenshot({ path: `/tmp/niter-${kind}-${width}.png`, animations: 'disabled' });
    }
  }
  await panel.locator('[data-item="b:FertilizerWorks"] button.prod').click();
  expect(await productionOrders(page)).toMatchObject([{ type: 'SetProductionQueue', queue: [{ building: 'FertilizerWorks' }] }]);
});

test('Queue after Forge explains the Factory population gate before submission', async ({ page }) => {
  const panel = await openCity(page, c => Object.assign(c, {
    population: 4, buildings: ['Workshop'], producing: { kind: 'Unit', unit: 'Spearman' }, prod: 0, productionQueue: [],
  }), 2, f => { f.players[0].techs = TECHS.slice(0, TECHS.indexOf('Industrialization') + 1); });
  const button = panel.getByRole('button', { name: 'Queue Factory after Forge' });
  await expect(button).toHaveAttribute('aria-disabled', 'true');
  await expect(panel.locator('.upgrade-reason').filter({ hasText: 'Factory' }).first()).toContainText('Requires population 6');
  await button.scrollIntoViewIfNeeded();
  await page.keyboard.press('Tab');
  await button.focus();
  const tip = page.getByRole('tooltip').filter({ hasText: 'Requires population 6' });
  await expect(tip).toBeVisible();
  await page.keyboard.press('Enter');
  await button.blur();
  await page.mouse.move(1, 1);
  await expect(tip).toBeHidden();
  await button.hover();
  await expect(tip).toBeVisible();
  await button.click({ force: true });
  expect(await productionOrders(page)).toEqual([]);
});

test('desktop queue move and remove prevent stranding Fertilizer Works while preserving legal reordering', async ({ page }) => {
  const panel = await openCity(page, (c) => Object.assign(c, {
    population: 8,
    buildings: ['Granary'],
    producing: { kind: 'Unit', unit: 'Spearman' },
    prod: 0,
    productionQueue: [
      { kind: 'Building', building: 'Mill' },
      { kind: 'Building', building: 'FertilizerWorks' },
    ],
  }), 150, (f) => {
    Object.assign(f.setup, { industry: true, rule_experiments: { industry: true } });
    f.players[0].techs = TECHS.slice(0, TECHS.indexOf('Industrialization') + 1);
    const city = f.cities.find((c) => c.owner === 0)!;
    f.resource ??= f.terrain.map(() => null);
    f.improved ??= f.terrain.map(() => 0);
    const farmTile = tileIndex(neighbors(city.pos)[0]!, f.width, f.height);
    f.terrain[farmTile] = 'Grassland';
    f.owner[farmTile] = 0;
    f.tileCity[farmTile] = city.id;
    f.resource[farmTile] = 'Wheat';
    f.improved[farmTile] = 1;
  });

  const queue = panel.getByTestId('production-queue');
  const moveMillUp = queue.getByRole('button', { name: 'Move Mill up' });
  const moveMillDown = queue.getByRole('button', { name: 'Move Mill down' });
  const removeMill = queue.getByRole('button', { name: 'Remove Mill from queue' });
  const moveWorksUp = queue.getByRole('button', { name: 'Move Fertilizer Works up' });
  const removeWorks = queue.getByRole('button', { name: 'Remove Fertilizer Works from queue' });
  const notice = queue.getByTestId('queue-edit-notice');

  await expect(moveMillUp).not.toHaveAttribute('aria-disabled', 'true');
  await expect(moveMillDown).toHaveAttribute('aria-disabled', 'true');
  await expect(removeMill).toHaveAttribute('aria-disabled', 'true');
  await expect(moveWorksUp).toHaveAttribute('aria-disabled', 'true');
  await expect(removeWorks).not.toHaveAttribute('aria-disabled', 'true');

  // Keyboard focus and hover explain blocked move via tooltip.
  await moveWorksUp.scrollIntoViewIfNeeded();
  await page.keyboard.press('Tab');
  await moveWorksUp.focus();
  await expect(page.getByRole('tooltip').filter({ hasText: 'Fertilizer Works needs Mill first.' })).toBeVisible();
  await moveWorksUp.blur();
  await page.mouse.move(1, 1);
  await removeMill.hover();
  await expect(page.getByRole('tooltip').filter({ hasText: 'Fertilizer Works needs Mill. Remove Fertilizer Works first.' })).toBeVisible();

  // Clicking blocked move/remove keeps orders untouched and explains in place.
  await moveWorksUp.click({ force: true });
  await expect(notice).toHaveText('Fertilizer Works needs Mill first.');
  expect(await productionOrders(page)).toEqual([]);

  await removeMill.click({ force: true });
  await expect(notice).toHaveText('Fertilizer Works needs Mill. Remove Fertilizer Works first.');
  expect(await productionOrders(page)).toEqual([]);

  if (process.env.QUEUE_DEPS_SHOTS) {
    mkdirSync(process.env.QUEUE_DEPS_SHOTS, { recursive: true });
    for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
      await page.setViewportSize({ width, height });
      await queue.scrollIntoViewIfNeeded();
      await page.mouse.move(1, 1);
      await page.evaluate(() => document.fonts.ready.then(() => undefined));
      await page.screenshot({ path: path.join(process.env.QUEUE_DEPS_SHOTS, `blocked-remove-${width}x${height}.png`), animations: 'disabled' });
    }
    await page.setViewportSize({ width: 1000, height: 600 });
  }

  // Legal reorder: move Mill ahead of Spearman, clearing the notice while keeping Mill before Fertilizer Works.
  await moveMillUp.click();
  await expect(notice).toHaveCount(0);
  expect(await productionOrders(page)).toMatchObject([{
    type: 'SetProductionQueue',
    queue: [
      { kind: 'Building', building: 'Mill' },
      { kind: 'Unit', unit: 'Spearman' },
      { kind: 'Building', building: 'FertilizerWorks' },
    ],
  }]);

  // Stopping active Mill while Fertilizer Works stays queued is blocked in place.
  const stopMill = panel.getByTestId('production-stop');
  await expect(stopMill).toHaveAttribute('aria-disabled', 'true');
  await stopMill.click({ force: true });
  await expect(notice).toHaveText('Fertilizer Works needs Mill. Remove Fertilizer Works first.');

  if (process.env.QUEUE_DEPS_SHOTS) {
    for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
      await page.setViewportSize({ width, height });
      await queue.scrollIntoViewIfNeeded();
      await page.mouse.move(1, 1);
      await page.evaluate(() => document.fonts.ready.then(() => undefined));
      await page.screenshot({ path: path.join(process.env.QUEUE_DEPS_SHOTS, `after-legal-reorder-${width}x${height}.png`), animations: 'disabled' });
    }
    await page.setViewportSize({ width: 1000, height: 600 });
  }

  // Removing Fertilizer Works first unblocks stopping Mill, and orders remain error-free.
  await removeWorks.click();
  await expect(notice).toHaveCount(0);
  await expect(stopMill).not.toHaveAttribute('aria-disabled', 'true');
  await stopMill.click();
  expect(await productionOrders(page)).toMatchObject([{
    type: 'SetProductionQueue',
    queue: [{ kind: 'Unit', unit: 'Spearman' }],
  }]);
  await expect(panel.getByTestId('production-refused')).toHaveCount(0);
});
