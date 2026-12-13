import { test, expect } from './fixtures';
import { FixtureClient, makeStandardSetup } from '../src/test/fixtureEngine';
import { withWorldAges } from '../src/test/vpV2Fixture';
import { loadFixture, stageHallReport, type GameWindow } from './tour/helpers';

for (const [width, height] of [[390, 664], [375, 667]]) test.describe(`Phone score check at ${width}×${height}`, () => {
  test.use({ viewport: { width, height }, hasTouch: true, reducedMotion: 'reduce' });
  for (const count of [6, 8]) test(`${count} tied empires and the advisor each have room above Continue`, async ({ page }) => {
    const setup = makeStandardSetup('1774', 'Sparta', 'India', 'Ada', 'Rival');
    setup.players = setup.players.slice(0, count).map((p, team) => ({ ...p, team, is_human: team === 0 }));
    const client = new FixtureClient();
    await client.newGame(setup);
    const view = client.view(0);
    await loadFixture(page, client.save(), view.turn, true);
    // Stage the first Tribute without changing the opening tie on the track.
    const ages = withWorldAges(view);
    view.turn = 47;
    view.eras = [{ ...ages.eras[0], scored_by: [] }];
    view.objective_progress = ages.objective_progress.slice(0, 1);
    await page.evaluate((v) => (window as unknown as GameWindow).legatum.getState().set({ views: [v], techOpen: false }), view);
    await stageHallReport(page, [{ type: 'AgeBegan', era: 2, first: view.me }]);

    const check = page.getByTestId('score-check');
    const go = check.getByRole('button', { name: /Continue/ });
    await expect(go).toBeInViewport({ ratio: 1 });
    await expect(check.locator('.sc-piece')).toHaveCount(count);
    await page.evaluate(() => document.fonts.ready);
    const body = check.locator('.sc-body');
    expect(await body.evaluate(el => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
    const sheet = check.getByTestId('score-sheet');
    expect(await sheet.evaluate(el => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(1);
    const coach = check.getByTestId('score-coach');
    for (const part of [check.getByTestId('age-older'), check.getByTestId('score-track'), sheet, coach]) {
      await part.evaluate(el => el.scrollIntoView({ block: 'center' }));
      const box = (await part.boundingBox())!;
      expect(box.y).toBeGreaterThanOrEqual(0);
      expect(box.y + box.height).toBeLessThanOrEqual((await go.boundingBox())!.y);
      if (part !== coach) expect(box.y + box.height).toBeLessThanOrEqual((await coach.boundingBox())!.y);
    }
    await go.tap();
    await expect(check).toHaveCount(0);
  });
});
