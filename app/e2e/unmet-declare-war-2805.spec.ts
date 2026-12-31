import { mkdir } from 'node:fs/promises';
import type { Page } from '@playwright/test';
import { fromOffset, within } from '../src/hex';
import type { useGame } from '../src/store';
import { coreFixture } from '../src/test/coreFixture';
import { createState, idxOf, makeStandardSetup, refreshVision, spawnUnit } from '../src/test/fixtureEngine';
import { seedGame } from './autosave';
import { expect, test } from './fixtures';

type GameWindow = Window & {
  legatum: typeof useGame;
  legatumMap?: {
    terrain?: { stale: number; missing: number } | null;
    toScreen(hex: { q: number; r: number }): { x: number; y: number };
  };
};

const SHOTS = process.env.SHOTS_2805;

/** Celts (player 0) have explored a fogged Swiss (player 1) walled city without ever meeting Switzerland. */
function unmetCitySave() {
  const setup = makeStandardSetup('702805', 'Celts', 'Switzerland', 'Ada', 'Swiss envoy');
  setup.width = 24;
  setup.height = 16;
  setup.players = setup.players.slice(0, 2).map((p, id) => ({ ...p, team: id, is_human: id === 0 }));
  const s = createState(setup);
  s.terrain.fill('Grassland');
  s.owner.fill(-1);
  s.tileCity.fill(-1);
  s.ruin.fill(0);
  s.wonder = undefined;
  s.units = [];
  s.nextUnitId = 0;
  s.cities = [
    { id: 0, owner: 0, founder: 0, name: 'Astra', pos: fromOffset(4, 8), population: 2, food: 0, prod: 0, producing: null, bought: null, buildings: [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: true, foundedTurn: 1, resistance: 0 },
    { id: 1, owner: 1, founder: 1, name: 'Bern', pos: fromOffset(14, 8), population: 3, food: 0, prod: 0, producing: null, bought: null, buildings: ['Walls'], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: true, foundedTurn: 1, resistance: 0 },
  ];
  s.nextCityId = 2;
  for (const c of s.cities) {
    for (const h of within(c.pos, 1)) {
      const i = idxOf(s, h);
      s.owner[i] = c.owner;
      s.tileCity[i] = c.id;
    }
  }
  spawnUnit(s, 0, 'Spearman', fromOffset(5, 8), false);
  spawnUnit(s, 1, 'Spearman', fromOffset(15, 8), false);
  refreshVision(s);
  // Reveal Bern's tiles as explored fogged land without establishing contact.
  for (const h of within(s.cities[1].pos, 2)) {
    const i = idxOf(s, h);
    s.players[0].explored[i] = 1;
  }
  s.diplomacy!.contacts = [];
  return coreFixture(s);
}

async function boot(page: Page, width: number, height: number) {
  await page.setViewportSize({ width, height });
  await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
  await seedGame(page, unmetCitySave(), { turn: 1 });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await expect(page.getByTestId('turn-number')).toHaveText('1');
  await page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState();
    const city = s.views![s.seat].cities.find((c) => c.name === 'Bern')!;
    s.set({ techOpen: false });
    s.jumpTo(city.pos);
    s.select({ kind: 'city', id: city.id });
  });
}

