// UI review of train-1103, second pass: the capture and loss cards of an ordinary city that holds a world wonder.
import { test, expect } from '../fixtures';
import { GREAT_WORK_VP } from '../../src/data';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { ring, tileIndex } from '../../src/hex';
import { SIZES, frameHall, loadFixture, shot, stageHallReport, type GameWindow } from './helpers';

for (const size of SIZES) test.describe(`ui review 1103b ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  for (const kind of ['captured', 'lost'] as const) test(`wonder city ${kind}`, async ({ page }) => {
    const regained = kind === 'captured';
    const s = improvementCity({ techs: ['Masonry'] });
    const city = s.cities[0];
    if (regained) city.resistance = 6;
    await loadFixture(page, coreFixture(s), 12);
    await page.evaluate(({ index, cityId, award }) => {
      const game = (window as unknown as GameWindow).legatum;
      const state = game.getState();
      const views = [...state.views!];
      const v = views[state.seat];
      const tiles = [...v.tiles];
      tiles[index] = { ...tiles[index], terrain: 'Plains', resource: null, landmark: { building: 'MaribDam', city: cityId, of: v.me } };
      views[state.seat] = { ...v, tiles,
        players: v.players.map((p) => p.id === v.me ? { ...p, vp: p.vp + award } : p),
        standings: v.standings.map((row) => row.members.includes(v.me) ? { ...row, vp: row.vp + award } : row),
      };
      game.setState({ views, techOpen: false });
    }, { index: tileIndex(ring(city.pos, 2)[1], s.width, s.height), cityId: city.id, award: regained ? GREAT_WORK_VP : 0 });
    await frameHall(page, city.pos, 1.1);
    const [from, to] = regained ? [1, 0] : [0, 1];
    // Only the builder scores this point, while they hold their wonder's city.
    await stageHallReport(page, [
      { type: 'CityCaptured', city: city.id, from, to },
      regained
        ? { type: 'GreatWorkCompleted', player: 0, of: 0, building: 'MaribDam', vp: GREAT_WORK_VP, again: true }
        : { type: 'GreatWorkLost', player: 0, of: 0, building: 'MaribDam', vp: GREAT_WORK_VP },
    ]);
    const award = page.getByTestId('vp-takeover');
    if (regained) {
      await expect(award).toHaveAttribute('data-amount', String(GREAT_WORK_VP));
      await expect(award.getByRole('heading', { name: 'Marib Dam' })).toBeVisible();
      await expect(award.getByTestId('vp-how')).toContainText(`regained ${city.name}`);
      await expect(award.getByText('The city makes nothing for 6 turns.')).toBeInViewport({ ratio: 1 });
    } else {
      const loss = page.locator('.moment-card').filter({ hasText: 'World wonder lost' });
      await expect(loss).toContainText('Marib Dam');
      await expect(loss).toContainText(city.name);
    }
    await shot(page, size, `m-${kind}-card`);
    if (regained) await award.getByRole('button', { name: /^Continue/ }).click();
    const report = page.getByRole('complementary', { name: 'Turn report' });
    if (!await report.isVisible()) await page.keyboard.press('l');
    await expect(report).toContainText('Marib Dam');
    await shot(page, size, `m-${kind}-report`);
  });
});
