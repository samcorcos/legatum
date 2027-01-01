import type { Page } from '@playwright/test';
import type { BuildingKind, TechId } from '../src/types';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { openRivals } from './rivalsDrawer';
import { fromOffset, within } from '../src/hex';
import { RESOURCE_INFO } from '../src/resources';
import { coreFixture } from '../src/test/coreFixture';
import { createState, idxOf, makeStandardSetup, meetAll, connectForTrade, refreshVision, spawnUnit, blankMap } from '../src/test/fixtureEngine';

function strategicTradeSave() {
  const setup = makeStandardSetup('700040', 'Byzantium', 'Switzerland', 'Ada', 'Swiss envoy');
  setup.deals = true;
  setup.width = 28;
  setup.height = 18;
  // 3 living empires: human (0), AI Switzerland (1), AI Sparta (2)
  setup.players = setup.players.slice(0, 3).map((p, id) => ({
    ...p,
    team: id,
    is_human: id === 0,
    ...(id === 2 ? { faction: 'Sparta' as const, name: 'Leonidas' } : {}),
  }));
  const s = createState(setup);
  blankMap(s, 'Grassland');
  s.owner.fill(-1);
  s.tileCity.fill(-1);
  s.ruin.fill(0);
  s.wonder = undefined;
  s.units = [];
  s.nextUnitId = 0;
  s.resource = Array(s.width * s.height).fill(null);

  const cityCoords = [fromOffset(5, 8), fromOffset(14, 5), fromOffset(22, 11)];
  const cityNames = ['Astra', 'Harmonia', 'Laconia'];
  s.cities = [0, 1, 2].map((owner) => ({
    id: owner,
    owner,
    founder: owner,
    name: cityNames[owner],
    pos: cityCoords[owner],
    population: 3,
    food: 0,
    prod: 0,
    producing: null,
    bought: null,
    buildings: [],
    hp: 200,
    grownTiles: [],
    tilesClaimed: 0,
    isCapital: true,
    foundedTurn: 1,
    resistance: 0,
  }));
  s.nextCityId = 3;

  for (const c of s.cities) {
    for (const h of within(c.pos, 1)) {
      const i = idxOf(s, h);
      s.owner[i] = c.owner;
      s.tileCity[i] = c.id;
    }
  }

  // Reveal Iron and Niter for all 3 empires so spare_supply is mutually visible.
  const ironTech = RESOURCE_INFO.Iron.revealedBy!;
  const niterTech = RESOURCE_INFO.Niter.revealedBy!;
  for (const p of s.players) {
    p.gold = 400;
    p.techs = [...new Set([...p.techs, ironTech, niterTech])];
  }
  s.players[0].stock = { Iron: 40 };
  s.players[1].stock = { Niter: 30 };
  s.players[2].stock = { Niter: 30 };

  // Player 0 owns 2 Iron deposits (Iron to Sell).
  s.resource[idxOf(s, fromOffset(4, 8))] = 'Iron';
  s.resource[idxOf(s, fromOffset(6, 8))] = 'Iron';
  // Player 1 owns 1 Niter deposit (Niter to Buy) and 0 Iron (wants Iron).
  s.resource[idxOf(s, fromOffset(13, 5))] = 'Niter';
  // Player 2 owns 2 Niter deposits (Niter to Buy) and 0 Iron (wants Iron).
  s.resource[idxOf(s, fromOffset(21, 11))] = 'Niter';
  s.resource[idxOf(s, fromOffset(23, 11))] = 'Niter';

  spawnUnit(s, 0, 'Spearman', fromOffset(5, 8), false);
  spawnUnit(s, 1, 'Spearman', fromOffset(14, 5), false);
  spawnUnit(s, 2, 'Spearman', fromOffset(22, 11), false);
  connectForTrade(s);
  refreshVision(s);
  meetAll(s);
  s.turn = 10;
  return coreFixture(s);
}

async function loadSave(page: Page, game: string, turn: number) {
  await openGame(page, game, { turn, waitTurn: false });
}

