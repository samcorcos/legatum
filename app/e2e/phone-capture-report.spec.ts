import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { createState, makeStandardSetup } from '../src/test/fixtureEngine';
import { loadFixture, stageHallReport, type GameWindow } from './tour/helpers';

for (const [width, height] of [[390, 664], [375, 667]]) test.describe(`Phone capture at ${width}×${height}`, () => {
  test.use({ viewport: { width, height }, hasTouch: true });
  test('the sheet waits for the celebration and opens with the capture report', async ({ page }, info) => {
    const setup = makeStandardSetup('1764', 'Sparta', 'Mongols', 'Ada', 'Rival');
    setup.rule_experiments = { start_met: true };
    setup.players = setup.players.slice(0, 6).map((p, team) => ({ ...p, team, is_human: team === 0 }));
    const state = createState(setup);
    state.turn = 32;
    const city = state.cities.find(c => c.owner === 0)!;
    city.name = 'Sarai';
    await loadFixture(page, coreFixture(state), state.turn);
    await page.evaluate(() => {
      const game = (window as unknown as GameWindow).legatum.getState();
      game.select(null);
      game.set({ techOpen: false });
    });
    await stageHallReport(page, [{ type: 'CityCaptured', city: city.id, from: 1, to: 0 }]);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ reportOpen: true }));

    const card = page.locator('.moment-card');
    await expect(card).toContainText('Captured from Mongols');
    await page.screenshot({ path: info.outputPath('celebration.png'), animations: 'disabled' });
    await expect(page.locator('.phone-sheet')).toHaveCount(0);
    await card.getByRole('button', { name: 'Dismiss celebration' }).tap();

    const report = page.locator('.phone-sheet .report');
    await expect(report).toContainText('You captured Sarai from Mongols');
    await page.screenshot({ path: info.outputPath('report.png'), animations: 'disabled' });
    await page.getByRole('button', { name: 'Back to This Turn' }).tap();
    await page.getByRole('button', { name: /Last turn.s report/i }).tap();
    await expect(report).toContainText('You captured Sarai from Mongols');
  });
});
