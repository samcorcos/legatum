import type { Page } from '@playwright/test';
import type { BuildingKind, TechId } from '../src/types';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { openDiplomacy, panel, section } from './sections';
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

const shot = async (page: Page, name: string) => { if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/${name}.png` }); };
/** Trade, on the page of one material or of Food. */
async function trade(page: Page, good: string) {
  await openDiplomacy(page);
  await section(page, 'Trade');
  const back = panel(page).getByRole('button', { name: 'All materials' });
  if (await back.isVisible()) await back.click();
  await panel(page).getByTestId(`trade-good-${good}`).click();
  await expect(panel(page).getByRole('heading', { name: good, exact: true })).toBeVisible();
}
const buyOrSell = (page: Page, side: 'Buy' | 'Sell') => panel(page).getByRole('group', { name: 'Buy or sell' }).getByRole('button', { name: side, exact: true }).click();

for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  test(`trade with an empire: a material and Food, sold and bought, then other terms on the table (${width}×${height})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await loadSave(page, strategicTradeSave(), 10);
    const trades = panel(page), price = trades.getByTestId('empire-price');

    // Sell Iron, for Gold at once or each turn.
    await trade(page, 'Iron');
    await buyOrSell(page, 'Sell');
    const iron = trades.getByRole('spinbutton', { name: 'Iron to sell' });
    await iron.fill('12');
    await expect(price).toHaveCount(2);
    await shot(page, `trade-sell-${width}x${height}`);
    await trades.getByRole('button', { name: /^Gold a turn/ }).click();
    await expect(price.first()).toContainText('a turn');
    await shot(page, `trade-sell-each-turn-${width}x${height}`);
    await iron.fill('0');
    await expect(price).toHaveCount(0);

    // Food is a number each turn for 30 turns. An offer stands beside its empire until it is taken back.
    await trade(page, 'Food');
    const food = trades.getByRole('spinbutton', { name: 'Food to buy' });
    await expect(food).toHaveValue('1');
    await expect(trades).toContainText('For 30 turns.');
    await food.fill('3');
    await shot(page, `trade-buy-food-${width}x${height}`);
    await trades.getByRole('button', { name: /^Offer .*: buy 3 Food a turn\./ }).first().click();
    const sent = trades.locator('[data-testid="empire-price"][data-status="queued"]');
    await expect(sent).toContainText('sent when you end the turn');
    await trades.getByRole('button', { name: '1 Food less' }).click();
    await expect(trades).toContainText('Replaces your queued offer');
    await shot(page, `trade-queued-${width}x${height}`);
    await food.fill('3');
    // For 0.4 seconds after an offer, a second press in the same place does nothing, so that a double click can't take it back.
    await page.waitForTimeout(500);
    await sent.getByRole('button', { name: /^Cancel the offer/ }).click();
    await expect(sent).toHaveCount(0);

    // Other terms open the negotiating table with this trade on it. Both empires ask more than the
    // world market for 10 Niter, so their lump-sum rows start folded under the worse-than-market disclosure.
    await trade(page, 'Niter');
    const worse = trades.getByTestId('worse-than-market');
    await expect(worse.locator('summary')).toHaveText('2 empires ask more than the market');
    await worse.locator('summary').click();
    await trades.getByRole('button', { name: /^Change the terms with/ }).first().click();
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
    await shot(page, `deal-table-trade-${width}x${height}`);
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
    await trade(page, 'Oil');
    const trades = panel(page), oil = trades.getByRole('spinbutton', { name: 'Oil to buy' });
    await expect(trades.getByTestId('best-offer')).toContainText(/Switzerland has\s+35 to sell/);
    await expect(oil).toHaveValue('10');
    await trades.getByRole('button', { name: '10 Oil more' }).click();
    await expect(oil).toHaveValue('20');
    // Any whole number is allowed.
    await oil.fill('23');
    await expect(oil).toHaveValue('23');
    await shot(page, `buy-oil-${width}x${height}`);
    await trades.getByRole('button', { name: 'Change the terms with Switzerland' }).click();
    const dealTable = page.getByTestId('deal-table');
    await expect(dealTable).toBeVisible();
    await expect(dealTable.locator('.nt-pact[aria-pressed=true]')).toHaveCount(0);
    await expect(dealTable.getByTestId('deal-they-give')).toContainText(/Oil\s*once/);
    await shot(page, `buy-oil-deal-${width}x${height}`);
    await page.keyboard.press('Escape');
    // Sparta has no road, so its row shows where one would go. The other known deposits are below.
    await trades.getByText('1 empire can’t trade this now').click();
    await expect(trades.getByTestId('empire-price').filter({ hasText: 'Sparta' }).getByRole('button', { name: 'Show Sparta on the map' })).toBeVisible();
    await trades.getByText('Known Oil on the map (3)').click();
    await trades.getByRole('button', { name: 'Show on map', exact: true }).last().click();
    await expect(trades).toBeHidden();
  });
}
