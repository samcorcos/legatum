// Finishing a technology must feel like an unlock (legatum-ui): the real engine finishes Currency at the
// end of the turn, and the unlock card announces it.
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { endPlanning, shownReport } from './turnActions';
import { auditLayout } from './layoutAudit';
import { coreFixture } from '../src/test/coreFixture';
import { researchFixture } from '../src/test/researchFixture';
import { meetAll, spawnUnit, refreshVision } from '../src/test/fixtureEngine';
import { fromOffset } from '../src/hex';
import { TECHS, TECH_ERA } from '../src/data';
import type { useGame } from '../src/store';

type GameWindow = Window & { legatum: typeof useGame };
const SIZES = [{ width: 1000, height: 600 }, { width: 1440, height: 900 }];

async function startOnTheLastResearchTurn(page: Page, settler = false) {
  const state = researchFixture('India');
  if (settler) { spawnUnit(state, 0, 'Settler', fromOffset(7, 6), false); refreshVision(state); }
  state.players[0].research = 'Currency';
  state.players[0].science = 5000;
  await openGame(page, coreFixture(state), { turn: 2 });
}

const card = (page: Page) => page.locator('.moment-card.unlock');

for (const size of SIZES) test.describe(`tech unlock ${size.width}x${size.height}`, () => {
  test.use({ viewport: size });

  test('Gunpowder shows each new unit once with its upgrade path', async ({ page }) => {
    const state = researchFixture('India');
    state.players[0].techs = TECHS.filter((tech) => TECH_ERA[tech] < 3);
    state.players[0].research = 'Gunpowder';
    state.players[0].science = 5000;
    await openGame(page, coreFixture(state), { turn: 2, waitTurn: false });
    await endPlanning(page);
    const unlock = card(page);
    await expect(unlock).toBeVisible();
    await expect(unlock.locator('.unlock-tile')).toHaveCount(3);
    await expect(unlock.locator('.unlock-tile.unit')).toHaveCount(2);
    await expect(unlock.locator('.unlock-tile').nth(0)).toContainText('From Pikeman');
    await expect(unlock.locator('.unlock-tile').nth(1)).toContainText('From Crossbowman');
    // Gunpowder also reveals Niter, its era's strategic resource.
    await expect(unlock.locator('.unlock-tile').nth(2)).toContainText('Niter');
    await expect(unlock).not.toContainText('can upgrade to');
    await page.mouse.move(size.width - 2, size.height - 2);
    await page.screenshot({ path: `test-results/gunpowder-unlock-${size.width}x${size.height}.png`, animations: 'disabled' });
    await page.keyboard.press('Escape');
    await expect(await shownReport(page)).toContainText('Musketman (from Pikeman)');
  });

  test('the card names the unlock; Return opens the city with its normal build list', async ({ page }) => {
    await startOnTheLastResearchTurn(page);
    await endPlanning(page);
    await expect(card(page)).toBeVisible();
    await expect(card(page)).toContainText('Currency');
    await expect(card(page)).toContainText('Build a Revenue Office in any city: +3 Gold');
    await expect(card(page)).toContainText('Imperial Diwan');
    await expect(card(page).getByRole('button', { name: /^Show Revenue Office in / })).toBeVisible();
    // Nothing is queued behind Currency: the card offers the idle decision as a button too.
    const nextLine = card(page).getByTestId('unlock-choose-next');
    await expect(nextLine).toContainText('No research is set.');
    // Measured once the card has arrived: it scales in, so an 8 px gap reads 7.99 until then.
    await card(page).evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
    // The "No research is set." line has breathing room under the last unlock, aligns with the card body, and fits without scrolling.
    const [bodyBox, tilesBox, lastTileBox, nextBox] = await Promise.all([
      card(page).locator('.unlock-body').boundingBox(),
      card(page).locator('.unlock-tiles').boundingBox(),
      card(page).locator('.unlock-tile').last().boundingBox(),
      nextLine.boundingBox(),
    ]);
    expect(nextBox!.y - (lastTileBox!.y + lastTileBox!.height)).toBeGreaterThanOrEqual(8);
    expect(Math.abs(nextBox!.x - tilesBox!.x)).toBeLessThanOrEqual(1);
    expect(nextBox!.y + nextBox!.height).toBeLessThanOrEqual(bodyBox!.y + bodyBox!.height + 1);
    await expect(card(page).getByRole('button', { name: /^Choose research/ })).toBeVisible();
    await expect(card(page).getByRole('button', { name: /^Later/ })).toBeVisible();
    // One live Return primary: the dock omits its badge while the card owns Return.
    await expect(page.locator('.seatbar .cta .kbd')).toHaveCount(0);
    // The whole card is on screen with nothing clipped or overprinted.
    const box = (await card(page).boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(0); expect(box.y + box.height).toBeLessThanOrEqual(size.height);
    const issues = (await auditLayout(page, { minTarget: 24 })).filter((i) => /moment-card|unlock/.test(i.where) && i.kind !== 'overlap');
    expect(issues).toEqual([]);
    await page.keyboard.press('Enter');
    await expect(card(page)).toHaveCount(0);
    await expect(page.locator('.city-panel')).toBeVisible();
    await expect(page.getByTestId('just-unlocked')).toHaveCount(0);
    await expect(page.locator('.city-panel [data-item="b:Market"]')).toHaveCount(1);
    await expect(page.locator('.seatbar .cta .kbd').first()).toHaveCSS('visibility', 'visible');
  });

  for (const action of ['Return', 'click']) test(`Show Market by ${action} reveals the full row without choosing it`, async ({ page }) => {
    const state = researchFixture('Switzerland');
    state.players[0].techs.push('Masonry', 'Writing');
    state.players[0].research = 'Currency';
    state.players[0].science = 5000;
    await openGame(page, coreFixture(state), { turn: 2 });
    await endPlanning(page);
    const city = state.cities.find((c) => c.owner === 0 && c.isCapital)!;
    const show = card(page).getByRole('button', { name: `Show Market in ${city.name}` });
    await expect(show).toBeVisible();
    const panel = page.locator('.city-panel');
    if (action === 'Return') {
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }), city.id);
      await expect(panel).toBeVisible();
      await page.keyboard.press('Enter');
    } else {
      await expect(panel).toHaveCount(0);
      await show.click();
    }
    await expect(card(page)).toHaveCount(0);
    await expect(panel.locator('.cp-name')).toHaveText(city.name);
    const row = panel.locator('.production-choice[data-item="b:Market"]');
    const build = row.getByRole('button', { name: 'Build Market' });
    await page.screenshot({ path: `test-results/show-market-${action}-${size.width}.png`, animations: 'disabled' });
    // The sticky head covers part of the scroll area, even for a row fully in the viewport.
    await expect(row).toBeInViewport({ ratio: 1 });
    await expect(build).toBeInViewport({ ratio: 1 });
    const head = await panel.locator('.cp-head').boundingBox();
    expect((await row.boundingBox())!.y).toBeGreaterThanOrEqual(head!.y + head!.height);
    await expect(build).not.toBeFocused();
    expect(await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return s.orders[s.seat].filter((o) => o.type === 'SetProduction' || o.type === 'SetProductionQueue' || o.type === 'BuyItem');
    })).toEqual([]);
  });

  test('a selected Settler\'s legend and the minimap stay behind the card, and come back after it', async ({ page }) => {
    await startOnTheLastResearchTurn(page, true);
    const settler = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const id = s.views![0]!.units.find((u) => u.kind === 'Settler' && u.owner === 0)!.id;
      s.select({ kind: 'unit', id });
      return id;
    });
    const legend = page.locator('.lens-legend');
    await expect(legend).toBeVisible();
    await endPlanning(page);
    await expect(card(page)).toBeVisible();
    await page.mouse.move(size.width - 2, size.height - 2);
    // Every button on the card takes the pointer: nothing from the map controls paints over it.
    for (const button of await card(page).getByRole('button').all()) {
      const covered = await button.evaluate((el) => {
        const b = el.getBoundingClientRect();
        return [[b.left + 3, b.top + 3], [b.right - 3, b.bottom - 3], [b.left + b.width / 2, b.top + b.height / 2]]
          .some(([x, y]) => { const hit = document.elementFromPoint(x, y); return !!hit && !el.contains(hit); });
      });
      expect(covered, `${await button.textContent()} is not covered`).toBe(false);
    }
    await page.screenshot({ path: `test-results/unlock-over-settle-legend-${size.width}x${size.height}.png`, animations: 'disabled' });
    await page.keyboard.press('Escape');
    await expect(card(page)).toHaveCount(0);
    expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection)).toEqual({ kind: 'unit', id: settler });
    // Dismissing the card leaves the report closed (#4132). Opened over the legend: up to 1411 px wide it hides the legend, wider the legend sits under it.
    await expect(page.getByRole('complementary', { name: 'Turn report' })).toHaveCount(0);
    await shownReport(page);
    if (size.width > 1411) await expect(legend).toBeVisible();
    else await expect(legend).toBeHidden();
    // Closed, the legend is back on top.
    await page.getByRole('button', { name: 'Close report' }).click();
    await expect(legend).toBeVisible();
    expect(Number(await page.locator('.minimap:has(.lens-legend), .map-lenses:has(.lens-legend)').first().evaluate((el) => getComputedStyle(el).zIndex))).toBe(67);
    await page.screenshot({ path: `test-results/settle-legend-after-unlock-${size.width}x${size.height}.png`, animations: 'disabled' });
  });

  test('an open Turn report stays readable over a selected Settler\'s legend', async ({ page }) => {
    await startOnTheLastResearchTurn(page, true);
    await endPlanning(page);
    await expect(card(page)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(card(page)).toHaveCount(0);
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const id = s.views![0]!.units.find((u) => u.kind === 'Settler' && u.owner === 0)!.id;
      s.select({ kind: 'unit', id });
    });
    const legend = page.locator('.lens-legend');
    // Up to 1411 px wide the report hides the legend (minimap.css).
    const report = await shownReport(page);
    if (size.width > 1411) await expect(legend).toBeVisible();
    else await expect(legend).toBeHidden();
    await page.mouse.move(size.width - 2, size.height - 2);
    // Where the report and the legend overlap, the report's rows take the pointer.
    const covered = await report.evaluate((el) => {
      const r = el.getBoundingClientRect();
      const l = document.querySelector('.lens-legend')!.getBoundingClientRect();
      const left = Math.max(r.left, l.left) + 2, right = Math.min(r.right, l.right) - 2;
      const top = Math.max(r.top, l.top) + 2, bottom = Math.min(r.bottom, l.bottom) - 2;
      if (left >= right || top >= bottom) return [];
      const points = [[left, top], [right, bottom], [(left + right) / 2, (top + bottom) / 2]];
      return points.filter(([x, y]) => { const hit = document.elementFromPoint(x, y); return !!hit && !el.contains(hit); });
    });
    expect(covered).toEqual([]);
    // At 1440x900 there is room beside the report, so the legend fits cleanly to its left without clipping.
    if (size.width >= 1400) {
      const [reportBox, legendBox] = await Promise.all([report.boundingBox(), legend.boundingBox()]);
      expect(legendBox!.x + legendBox!.width).toBeLessThanOrEqual(reportBox!.x);
    }
    await page.screenshot({ path: `test-results/report-over-settle-legend-${size.width}x${size.height}.png`, animations: 'disabled' });
    await page.getByRole('button', { name: 'Close report' }).click();
    await expect(report).toHaveCount(0);
    await expect(legend).toBeVisible();
    expect(Number(await page.locator('.minimap:has(.lens-legend), .map-lenses:has(.lens-legend)').first().evaluate((el) => getComputedStyle(el).zIndex))).toBe(67);
  });

  test('Later (Esc) puts it off and the research card stays readable', async ({ page }) => {
    await startOnTheLastResearchTurn(page);
    await endPlanning(page);
    await expect(card(page)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(card(page)).toHaveCount(0);
    await page.locator('.topbar .research-chip').click();
    await page.locator('.tree-node[data-tech="Currency"]').click();
    const node = page.locator('.tree-inspector');
    await expect(node).toContainText('Revenue Office');
    await expect(node.locator('.new-diamond, .era-new')).toHaveCount(0);
  });

  test('a click or drag on the map leaves it up; the report’s line reopens it after Esc', async ({ page }) => {
    await startOnTheLastResearchTurn(page);
    await endPlanning(page);
    await expect(card(page)).toBeVisible();
    const map = page.locator('[data-game-map]');
    const at = (await map.boundingBox())!;
    await page.mouse.click(at.x + 60, at.y + at.height - 60);
    await page.mouse.move(at.x + 80, at.y + 120);
    await page.mouse.down(); await page.mouse.move(at.x + 160, at.y + 160, { steps: 5 }); await page.mouse.up();
    await expect(card(page)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(card(page)).toHaveCount(0);
    const report = await shownReport(page);
    const line = report.getByRole('button', { name: /researched Currency · unlocks Revenue Office/ });
    await expect(line).toBeVisible();
    await line.click();
    await expect(card(page)).toBeVisible();
    await expect(card(page)).toContainText('Currency');
    await page.keyboard.press('Escape');
    await expect(card(page)).toHaveCount(0);
  });

  test('it waits out an open research panel instead of hiding behind it, and Esc closes the panel first', async ({ page }) => {
    await startOnTheLastResearchTurn(page);
    await endPlanning(page);
    await expect(card(page)).toBeVisible();
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: true }));
    await expect(page.locator('dialog.tech-modal')).toBeVisible();
    await expect(card(page)).toHaveCount(0);
    await page.keyboard.press('Escape');
    await expect(page.locator('dialog.tech-modal')).toHaveCount(0);
    await expect(card(page)).toBeVisible();
  });

  for (const via of ['button', 'T']) test(`Turn report requested behind an unlock waits through Choose research via ${via}`, async ({ page }) => {
    // No earlier first-contact card: on tall screens the report would already be showing.
    const state = researchFixture('India');
    meetAll(state);
    // Keep the unlock alone. Later tile claims would pause the advisor during research.
    for (const city of state.cities) city.population = 1;
    state.players[0].research = 'Currency';
    state.players[0].science = 5000;
    await openGame(page, coreFixture(state), { turn: 2, hints: true, seenHints: ['welcome'] });
    await endPlanning(page);
    await expect(card(page)).toBeVisible();
    const toggle = page.locator('.last-turn:visible').first();
    await expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await toggle.click();
    await expect(page.locator('.report')).toHaveCount(0);
    if (via === 'T') await page.keyboard.press('t');
    else await card(page).getByRole('button', { name: /^Choose research/ }).click();
    await expect(page.locator('dialog.tech-modal').getByTestId('advisor')).toBeVisible();
    await page.screenshot({ path: `test-results/advisor-research-${via}-${size.width}.png`, animations: 'disabled' });
    await page.locator('dialog.tech-modal .tree-node.available').first().click();
    await expect(page.getByTestId('tree-order-badge').first()).toHaveText('1');
    await page.getByRole('button', { name: 'Close research' }).click();
    await expect(page.locator('.report')).toBeVisible();
    await page.screenshot({ path: `test-results/report-after-research-${via}-${size.width}x${size.height}.png`, animations: 'disabled' });
  });

  test('Choose research closes the card and opens the tech panel', async ({ page }) => {
    await startOnTheLastResearchTurn(page);
    await endPlanning(page);
    await card(page).getByRole('button', { name: /^Choose research/ }).click();
    await expect(card(page)).toHaveCount(0);
    await expect(page.locator('dialog.tech-modal')).toBeVisible();
  });

  test('a click on End Turn with the card open ends the turn and the new turn starts without it', async ({ page }) => {
    await startOnTheLastResearchTurn(page);
    await endPlanning(page);
    await expect(card(page)).toBeVisible();
    await endPlanning(page);
    await expect(card(page)).toHaveCount(0);
    await expect(page.getByTestId('turn-number')).toHaveText('4');
  });
});