for (const { width, height } of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`unmet empire stays hidden before Declare War and once War is queued (${width}x${height})`, async ({ page }) => {
    await boot(page, width, height);

    // Before declaring War: city panel hides faction, uses plain Walls, and offers Declare War….
    const panel = page.locator('.city-panel');
    await expect(panel).toContainText('City of an unknown empire');
    await expect(panel).toContainText("You haven't met this empire yet.");
    await expect(panel).toContainText('Walls');
    await expect(panel).not.toContainText(/Switzerland|Swiss|Alpine Redoubt|Diplomacy/);

    if (SHOTS) {
      await mkdir(SHOTS, { recursive: true });
      await page.waitForTimeout(250);
      await page.screenshot({ path: `${SHOTS}/unmet-city-${width}x${height}.png` });
    }

    // Open Declare War prompt: stays unnamed with "?" disc and no faction leak.
    await panel.getByRole('button', { name: 'Declare War…' }).click();
    const dialog = page.getByRole('dialog', { name: 'Declare War on an unknown empire?' });
    await expect(dialog).toBeVisible();
    await expect(dialog).not.toContainText(/Switzerland|Swiss/);
    // Their army points are no more public than their name (#4553); yours still show, and the sentence fits its column.
    const unknown = dialog.getByTestId('army-unknown');
    await expect(unknown).toHaveText("You haven't met this empire. Its army strength is unknown.");
    expect(await unknown.evaluate((el) => el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight)).toBe(true);
    await expect(dialog.getByText(/army points$/)).toHaveCount(1);

    if (SHOTS) {
      await page.waitForTimeout(250);
      await page.screenshot({ path: `${SHOTS}/unmet-war-prompt-${width}x${height}.png` });
    }

    // Confirm Declare War: the order can still be cancelled, so the notice and the panel name nobody (#4553).
    await dialog.getByRole('button', { name: 'Declare War' }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.locator('.toast')).toContainText('War declared on an unknown empire; it starts this turn');
    await expect(panel).toContainText('War queued');
    await expect(panel).toContainText('War declared on an unknown empire this turn; it starts this turn.');
    await expect(panel).not.toContainText(/Switzerland|Swiss|Alpine Redoubt|Diplomacy/);

    // Wait until every invalidated terrain chunk around Bern has finished repainting.
    await expect.poll(() => page.evaluate(() => {
      const t = (window as unknown as GameWindow).legatumMap?.terrain;
      return !!t && t.stale === 0 && t.missing === 0;
    })).toBe(true);

    if (SHOTS) {
      await page.waitForTimeout(250);
      await page.screenshot({ path: `${SHOTS}/after-declare-city-${width}x${height}.png` });
    }

    // Hover Bern's tile: TileCard says "War queued" (not "Peace") of an unknown empire.
    const tileCard = page.locator('.tilecard');
    await expect.poll(async () => {
      const at = await page.evaluate(() => {
        const w = window as unknown as GameWindow;
        const s = w.legatum.getState();
        const city = s.views![s.seat].cities.find((c) => c.name === 'Bern')!;
        return w.legatumMap!.toScreen(city.pos);
      });
      await page.mouse.move(at.x + 3, at.y + 3);
      await page.mouse.move(at.x, at.y, { steps: 3 });
      return tileCard.isVisible();
    }, { intervals: [300, 600, 1000] }).toBe(true);
    await expect(tileCard).toContainText('Unknown empire');
    await expect(tileCard).toContainText('War queued');
    await expect(tileCard).not.toContainText(/Switzerland|Swiss|Alpine Redoubt|Peace/);

    if (SHOTS) {
      await page.waitForTimeout(250);
      await page.screenshot({ path: `${SHOTS}/after-declare-tilecard-${width}x${height}.png` });
    }

    // Rivals and the ribbon mark the War on an unknown row, with none of its numbers.
    await page.getByTestId('leader-ribbon-toggle').click();
    const row = page.locator('.rv-row.unmet');
    await expect(row).toContainText('Unknown');
    await expect(row).toContainText('War queued');
    await expect(row).toContainText('Not met yet');
    await expect(page.getByTestId('leader-ribbon')).not.toContainText(/Switzerland|Swiss/);
    if (SHOTS) {
      await page.waitForTimeout(250);
      await page.screenshot({ path: `${SHOTS}/after-declare-rivals-${width}x${height}.png` });
    }

    // Cancelling it clears the marks, and nothing was learned.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().editOrders(() => []));
    await expect(row).not.toContainText('War queued');
    await expect(page.locator('body')).not.toContainText(/Switzerland|Swiss|Alpine Redoubt/);
  });
}

test('desktop 1000x600 garrison lesson names opening Rivals while ringing the collapsed Rivals toggle', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 600 });
  await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
  await seedGame(page, unmetCitySave(), { turn: 5 });
  // Run after seedGame's init script so the advisor starts enabled with opening lessons already seen.
  await page.addInitScript(() => {
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({
      enabled: true,
      seen: ['welcome', 'report', 'howToWin'],
    }));
  });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.loading-screen')).toHaveCount(0);

  // Stage a held garrison on turn 5 with Rivals collapsed.
  await page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum;
    const s = store.getState();
    const views = structuredClone(s.views!);
    const v = views[s.seat]!;
    v.turn = 5;
    v.diplomacy.met = [1];
    const city = v.cities.find((c) => c.owner === v.me)!;
    const unit = v.units.find((u) => u.owner === v.me && u.military)!;
    unit.pos = city.pos;
    unit.occupation_lock = 1;
    city.occupation_lock = 1;
    store.setState({ views, selection: null, techOpen: false, vpExpanded: false });
  });

  const advisor = page.getByTestId('advisor');
  await expect(advisor).toHaveAttribute('data-advisor-id', 'garrisonLock');
  await expect(page.getByTestId('leader-ribbon-toggle')).toBeVisible();
  await expect(advisor).toContainText('Open Rivals, then offer Peace to Switzerland in Diplomacy and choose who keeps ');

  if (SHOTS) {
    await mkdir(SHOTS, { recursive: true });
    await page.waitForTimeout(250);
    await page.screenshot({ path: `${SHOTS}/garrison-lesson-collapsed-1000x600.png` });
  }

  // Opening Rivals switches the ring to the Diplomacy button and updates the instruction cleanly.
  await page.getByTestId('leader-ribbon-toggle').click();
  await expect(advisor).toContainText('Offer Peace to Switzerland in Diplomacy and choose who keeps ');
  await expect(advisor).not.toContainText('Open Rivals, then');

  if (SHOTS) {
    await page.waitForTimeout(250);
    await page.screenshot({ path: `${SHOTS}/garrison-lesson-open-1000x600.png` });
  }
});
