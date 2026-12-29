import { test, expect, soloContext } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { empireOfPlayer } from '../../src/empires';
import { ring, tileIndex } from '../../src/hex';
import { pluralName } from '../../src/plural';
import { SIZES, frameHall, loadFixture, selectThing, shot, stageHallReport, type GameWindow } from './helpers';

for (const size of SIZES) test.describe(`world wonders ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('a city building a wonder a met rival also builds warns with both paces', async ({ page }) => {
    const fixture = improvementCity({ techs: ['Masonry'] });
    await loadFixture(page, coreFixture(fixture), 12);
    const city = fixture.cities[0];
    const rival = await page.evaluate((id) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const v = s.views![s.seat];
      const rival = v.players.find((p) => p.id !== v.me && v.diplomacy.met?.includes(p.team))!;
      const views = [...s.views!];
      views[s.seat] = { ...v, units: v.units.filter((u) => u.owner !== v.me),
        great_works: [...(v.great_works ?? []).filter((w) => w.player !== rival.id),
          { player: rival.id, completed: null, building: 'MaribDam', city: null, progress: 200, cost: 240, production_per_turn: 20, turns: null, blocker: null }],
        cities: v.cities.map((c) => c.id !== id || !c.detail ? c : { ...c, detail: { ...c.detail,
          producing: { kind: 'Wonder', building: 'MaribDam', tile: { q: c.pos.q + 1, r: c.pos.r } }, production_stall: null } }) };
      s.set({ views });
      return { id: rival.id, view: views[s.seat] };
    }, city.id);
    await selectThing(page, 'city', city.id);
    // gate-allow: the article now comes from data.ts theName(), which still prints "the" before these names
    await expect(page.locator('.production-warning')).toContainText(`${empireOfPlayer(rival.view, rival.id)} ${pluralName(empireOfPlayer(rival.view, rival.id)) ? 'are' : 'is'} also building the Marib Dam and should finish in about 2 turns`);
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, 'marib-dam-race-warning');
  });

  test('wonder capture: the builder regains and loses a world wonder city', async ({ page, browser, baseURL }) => {
    const stageWonderCapture = async (p: import('@playwright/test').Page, regained: boolean) => {
      const s = improvementCity({ techs: ['Masonry'] });
      const city = s.cities[0];
      if (regained) city.resistance = 6;
      await loadFixture(p, coreFixture(s), 12);
      await p.evaluate(({ index, cityId }) => {
        const game = (window as unknown as GameWindow).legatum;
        const state = game.getState();
        const views = [...state.views!];
        const v = views[state.seat];
        const tiles = [...v.tiles];
        tiles[index] = { ...tiles[index], terrain: 'Plains', resource: null, landmark: { building: 'MaribDam', city: cityId, of: v.me } };
        views[state.seat] = { ...v, tiles };
        game.setState({ views, techOpen: false });
      }, { index: tileIndex(ring(city.pos, 2)[1], s.width, s.height), cityId: city.id });
      await frameHall(p, city.pos, 1.1);
      const [from, to] = regained ? [1, 0] : [0, 1];
      await stageHallReport(p, [
        { type: 'CityCaptured', city: city.id, from, to },
        regained
          ? { type: 'GreatWorkCompleted', player: 0, of: 0, building: 'MaribDam', again: true }
          : { type: 'GreatWorkLost', player: 0, of: 0, building: 'MaribDam' },
      ]);
      return city;
    };

    const regainedCity = await stageWonderCapture(page, true);
    const gain = page.locator('.moment-card').filter({ hasText: 'World wonder regained' });
    await expect(gain).toContainText('Marib Dam');
    await expect(gain).toContainText(regainedCity.name);
    const report = page.getByRole('complementary', { name: 'Turn report' });
    if (!await report.isVisible()) await page.keyboard.press('l');
    await expect(report).toContainText('Marib Dam');

    const context = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p = await context.newPage();
      const lostCity = await stageWonderCapture(p, false);
      const loss = p.locator('.moment-card').filter({ hasText: 'World wonder lost' });
      await expect(loss).toContainText('Marib Dam');
      await expect(loss).toContainText(lostCity.name);
      const lostReport = p.getByRole('complementary', { name: 'Turn report' });
      if (!await lostReport.isVisible()) await p.keyboard.press('l');
      await expect(lostReport).toContainText('Marib Dam');
    } finally { await context.close(); }
  });

  test('all painted works and the Courier Hall occupy visible tiles at normal zoom', async ({ page }) => {
    const s = improvementCity({ techs: ['IronWorking'] });
    const city = s.cities[0];
    await loadFixture(page, coreFixture(s), 12);
    const sites = [ring(city.pos, 2)[1], ring(city.pos, 2)[4], ring(city.pos, 2)[8], ring(city.pos, 2)[10]];
    await page.evaluate(({ sites, indices, cityId }) => {
      const w = window as unknown as GameWindow & { legatumMap: { camera: { zoom: number }; redraw(): void } };
      const game = w.legatum;
      const state = game.getState();
      const views = [...state.views!];
      const v = views[state.seat];
      const tiles = [...v.tiles];
      for (const [i, building] of (['GreatLibrary', 'SuezCanal', 'HighlandParkFordPlant', 'YamRelayStation'] as const).entries()) {
        const n = indices[i];
        tiles[n] = { ...tiles[n], terrain: 'Plains', resource: null, landmark: { building, city: cityId, of: v.me } };
      }
      views[state.seat] = { ...v, tiles };
      game.setState({ views, techOpen: false });
      w.legatumMap.camera.zoom = 0.9;
      game.getState().select(null);
      game.getState().jumpTo(sites[0]);
      w.legatumMap.redraw();
    }, { sites, indices: sites.map((h) => tileIndex(h, s.width, s.height)), cityId: city.id });
    await expect(page.locator('[data-game-map]')).toBeVisible();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, 'great-works-on-map');
    for (const [i, name] of ['library-of-alexandria', 'suez-canal', 'highland-park-ford-plant', 'yam-relay-station'].entries()) {
      await page.evaluate((h) => (window as unknown as GameWindow).legatum.getState().jumpTo(h), sites[i]);
      await page.mouse.move(5, size.height / 2);
      await shot(page, size, name);
    }
    for (const [frame, beside] of [ring(sites[0], 1)[0], ring(sites[0], 1)[1]].entries()) {
      await page.evaluate(({ at, beside }) => {
        const w = window as unknown as GameWindow & { legatumMap: { redraw(): void } };
        const game = w.legatum, state = game.getState(), views = [...state.views!], v = views[state.seat];
        const unit = v.units.find((u) => u.owner === v.me);
        if (!unit) throw new Error('landmark tour needs an own unit');
        views[state.seat] = { ...v, units: v.units.map((u) => u.id === unit.id ? { ...u, pos: beside } : u) };
        game.setState({ views });
        game.getState().jumpTo(at);
        w.legatumMap.redraw();
      }, { at: sites[0], beside });
      await shot(page, size, `landmark-unit-frame-${frame + 1}`);
    }
  });

  test('the Marib Dam on each hex beside its city, with and without a unit on it', async ({ page }) => {
    test.setTimeout(180_000);
    const DIRS = ['a', 'b', 'c', 'd', 'e', 'f'];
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
