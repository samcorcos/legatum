import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Event, Hex } from '../src/types';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { endPlanning } from './turnActions';
import { coreFixture } from '../src/test/coreFixture';
import { createState, makeStandardSetup } from '../src/test/fixtureEngine';
import { turnReportFixture } from '../src/test/turnReportFixture';
import { loadFixture, stageHallReport } from './tour/helpers';

// Playtest-5: a ranged unit was hit, the report flashed by, and there was no obvious way back to
// it or to where the shot came from. The report now has a Last turn control (and L), keeps recent
// turns, and a combat line centres the map with an arrow from the attacker.
type GameWindow = Window & {
  legatum: typeof useGame;
  legatumMap: { toScreen(hex: Hex): { x: number; y: number }; reportArrow: { from: Hex | null; to: Hex; alpha: number } | null };
};
const setup = turnReportFixture();
const shots = process.env.REPORT_SHOTS;

async function start(page: Page) {
  await openGame(page, coreFixture(setup.fixture), { turn: 2, names: ['Explorer'] });
}

/** The report, opened if the turn's celebration is holding it back. */
async function shownReport(page: Page) {
  const report = page.getByRole('complementary', { name: 'Turn report' });
  await expect.poll(async () => {
    // A moment card holds the report back; L opens it (the card has no Turn report button).
    if (await page.getByTestId('moment-lane').locator('.moment-card').isVisible()) await page.keyboard.press('l');
    return report.isVisible();
  }).toBe(true);
  return report;
}

/** Order the Archer to fire on the enemy Spearman, end the turn, and return the turn and the shot. */
async function fireAndEndTurn(page: Page) {
  await page.evaluate(({ archer, enemy }) => {
    const s = (window as unknown as GameWindow).legatum.getState(), view = s.views![s.seat];
    const target = view.units.find((u) => u.id === enemy)!.pos;
    s.set({ techOpen: false });
    s.editOrders((o) => [...o, { type: 'RangedAttack', unit: archer, target }]);
  }, { archer: setup.archer, enemy: setup.enemy });
  await endPlanning(page);
  await expect(page.getByTestId('turn-number')).toHaveText('3');
  return page.evaluate((archer) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    const shot = s.report!.events[s.seat].find((e) => e.type === 'Battle' && e.attacker === archer) as Extract<Event, { type: 'Battle' }>;
    return { turn: s.report!.turn, from: shot.attacker_at!, to: shot.at };
  }, setup.archer);
}

