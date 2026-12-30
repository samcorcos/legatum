import type { Page } from '@playwright/test';
import type { BuildingKind, TechId } from '../src/types';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { openRivals } from './rivalsDrawer';
import { fromOffset, within } from '../src/hex';
import { RESOURCE_INFO } from '../src/resources';
import { coreFixture } from '../src/test/coreFixture';
import { createState, idxOf, makeStandardSetup, meetAll, connectForTrade, refreshVision, spawnUnit } from '../src/test/fixtureEngine';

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
  s.terrain.fill('Grassland');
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

  // Player 0 owns 2 Iron deposits (spare Iron to Sell).
  s.resource[idxOf(s, fromOffset(4, 8))] = 'Iron';
  s.resource[idxOf(s, fromOffset(6, 8))] = 'Iron';
  // Player 1 owns 1 Niter deposit (spare Niter to Buy) and 0 Iron (wants Iron).
  s.resource[idxOf(s, fromOffset(13, 5))] = 'Niter';
  // Player 2 owns 2 Niter deposits (spare Niter to Buy) and 0 Iron (wants Iron).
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

    // Switch to Sell tab: Iron is listed with spare supply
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
    await iron.fill('2');
    await expect(iron).toHaveValue('2');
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
    await expect(dealTable.getByTestId('deal-kind-Trade')).toHaveAttribute('aria-pressed', 'true');
    await expect(dealTable.getByTestId('deal-they-give')).toContainText('Niter, 30 turns');
    await expect(dealTable.getByTestId('deal-you-give').getByTestId('deal-add-iron').locator('img')).toBeVisible();
    await dealTable.getByTestId('deal-you-give-add-food').click();
    await expect(dealTable.getByTestId('deal-you-give')).toContainText('Food a turn, 30 turns');
    await expect(dealTable.getByTestId('deal-they-give-add-food')).toHaveCount(0);
    const removeFood = dealTable.getByRole('button', { name: 'Remove You give: Food a turn' });
    await expect(removeFood).toBeInViewport({ ratio: 1 });
    await expect(dealTable.getByTestId('deal-kind-Peace')).toBeInViewport({ ratio: 1 });
    expect(await dealTable.locator('.dt-scroll').evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/deal-table-trade-${width}x${height}.png` });
    }
  });
}

function industryOilCrisisSave() {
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
  s.terrain.fill('Grassland');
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

  // Player 0: 4 Iron, 4 Factories, 0 domestic Oil (imports 3 expiring Oil from Switzerland -> 3 < 4 Factories).
  s.resource[idxOf(s, fromOffset(4, 4))] = 'Iron';
  s.resource[idxOf(s, fromOffset(4, 8))] = 'Iron';
  s.resource[idxOf(s, fromOffset(4, 12))] = 'Iron';
  s.resource[idxOf(s, fromOffset(4, 16))] = 'Iron';
  // Player 1 (Switzerland): 1 unimproved Oil (2 Oil in Industry; 2 expiring lease = 0 ordinary spare, 2 renewable).
  s.resource[idxOf(s, fromOffset(15, 5))] = 'Oil';
  // Player 2 (Sparta, no road): 1 Oil deposit; plus 1 unowned explored Oil deposit.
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

  if (s.diplomacy) {
    s.diplomacy.resource_deals = [
      { from: 1, to: 0, resource: 'Oil', amount: 2, turns_left: 4 },
    ];
  }
  for (const p of s.players) p.explored.fill(1);
  refreshVision(s);
  meetAll(s);
  s.turn = 80;
  return coreFixture(s);
}

for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  test(`Industry Find Oil + known deposits + atomic lease Renew (${width}×${height})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await loadSave(page, industryOilCrisisSave(), 80);

    // Click Machines chip in header -> Find Oil opens Quick Deals Buy pre-filtered to Oil.
    const machinesChip = page.getByTestId('supply-Machines'); // gate-allow: the app builds this id from the resource name
    await expect(machinesChip).toBeVisible();
    await machinesChip.click();
    const findOil = page.getByTestId('machines-find-oil');
    await expect(findOil).toBeVisible();
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/oil-crisis-machines-tip-${width}x${height}.png` });
    }
    await findOil.click();

    const panel = page.getByRole('dialog', { name: 'Diplomacy', exact: true });
    await expect(panel).toBeVisible();
    await expect(panel.getByTestId('trade-buy-panel')).toBeVisible();
    await expect(panel.getByTestId('trade-res-oil')).toHaveAttribute('aria-pressed', 'true');
    // Switzerland has 0 ordinary spare Oil and 2 renewable Oil -> row explicitly discloses replacement.
    await expect(panel).toContainText('2 renewable Oil (replaces expiring lease)');
    // Known Oil deposits outside own territory (Switzerland + Sparta + unowned) are listed with Show on map.
    await expect(panel.getByTestId('trade-known-deposits')).toBeVisible();
    await expect(panel.getByTestId('trade-deposit-row')).toHaveCount(3);
    // Sparta has no road, so its Buy row offers Show on map.
    await expect(panel.getByTestId('trade-res-show-road').first()).toBeVisible();
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/oil-crisis-find-oil-${width}x${height}.png` });
    }

    // Switch to Empires tab: expiring Oil lease from Switzerland shows inline Renew button.
    await panel.getByRole('tab', { name: 'Empires' }).click();
    const renewBtn = panel.getByTestId('active-deal-renew').first();
    await expect(renewBtn).toBeVisible();
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/oil-crisis-active-renew-${width}x${height}.png` });
    }
    await renewBtn.click();

    const dealTable = page.getByTestId('deal-table');
    await expect(dealTable).toBeVisible();
    await expect(dealTable.getByTestId('deal-kind-Trade')).toHaveAttribute('aria-pressed', 'true');
    await expect(dealTable.getByTestId('deal-they-give')).toContainText('Oil, 30 turns');
    await expect(dealTable).toContainText('replaces your expiring lease; no extra Oil now');
    await expect(dealTable).not.toContainText('They have no spare Oil');
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/oil-crisis-renew-deal-${width}x${height}.png` });
    }
  });
}
