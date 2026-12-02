// Review shots for a built world wonder still owed its painting (UNPAINTED_WONDERS, #687): the Marib Dam on each of the
// six hexes around its city, alone and with a unit on its hex, and two wonders beside a city ringed by farms, so the city
// banner and the unit counter never hide the mark or its label. Run alone: `npx playwright test e2e/tour/wonder-marks`. Shots land in test-results/screen-tour/<size>/.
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

// A crowded city (art review, 2026-12-01): improved Wheat farms on every hex in its first two rings, the Marib Dam west of it
// and the Grand Canal north-west, with and without units on them, at the opening zoom and zoomed out. Every place for a seal
// is taken by a farm, so it must lean over a farm or medallion, never slide under the city banner.
for (const size of SIZES) test.describe(`unpainted wonder marks in a crowd ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('two wonders beside a city ringed by farms', async ({ page }) => {
    test.setTimeout(180_000);
    const s = improvementCity({ techs: ['IronWorking', 'Masonry', 'Irrigation'] });
    const city = s.cities[0];
    const west = { q: city.pos.q - 1, r: city.pos.r }, northWest = { q: city.pos.q, r: city.pos.r - 1 };
    const isSite = (h: { q: number; r: number }) => [west, northWest].some((w) => w.q === h.q && w.r === h.r);
    for (const h of [...ring(city.pos, 1), ...ring(city.pos, 2)]) {
      if (isSite(h)) continue;
      const i = tileIndex(h, s.width, s.height);
      s.terrain[i] = 'Plains'; s.resource![i] = 'Wheat'; s.improved![i] = 1;
    }
    await loadFixture(page, coreFixture(s), 12);
    for (const withUnit of [false, true]) {
      await page.evaluate(({ sites, cityId, withUnit, cityPos }) => {
        const game = (window as unknown as GameWindow).legatum;
        const state = game.getState();
        const views = [...state.views!];
        const v = views[state.seat];
        const base = (window as unknown as { __crowdBase?: typeof v }).__crowdBase ??= v;
        const tiles = [...base.tiles];
        for (const site of sites) tiles[site.index] = { ...tiles[site.index], terrain: 'Plains', resource: null, improvement: null, landmark: { building: site.building, city: cityId, of: v.me } };
        const near = (h: { q: number; r: number }) => Math.max(Math.abs(h.q - cityPos.q), Math.abs(h.r - cityPos.r), Math.abs(h.q + h.r - cityPos.q - cityPos.r)) <= 1;
        const away = base.units.filter((u) => !near(u.pos));
        const units = withUnit ? [...away, ...base.units.slice(0, 2).map((u, k) => ({ ...u, pos: sites[k].hex }))] : away;
        views[state.seat] = { ...base, tiles, units };
        game.setState({ views, techOpen: false });
      }, {
        sites: [{ hex: west, building: 'MaribDam' as const }, { hex: northWest, building: 'GrandCanal' as const }].map((x) => ({ ...x, index: tileIndex(x.hex, s.width, s.height) })),
        cityId: city.id, withUnit, cityPos: city.pos,
      });
      for (const zoom of [0.9, 0.72]) {
        await frameHall(page, city.pos, zoom);
        await page.mouse.move(5, size.height / 2);
        await expect(page.locator('[data-game-map]')).toBeVisible();
        await shot(page, size, `crowded-z${zoom}${withUnit ? '-unit' : ''}`);
      }
    }
  });
});
