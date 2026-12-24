import { test, expect } from './fixtures';
import { FixtureClient, makeStandardSetup } from '../src/test/fixtureEngine';
import { withWorldAges } from '../src/test/vpV2Fixture';
import { loadFixture, stageHallReport, type GameWindow } from './tour/helpers';

test.use({ viewport: { width: 1000, height: 600 }, reducedMotion: 'reduce' });

for (const advisor of [true, false]) test(`six tied empires leave the score sheet clear with the advisor ${advisor ? 'on' : 'off'}`, async ({ page }) => {
  const setup = makeStandardSetup('1801', 'Sparta', 'India', 'Ada', 'Rival');
  setup.players = setup.players.slice(0, 6).map((p, team) => ({ ...p, team, is_human: team === 0 }));
  const client = new FixtureClient();
  await client.newGame(setup);
  const view = client.view(0);
  await loadFixture(page, client.save(), view.turn, advisor);
  // Keep the opening tie and stage the longer Triumph card.
  const ages = withWorldAges(view);
  view.eras = ages.eras.map((era) => ({ ...era, scored_by: [] }));
  view.objective_progress = ages.objective_progress;
  await page.evaluate((v) => (window as unknown as GameWindow).legatum.getState().set({ views: [v], techOpen: false }), view);
  await stageHallReport(page, [{ type: 'AgeBegan', era: 3, first: view.me }]);

  const check = page.getByTestId('score-check');
  const go = check.getByRole('button', { name: /Continue/ });
  await expect(check.locator('[data-vp="0"] .sc-piece')).toHaveCount(6);
  await expect(check.getByTestId('score-coach')).toHaveCount(advisor ? 1 : 0);
  await page.evaluate(() => document.fonts.ready);
  await expect(go).toBeInViewport({ ratio: 1 });
  const sheet = check.getByTestId('score-sheet');
  const footer = (await check.locator('.sc-foot').boundingBox())!;
  const box = (await sheet.boundingBox())!;
  expect(box.y + box.height).toBeLessThanOrEqual(footer.y);
  const rows = sheet.locator('[data-line]');
  await expect(rows).toHaveCount(3);
  for (const row of await rows.all()) {
    await expect(row).toBeInViewport({ ratio: 1 });
    await expect(row.locator('.sc-open')).toBeInViewport({ ratio: 1 });
    const bounds = (await row.boundingBox())!;
    expect(bounds.y + bounds.height).toBeLessThanOrEqual(footer.y);
  }
  await go.click();
  await expect(check).toHaveCount(0);
});

test('a pair against six solo rivals: its own target on the check, and the whole sheet in view', async ({ page }) => {
  const setup = makeStandardSetup('1801', 'Sparta', 'India', 'Ada', 'Rival');
  setup.players = Array.from({ length: 8 }, (_, i) => ({ ...setup.players[i % setup.players.length]!, team: Math.max(0, i - 1), is_human: i === 0 }));
  const client = new FixtureClient();
  await client.newGame(setup);
  const view = client.view(0);
  await loadFixture(page, client.save(), view.turn, false);
  const ages = withWorldAges(view);
  view.eras = ages.eras.map((era) => ({ ...era, scored_by: [] }));
  view.objective_progress = ages.objective_progress;
  view.standings = view.standings.map((s) => ({ ...s, target: 10 * s.members.length }));
  await page.evaluate((v) => (window as unknown as GameWindow).legatum.getState().set({ views: [v], techOpen: false }), view);
  await stageHallReport(page, [{ type: 'AgeBegan', era: 3, first: view.me }]);

  const check = page.getByTestId('score-check');
  await expect(check.locator('.sc-rule')).toContainText('Hold 20 VP for 10 turns to win.');
  await expect(check.locator('[data-vp="0"] .sc-piece')).toHaveCount(8);
  await page.evaluate(() => document.fonts.ready);
  const footer = (await check.locator('.sc-foot').boundingBox())!;
  for (const row of await check.getByTestId('score-sheet').locator('[data-line]').all()) {
    await expect(row).toBeInViewport({ ratio: 1 });
    const bounds = (await row.boundingBox())!;
    expect(bounds.y + bounds.height).toBeLessThanOrEqual(footer.y);
  }
});