test('end a turn with combat, close the report, reopen it from Last turn, step back, and locate the attacker', async ({ page }) => {
  await start(page);
  // Before any turn resolves there is nothing to reopen: This Turn keeps its subtitle.
  await expect(page.locator('.seatbar .last-turn')).toHaveCount(0);
  const shot = await fireAndEndTurn(page);
  const archer = await page.evaluate((id) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    return s.views![s.seat].units.find((u) => u.id === id)?.pos ?? null;
  }, setup.archer);
  expect(shot.from).toEqual(archer);

  let report = await shownReport(page);
  const line = report.locator('.rline', { hasText: 'Your Archer bombarded' });
  await expect(line).toHaveAttribute('data-tone', 'good');
  await expect(line).toContainText(/from 2 tiles [A-Z]+: −\d+ health/);
  await expect(line.locator('.hp-delta.good')).toHaveText(/^−\d+ health$/);
  await report.getByRole('button', { name: 'Close report' }).click();
  await expect(report).toBeHidden();

  // A second, quieter turn: the combat turn is now one step back.
  await endPlanning(page);
  await expect(page.getByTestId('turn-number')).toHaveText('4');
  if (await page.getByRole('complementary', { name: 'Turn report' }).isVisible()) {
    await page.getByRole('button', { name: 'Close report' }).click();
  }
  const lastTurn = page.locator('.seatbar .last-turn');
  await expect(lastTurn).toContainText('Turn report');
  await expect(lastTurn).toContainText('L');
  await lastTurn.click();
  report = await shownReport(page);
  await expect(report).not.toHaveAttribute('data-report-turn', String(shot.turn));
  await report.getByRole('button', { name: /^Previous turn/ }).click();
  await expect(report).toHaveAttribute('data-report-turn', String(shot.turn));
  await expect(report.locator('.report-age')).toHaveText('1 turn ago');
  await expect(report.locator('.chip[data-category="combat"]')).toContainText('good');

  // Click the combat line: the map centres on the target and draws an arrow from the Archer.
  await report.locator('.rline', { hasText: 'Your Archer bombarded' }).locator('.rline-text').click();
  expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().focus?.hex)).toEqual(shot.to);
  await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatumMap.reportArrow)).toMatchObject({ from: shot.from, to: shot.to });
  // The target ends up on screen, clear of the report.
  await expect.poll(() => page.evaluate((to) => {
    const p = (window as unknown as GameWindow).legatumMap.toScreen(to);
    const map = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    const r = document.querySelector('.report')!.getBoundingClientRect();
    const x = p.x + map.left, y = p.y + map.top;
    const onMap = x > map.left && x < map.right && y > map.top && y < map.bottom;
    const underReport = x > r.left && x < r.right && y > r.top && y < r.bottom;
    return onMap && !underReport;
  }, shot.to)).toBe(true);
  if (shots) await page.screenshot({ path: `${shots}/report-arrow-1440x1100.png` });
  // The arrow fades after a few seconds.
  await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatumMap.reportArrow), { timeout: 8000 }).toBeNull();
  // L closes and reopens on the latest turn.
  await page.locator('[data-game-map]').focus();
  await page.keyboard.press('l');
  await expect(report).toBeHidden();
  await page.keyboard.press('l');
  await expect(report).not.toHaveAttribute('data-report-turn', String(shot.turn));
});

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`the report and its Last turn control fit at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    await start(page);
    const shot = await fireAndEndTurn(page);
    const report = await shownReport(page);
    await expect(report).toHaveAttribute('data-report-turn', String(shot.turn));
    const lastTurn = page.locator('.seatbar .last-turn');
    await expect(lastTurn).toBeVisible();
    // Neither the stepper nor the close button is covered.
    for (const sel of ['.report-step >> nth=0', '[aria-label="Close report"]']) {
      await expect.poll(() => report.locator(sel).evaluate((el) => {
        const b = el.getBoundingClientRect();
        return el.contains(document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2));
      })).toBe(true);
    }
    await report.locator('.rline', { hasText: 'Your Archer bombarded' }).locator('.rline-text').click();
    if (shots) {
      await page.waitForTimeout(700);
      await page.screenshot({ path: `${shots}/report-${size.width}x${size.height}.png` });
    }
  });
}

// The first story card of a turn holds the turn report back; a later one shares a tall window with it (#2535).
for (const [width, height] of [[1000, 600], [1280, 800], [1440, 900]]) test.describe(`Turn report beside a later card at ${width}×${height}`, () => {
  test.use({ viewport: { width, height } });
  test('the report shows its lines or waits for the card', async ({ page }, info) => {
    const s = makeStandardSetup('1768', 'Sparta', 'Mongols', 'Ada', 'Rival');
    s.rule_experiments = { start_met: true };
    s.players = s.players.slice(0, 6).map((p, team) => ({ ...p, team, is_human: team === 0 }));
    const state = createState(s);
    state.turn = 32;
    const [first, second] = state.cities;
    for (const [city, name] of [[first, 'Sarai'], [second, 'Karakorum']] as const) Object.assign(city, { name, founder: 1, owner: 0, resistance: 3 });
    await loadFixture(page, coreFixture(state), state.turn);
    await page.evaluate(() => {
      const game = (window as unknown as GameWindow).legatum.getState();
      game.select(null);
      game.set({ techOpen: false });
    });
    const taken = [first, second].map((city) => ({ type: 'CityCaptured' as const, city: city.id, from: 1, to: 0 }));
    const story = async () => {
      await stageHallReport(page, taken);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ reportOpen: true, focus: null }));
    };
    await story();
    const card = page.locator('.moment-card'), report = page.locator('.report');
    await expect(card).toContainText('Sarai');
    await expect(card.getByText('Makes nothing for 3 turns')).toBeInViewport({ ratio: 1 });
    await expect(report).toHaveCount(0);
    await card.getByRole('button', { name: 'Dismiss celebration' }).click();
    await expect(card).toContainText('Karakorum');
    await page.screenshot({ path: info.outputPath('second-card.png'), animations: 'disabled' });
    const line = report.locator('.rline', { hasText: 'You captured Karakorum' });
    if (height <= 800) await expect(report).toHaveCount(0);
    else await expect(line).toBeInViewport({ ratio: 1 });
    await card.getByRole('button', { name: 'Dismiss celebration' }).click();
    await expect(card).toHaveCount(0);
    await expect(line).toBeInViewport({ ratio: 1 });
    await story();
    await expect(card).toContainText('Sarai');
    await expect(report).toHaveCount(0);
    await page.locator('.last-turn').click();
    await expect(card).toHaveCount(0);
    await expect(line).toBeInViewport({ ratio: 1 });
    for (const panel of [false, true]) {
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select(id === null ? null : { kind: 'city', id }), panel ? second.id : null);
      await expect(page.locator('.city-panel')).toHaveCount(panel ? 1 : 0);
      await stageHallReport(page, taken.slice(0, 1));
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ reportOpen: true, focus: null }));
      await expect(report).toHaveCount(0);
      await card.getByRole('button', { name: /Show on map/ }).click();
      await expect(report).toBeVisible();
      await page.waitForTimeout(600);
      await page.screenshot({ path: info.outputPath(`show-on-map${panel ? '-city-panel' : ''}.png`), animations: 'disabled' });
      const banner = await page.evaluate((id) => {
        const map = (window as unknown as { legatumMap: { banners: { city: number; cover: { x: number; y: number; w: number; h: number } }[] } }).legatumMap;
        const { cover } = map.banners.find((x) => x.city === id)!, b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        return { x: cover.x + b.left, y: cover.y + b.top, w: cover.w, h: cover.h };
      }, first.id);
      const box = (await report.boundingBox())!;
      const gap = Math.max(box.x - banner.x - banner.w, banner.x - box.x - box.width, box.y - banner.y - banner.h, banner.y - box.y - box.height);
      expect(gap, `the city and its banner are clear of the report${panel ? ' beside a city panel' : ''}`).toBeGreaterThan(4);
    }
  });
});
