import type { Locator } from '@playwright/test';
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

// `early`: every empire at 0. `race`: the pair at 11 of 20, behind four solo rivals at 6 of 10 (#2883).
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) for (const stage of ['early', 'race'] as const) test(`a pair against six solo rivals, ${stage}: its own target on the check, and the whole sheet in view (${size.width}x${size.height})`, async ({ page }, testInfo) => {
  await page.setViewportSize(size);
  const setup = makeStandardSetup('1801', 'Sparta', 'India', 'Ada', 'Rival');
  setup.players = Array.from({ length: 8 }, (_, i) => ({ ...setup.players[i % setup.players.length]!, team: Math.max(0, i - 1), is_human: i === 0 }));
  const client = new FixtureClient();
  await client.newGame(setup);
  const view = client.view(0);
  // The advisor's note takes the most room, so the tallest pile is tested with it on.
  const advisor = stage === 'early';
  await loadFixture(page, client.save(), view.turn, advisor);
  const ages = withWorldAges(view);
  view.eras = ages.eras.map((era) => ({ ...era, scored_by: [] }));
  view.objective_progress = ages.objective_progress;
  view.standings = view.standings.map((s, i) => ({ ...s, target: 10 * s.members.length, vp: stage === 'early' ? 0 : s.members.length > 1 ? 11 : i < 5 ? 6 : 3 }));
  await page.evaluate((v) => (window as unknown as GameWindow).legatum.getState().set({ views: [v], techOpen: false }), view);
  await stageHallReport(page, [{ type: 'AgeBegan', era: 3, first: view.me }]);

  const check = page.getByTestId('score-check');
  if (!advisor) await expect(check.locator('.sc-rule')).toContainText('Hold 20 VP for 10 turns to win.');
  if (stage === 'early') await expect(check.locator('[data-vp="0"] .sc-piece')).toHaveCount(8);
  else {
    // The track agrees with the rank under it: the pair on 11 stands left of the rivals ahead of it.
    await expect(check.locator('li[data-vp="11"] .sc-piece')).toHaveCount(2);
    await expect(check.locator('li[data-vp="12"] .sc-piece')).toHaveCount(4);
    await expect(check.locator('li[data-vp="12"] .track-tag')).toHaveText('6/10');
    await expect(check.locator('li[data-vp="6"] .track-tag')).toHaveText('3/10');
    await expect(check.locator('.sc-standing')).toContainText('Your team: 11 VP, 5th of 7.');
  }
  await page.evaluate(() => document.fonts.ready);
  await page.screenshot({ path: testInfo.outputPath('pair-score-check.png') });
  expect(await check.getByTestId('score-sheet').evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(0);
  const footer = (await check.locator('.sc-foot').boundingBox())!;
  for (const row of await check.getByTestId('score-sheet').locator('[data-line]').all()) {
    await expect(row).toBeInViewport({ ratio: 1 });
    const bounds = (await row.boundingBox())!;
    expect(bounds.y + bounds.height).toBeLessThanOrEqual(footer.y);
  }
});

// Several scores on one space of a solo player's track: each stands on its own rows with its own tag (#2883).
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) for (const scene of ['three scores', 'a pair tied with six', 'a pair tied with one'] as const) test(`${scene} on one space keep their own tags and the sheet in view (${size.width}x${size.height})`, async ({ page }, testInfo) => {
  await page.setViewportSize(size);
  const pairView = scene !== 'three scores', six = scene === 'a pair tied with six';
  const setup = makeStandardSetup('1801', 'Sparta', 'India', 'Ada', 'Rival');
  const teams = pairView ? [0, 0, 1, 2, 3, 4, 5, 6] : [0, 1, 2, 3, 4, 4, 5, 5];
  setup.players = teams.map((team, i) => ({ ...setup.players[i % setup.players.length]!, team, is_human: i === 0 }));
  const client = new FixtureClient();
  await client.newGame(setup);
  const view = client.view(0);
  await loadFixture(page, client.save(), view.turn, false);
  const ages = withWorldAges(view);
  view.eras = ages.eras.map((era) => ({ ...era, scored_by: [] }));
  view.objective_progress = ages.objective_progress;
  view.standings = view.standings.map((s) => ({ ...s, target: 10 * s.members.length, vp: pairView ? (s.members.length > 1 ? 12 : six || s.team === 1 ? 6 : s.team < 5 ? 4 : 0) : s.members.length < 2 ? 5 : s.team === 4 ? 10 : 11 }));
  await page.evaluate((v) => (window as unknown as GameWindow).legatum.getState().set({ views: [v], techOpen: false }), view);
  const whole = async (track: Locator, screen: Locator) => {
    const groups = track.locator(pairView ? 'li[data-vp="12"] .track-group' : '.track-group');
    await expect(groups).toHaveCount(pairView ? 2 : 3);
    expect(await groups.evaluateAll((els) => els.map((el) => [el.querySelectorAll('.track-piece').length, el.querySelector('.track-tag')?.textContent ?? '']))).toEqual(pairView ? [[2, ''], [six ? 6 : 1, '6/10']] : [[4, ''], [2, '10/20'], [2, '11/20']]);
    // No group shares a row with another: the pile builds upward.
    const boxes = await groups.evaluateAll((els) => els.map((el) => { const b = el.getBoundingClientRect(); return [b.top, b.bottom]; }));
    for (let i = 1; i < boxes.length; i++) expect(boxes[i]![1]).toBeLessThanOrEqual(boxes[i - 1]![0]! + 0.5);
    await expect(track).toBeInViewport({ ratio: 1 });
    await expect(screen.getByRole('button', { name: /^Continue/ })).toBeInViewport({ ratio: 1 });
  };
  await stageHallReport(page, [{ type: 'AgeBegan', era: 3, first: view.me }]);
  const check = page.getByTestId('score-check');
  await expect(check).toBeVisible();
  await page.evaluate(() => document.fonts.ready);
  await page.screenshot({ path: testInfo.outputPath('check.png') });
  await whole(check.getByTestId('score-track'), check);
  const sheet = check.getByTestId('score-sheet');
  expect(await sheet.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(0);
  await check.getByRole('button', { name: /Continue/ }).click();
  await stageHallReport(page, [
    { type: 'CityCaptured', city: 9, from: 2, to: 0 },
    { type: 'CapitalTaken', captor: 0, capital: 9, name: 'Karakorum' },
  ]);
  const award = page.getByTestId('vp-takeover');
  await expect(award).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath('takeover.png'), animations: 'disabled' });
  await whole(award.getByTestId('vp-track'), award);
});
