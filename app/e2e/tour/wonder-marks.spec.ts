// Review shots for a built world wonder still owed its painting (UNPAINTED_WONDERS, #687): the Marib Dam on each of the
// six hexes around its city, alone and with a unit on its hex, so the city banner and the unit counter never hide the
// mark or its label. Run alone: `npx playwright test e2e/tour/wonder-marks`. Shots land in test-results/screen-tour/<size>/.
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { ring, tileIndex } from '../../src/hex';
import { SIZES, frameHall, loadFixture, shot, type GameWindow } from './helpers';

const DIRS = ['a', 'b', 'c', 'd', 'e', 'f'];

for (const size of SIZES) test.describe(`unpainted wonder mark ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('the Marib Dam on each hex beside its city, with and without a unit on it', async ({ page }) => {
    test.setTimeout(180_000);
    const s = improvementCity({ techs: ['IronWorking', 'Masonry'] });
    const city = s.cities[0];
    await loadFixture(page, coreFixture(s), 12);
    const around = ring(city.pos, 1);
    for (const [i, site] of around.entries()) {
      for (const withUnit of [false, true]) {
        await page.evaluate(({ index, cityId, site, withUnit, cityPos }) => {
          const game = (window as unknown as GameWindow).legatum;
          const state = game.getState();
          const views = [...state.views!];
          const v = views[state.seat];
          const base = (window as unknown as { __marksBase?: typeof v }).__marksBase ??= v;
          const tiles = [...base.tiles];
          tiles[index] = { ...tiles[index], terrain: 'Plains', resource: null, landmark: { building: 'MaribDam', city: cityId, of: v.me } };
          // Only the city and, when asked, one unit on the wonder's hex: the fixture's other units step two rings out.
          const near = (h: { q: number; r: number }) => Math.max(Math.abs(h.q - cityPos.q), Math.abs(h.r - cityPos.r), Math.abs(h.q + h.r - cityPos.q - cityPos.r)) <= 1;
          const away = base.units.filter((u) => !near(u.pos));
          const units = withUnit && base.units[0] ? [...away, { ...base.units[0], pos: site }] : away;
          views[state.seat] = { ...base, tiles, units };
          game.setState({ views, techOpen: false });
        }, { index: tileIndex(site, s.width, s.height), cityId: city.id, site, withUnit, cityPos: city.pos });
        await frameHall(page, city.pos, 0.9);
        await page.mouse.move(5, size.height / 2);
        await expect(page.locator('[data-game-map]')).toBeVisible();
        await shot(page, size, `mark-${DIRS[i]}${withUnit ? '-unit' : ''}`);
      }
    }
  });
});
