import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { createState, makeStandardSetup } from '../src/test/fixtureEngine';
import { loadFixture, stageHallReport, type GameWindow } from './tour/helpers';

for (const [width, height] of [[1000, 600], [1440, 900]]) test.describe(`Desktop capture at ${width}×${height}`, () => {
  test.use({ viewport: { width, height } });
  test('the leader ribbon leaves celebration controls clickable', async ({ page }, info) => {
    const setup = makeStandardSetup('1768', 'Sparta', 'Mongols', 'Ada', 'Rival');
    setup.rule_experiments = { start_met: true };
    setup.players = setup.players.slice(0, 6).map((p, team) => ({ ...p, team, is_human: team === 0 }));
    const state = createState(setup);
    state.turn = 32;
    const city = state.cities.find(c => c.owner === 0)!;
    city.name = 'Sarai';
    // Mongol-founded, so taking it is a capture; a city you founded reads "Retaken from".
    city.founder = 1;
    await loadFixture(page, coreFixture(state), state.turn);
    await page.evaluate(() => {
      const game = (window as unknown as GameWindow).legatum.getState();
      game.select(null);
      game.set({ techOpen: false });
    });
    await expect(page.locator('.leader-ribbon .lr-ring')).toHaveCount(6);
    const ribbon = page.locator('.leader-ribbon');
    const bounds = await ribbon.boundingBox();
    const card = page.locator('.moment-card');
    for (const action of ['dismiss', 'escape', 'map']) {
      await stageHallReport(page, [{ type: 'CityCaptured', city: city.id, from: 1, to: 0 }]);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ reportOpen: true, focus: null }));
      await expect(card).toContainText('Captured from the Mongols');
      if (action === 'dismiss') {
        expect(await ribbon.boundingBox()).toEqual(bounds);
        await page.screenshot({ path: info.outputPath('celebration.png'), animations: 'disabled' });
        await card.getByRole('button', { name: 'Dismiss celebration' }).click();
      } else if (action === 'escape') {
        await page.keyboard.press('Escape');
      } else {
        await card.getByRole('button', { name: 'Show on map' }).click();
        expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().focus?.hex)).toEqual(city.pos);
      }
      await expect(card).toHaveCount(0);
      await expect(page.locator('.report')).toContainText('You captured Sarai from the Mongols');
    }
  });
});