for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  test(`Quick Deals Sell/Buy + Deal Table Trade & strategic resources (${width}×${height})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await loadSave(page, strategicTradeSave(), 10);

    await openRivals(page);
    await page.getByTestId('leader-ribbon-popover').getByRole('button', { name: /^Diplomacy( \(\d+\))?$/ }).click();
    const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
    await expect(panel).toBeVisible();

    // Open Quick deals -> Treaties tab (default)
    await panel.getByRole('tab', { name: 'Quick deals' }).click();
    await expect(panel.getByTestId('quick-trade')).toBeVisible();
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/quick-deals-treaties-${width}x${height}.png` });
    }

    // Switch to Sell tab: Iron is listed with what is free
    await panel.getByTestId('quick-deals-tab-sell').click();
    await expect(panel.getByTestId('trade-sell-panel')).toBeVisible();
    await expect(panel.getByTestId('trade-res-iron')).toBeVisible();
    await expect(panel.getByTestId('trade-res-iron').locator('img')).toBeVisible();
    await expect(panel.getByTestId('trade-res-food').locator('img')).toBeVisible();
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/quick-deals-sell-lump-${width}x${height}.png` });
    }

    const iron = panel.getByRole('spinbutton', { name: 'Iron to sell' });
    await iron.fill('0');
    await expect(panel.getByRole('alert')).toContainText('whole number');
    await expect(panel.getByTestId('trade-res-propose')).toHaveCount(0);
    await iron.fill('12');
    await expect(iron).toHaveValue('12');
    await panel.getByTestId('trade-res-food').click();
    const food = panel.getByRole('spinbutton', { name: 'Food a turn to sell' });
    await expect(food).toHaveValue('1');
    await panel.getByRole('button', { name: '1 Food more' }).click();
    await expect(food).toHaveValue('2');
    await expect(panel.getByTestId('trade-sell-panel')).toContainText('Food a turn for 30 turns');
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/quick-deals-food-${width}x${height}.png` });
    }
    await panel.getByTestId('trade-res-iron').click();

    // Switch to Gold/turn (30t)
    await panel.getByTestId('trade-pay-gpt').click();
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/quick-deals-sell-gpt-${width}x${height}.png` });
    }

    // Switch to Buy tab: Niter is available from met rivals
    await panel.getByTestId('quick-deals-tab-buy').click();
    await expect(panel.getByTestId('trade-buy-panel')).toBeVisible();
    await expect(panel.getByTestId('trade-res-niter')).toBeVisible();
    await panel.getByTestId('trade-pay-lump').click();
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/quick-deals-buy-lump-${width}x${height}.png` });
    }

    await panel.getByTestId('trade-res-food').click();
    await panel.getByRole('spinbutton', { name: 'Food a turn to buy' }).fill('3');
    await expect(panel.getByTestId('trade-known-deposits')).toHaveCount(0);
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/quick-deals-buy-food-${width}x${height}.png` });
    }
    await panel.getByTestId('trade-res-propose').first().click();
    await panel.getByRole('button', { name: '1 Food less' }).click();
    const queued = panel.getByTestId('trade-res-queued');
    await expect(queued).toContainText('3 Food a turn');
    await expect(panel.getByTestId('trade-res-replaces')).toContainText('Replaces your queued offer');
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/quick-deals-queued-${width}x${height}.png` });
    }
    await queued.getByRole('button').click();
    await expect(queued).toHaveCount(0);
    await panel.getByTestId('trade-res-niter').click();

    // Click Customize on the first Buy row -> opens Deal Table pre-filled with Trade + Niter
    const customize = panel.getByTestId('trade-res-customize').first();
    await expect(customize).toBeVisible();
    await customize.click();

    const dealTable = page.getByTestId('deal-table');
    await expect(dealTable).toBeVisible();
    await expect(dealTable.locator('.nt-pact[aria-pressed=true]')).toHaveCount(0);
    await expect(dealTable.getByTestId('deal-they-give')).toContainText(/Niter\s*once/);
    await expect(dealTable.getByTestId('deal-add-iron').locator('img')).toBeVisible();
    await dealTable.getByTestId('deal-you-give-add-food').click();
    await expect(dealTable.getByTestId('deal-you-give')).toContainText(/Food\s*30 turns/);
    await expect(dealTable.getByTestId('deal-they-give-add-food')).toHaveCount(0);
    const removeFood = dealTable.getByRole('button', { name: 'Remove You give: Food a turn' });
    await expect(removeFood).toBeInViewport({ ratio: 1 });
    expect(await dealTable.locator('.nt-side').evaluateAll((els) => els.every((el) => el.scrollWidth <= el.clientWidth + 1))).toBe(true);
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/deal-table-trade-${width}x${height}.png` });
    }
  });
}

function oilTradeSave() {
  const setup = makeStandardSetup('700041', 'Germany', 'Switzerland', 'Ada', 'Swiss envoy');
  setup.deals = true;
  setup.industry = true;
  setup.width = 28;
  setup.height = 18;
  setup.players = setup.players.slice(0, 3).map((p, id) => ({
    ...p,
    team: id,
    is_human: id === 0,
    ...(id === 2 ? { faction: 'Sparta' as const, name: 'Leonidas' } : {}),
  }));
  const s = createState(setup);
  blankMap(s, 'Grassland');
  s.owner.fill(-1);
  s.tileCity.fill(-1);
  s.ruin.fill(0);
  s.wonder = undefined;
  s.units = [];
  s.nextUnitId = 0;
  s.resource = Array(s.width * s.height).fill(null);

  const mkCity = (id: number, owner: number, name: string, pos: ReturnType<typeof fromOffset>, isCapital: boolean, buildings: BuildingKind[]) => ({
    id,
    owner,
    founder: owner,
    name,
    pos,
    population: 6,
    food: 0,
    prod: 0,
    producing: null,
    bought: null,
    buildings,
    hp: 200,
    grownTiles: [],
    tilesClaimed: 0,
    isCapital,
    foundedTurn: 1,
    resistance: 0,
  });

  // Connect Player 0 and Player 1 by road first; add Player 2 afterward so Sparta has no road.
  s.cities = [
    mkCity(0, 0, 'Berlin', fromOffset(5, 4), true, ['Workshop', 'Forge', 'Factory']),
    mkCity(1, 0, 'Essen', fromOffset(5, 8), false, ['Workshop', 'Forge', 'Factory']),
    mkCity(2, 0, 'Munich', fromOffset(5, 12), false, ['Workshop', 'Forge', 'Factory']),
    mkCity(3, 0, 'Cologne', fromOffset(5, 16), false, ['Workshop', 'Forge', 'Factory']),
    mkCity(4, 1, 'Bern', fromOffset(14, 5), true, ['Workshop', 'Forge']),
    mkCity(6, 1, 'Zurich', fromOffset(14, 10), false, ['Workshop', 'Forge']),
    mkCity(7, 1, 'Geneva', fromOffset(18, 5), false, ['Workshop', 'Forge']),
  ];
  s.nextCityId = 8;

  const spartaCity = mkCity(5, 2, 'Sparta', fromOffset(23, 12), true, ['Workshop', 'Forge']);
  for (const c of s.cities) {
    for (const h of within(c.pos, 1)) {
      const i = idxOf(s, h);
      s.owner[i] = c.owner;
      s.tileCity[i] = c.id;
    }
  }

  const oilTechs: TechId[] = ['BronzeWorking', 'IronWorking', 'Industrialization', 'Combustion'];
  for (const p of s.players) {
    p.gold = 600;
    p.techs = [...new Set([...p.techs, ...oilTechs])];
  }

  // Player 0: 4 Iron deposits, 4 Factories and no Oil.
  s.resource[idxOf(s, fromOffset(4, 4))] = 'Iron';
  s.resource[idxOf(s, fromOffset(4, 8))] = 'Iron';
  s.resource[idxOf(s, fromOffset(4, 12))] = 'Iron';
  s.resource[idxOf(s, fromOffset(4, 16))] = 'Iron';
  // Player 1 (Switzerland): 1 Oil deposit and 35 Oil.
  s.players[1].stock = { Oil: 35 };
  s.resource[idxOf(s, fromOffset(15, 5))] = 'Oil';
  s.players[2].stock = { Oil: 20 };
  // Player 2 (Sparta, no road): 1 Oil deposit and 20 Oil; plus 1 unowned explored Oil deposit.
  s.resource[idxOf(s, fromOffset(22, 12))] = 'Oil';
  s.resource[idxOf(s, fromOffset(10, 14))] = 'Oil';

  connectForTrade(s);
  s.cities.push(spartaCity);
  for (const h of within(spartaCity.pos, 1)) {
    const i = idxOf(s, h);
    s.owner[i] = spartaCity.owner;
    s.tileCity[i] = spartaCity.id;
  }

  spawnUnit(s, 0, 'EarlyTank', fromOffset(5, 4), false);
  spawnUnit(s, 1, 'Rifleman', fromOffset(14, 5), false);
  spawnUnit(s, 1, 'Rifleman', fromOffset(14, 10), false);
  spawnUnit(s, 2, 'Spearman', fromOffset(23, 12), false);

  for (const p of s.players) p.explored.fill(1);
  refreshVision(s);
  meetAll(s);
  s.turn = 80;
  return coreFixture(s);
}

for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  test(`Industry: buy Oil once, in steps of 10, and see the known deposits (${width}×${height})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await loadSave(page, oilTradeSave(), 80);
    await openRivals(page);
    await page.getByTestId('leader-ribbon-popover').getByRole('button', { name: /^Diplomacy( \(\d+\))?$/ }).click();
    const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
    await panel.getByRole('tab', { name: 'Quick deals' }).click();
    await panel.getByTestId('quick-deals-tab-buy').click();
    await panel.getByTestId('trade-res-oil').click();
    await expect(panel.getByTestId('trade-buy-panel')).toContainText('35 Oil free');
    const oil = panel.getByRole('spinbutton', { name: 'Oil to buy' });
    await expect(oil).toHaveValue('10');
    await panel.getByRole('button', { name: '10 Oil more' }).click();
    await expect(oil).toHaveValue('20');
    // Any whole number is allowed.
    await oil.fill('23');
    await expect(oil).toHaveValue('23');
    // Known Oil deposits outside own territory (Switzerland + Sparta + unowned) are listed with Show on map.
    await expect(panel.getByTestId('trade-known-deposits')).toBeVisible();
    await expect(panel.getByTestId('trade-deposit-row')).toHaveCount(3);
    // Sparta has no road, so its Buy row offers Show on map.
    await expect(panel.getByTestId('trade-res-show-road').first()).toBeVisible();
    if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/buy-oil-${width}x${height}.png` });
    await panel.getByTestId('trade-res-customize').first().click();
    const dealTable = page.getByTestId('deal-table');
    await expect(dealTable).toBeVisible();
    await expect(dealTable.locator('.nt-pact[aria-pressed=true]')).toHaveCount(0);
    await expect(dealTable.getByTestId('deal-they-give')).toContainText(/Oil\s*once/);
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/buy-oil-deal-${width}x${height}.png` });
    }
  });
}
