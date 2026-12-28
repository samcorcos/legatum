import type { Page } from '@playwright/test';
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
    if (process.env.LEGATUM_SHOTS) {
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/quick-deals-sell-lump-${width}x${height}.png` });
    }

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

    // Click Customize on the first Buy row -> opens Deal Table pre-filled with Trade + Niter
    const customize = panel.getByTestId('trade-res-customize').first();
    await expect(customize).toBeVisible();
    await customize.click();

    const dealTable = page.getByTestId('deal-table');
    await expect(dealTable).toBeVisible();
    await expect(dealTable.getByTestId('deal-kind-Trade')).toHaveAttribute('aria-pressed', 'true');
    await expect(dealTable.getByTestId('deal-they-give')).toContainText('Niter, 30 turns');
    await expect(dealTable.getByTestId('deal-you-give').getByTestId('deal-add-iron')).toBeVisible();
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
