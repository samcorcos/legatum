import { test, expect, soloContext } from '../fixtures';
import { openGame } from '../autosave';
import { GREAT_WORK_VP } from '../../src/data';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { contextFromViews, formatEvents } from '../../src/format';
import { empireOfPlayer } from '../../src/empires';
import { ring, tileIndex } from '../../src/hex';
import { pluralName, upperFirst } from '../../src/plural';
import { withThe } from '../../src/resources';
import type { Event } from '../../src/types';
import { SIZES, frameHall, loadFixture, primaries, selectThing, shot, stageHallReport, type GameWindow } from './helpers';

for (const size of SIZES) test.describe(`world wonder race ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('the Marib Dam card names known builders and the lost-race report names the refund', async ({ page }) => {
    const fixture = improvementCity({ techs: ['Masonry'] });
    await loadFixture(page, coreFixture(fixture), 12);
    const city = fixture.cities[0];
    const view = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const v = s.views![s.seat];
      const rival = v.players.find((p) => p.id !== v.me && v.diplomacy.met?.includes(p.team))!;
      const views = [...s.views!];
      views[s.seat] = { ...v, great_works: [
        ...(v.great_works ?? []).filter((w) => w.player !== rival.id),
        { player: rival.id, completed: null, building: 'MaribDam', city: null, progress: 140, cost: 240, production_per_turn: 20, turns: null, blocker: null },
      ] };
      s.set({ views });
      return views[s.seat];
    });
    const rival = view.players.find((p) => p.id !== view.me && view.diplomacy.met?.includes(p.team))!;
    await selectThing(page, 'city', city.id);
    const card = page.locator('.cp-great-works .wonder-site', { hasText: 'Marib Dam' }).first();
    // The rival's public pace: (240 − 140) / 20 = 5 turns.
    await expect(card).toContainText(`also building: ${empireOfPlayer(view, rival.id)} (about 5 turns)`);
    await expect(card).not.toContainText('one in the world');
    await card.scrollIntoViewIfNeeded();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, 'marib-dam-race-card');

    const event: Event = { type: 'WonderRaceLost', city: city.id, owner: view.me, winner: rival.id, building: 'MaribDam', production: 140, gold: 70, active: true };
    const report = { turn: view.turn, hash: '', events: [[event]], moments: [[]], alarms: [[]], lines: [formatEvents([event], contextFromViews(view, view))] };
    await page.evaluate((value) => (window as unknown as GameWindow).legatum.getState().set({ report: value, reportOpen: true, alarmSeen: [] }), report);
    const opened = page.getByRole('complementary', { name: 'Turn report' });
    // gate-allow: the article now comes from data.ts theName(), which still prints "the" before these names
    await expect(opened).toContainText(`${upperFirst(withThe(empireOfPlayer(view, rival.id)))} completed the Marib Dam first: ${city.name} stopped building it.`);
    await expect(opened).toContainText(`You got 70 Gold back, half the 140 Production ${city.name} had put into it.`);
    await shot(page, size, 'marib-dam-race-report');
    // The same event as a held moment card (the lost-race card with the refund and next-step line).
    await page.evaluate(({ events, cityId, rivalId }) => {
      const st = (window as unknown as GameWindow).legatum.getState();
      const v = st.views![st.seat];
      const views = [...st.views!];
      views[st.seat] = { ...v, cities: v.cities.map((c) => c.id !== cityId || !c.detail ? c : { ...c, detail: { ...c.detail,
        producing: null, production_stored: 0,
        wonder_lost: { turn: v.turn - 1, winner: rivalId, building: 'MaribDam', production: 140, gold: 70 } } }) };
      st.set({ views, report: { turn: v.turn, hash: 'wrl', events: [events], lines: [[]] }, reportOpen: false });
    }, { events: [event], cityId: city.id, rivalId: rival.id });
    const cardLost = page.locator('.moment-card', { hasText: 'Wonder race lost' });
    await expect(cardLost).toBeVisible();
    // Both 1000x600 and 1440x900 keep the refund visible and say the loss only once (no duplicate lore/headline).
    await expect(cardLost.locator('.moment-details')).toBeVisible();
    await expect(cardLost.locator('.moment-details')).toContainText(`You got 70 Gold back, half the 140 Production ${city.name} had put into it.`);
    await expect(cardLost.locator('.moment-details')).toContainText(`Choose what ${city.name} builds next.`);
    await expect(cardLost.locator('.moment-lore')).toHaveCount(0);
    expect((await cardLost.innerText()).match(/completed/gi)?.length).toBe(1);
    await page.mouse.move(5, size.height / 2);
    // The card owns Return: the turn dock steps back and drops its key chip (one primary on screen).
    expect(await primaries(page), 'one primary with a moment card up').toBe(1);
    await expect(page.locator('.seatbar .cta .kbd', { hasText: /^Return$/ })).toHaveCount(0);
    await shot(page, size, 'wonder-race-lost-moment-card');
  });

  test('a city that lost the race is a choose-production decision that names the race (Thun, 8.9.26 T92)', async ({ page }) => {
    const fixture = improvementCity({ techs: ['Masonry'] });
    await loadFixture(page, coreFixture(fixture), 12);
    const city = fixture.cities[0];
    const rivalName = await page.evaluate((id) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const v = s.views![s.seat];
      const rival = v.players.find((p) => p.id !== v.me && v.diplomacy.met?.includes(p.team))!;
      const views = [...s.views!];
      // Units with nothing to do would outrank the decision on the CTA; this shot is about the city.
      views[s.seat] = { ...v, units: v.units.filter((u) => u.owner !== v.me), cities: v.cities.map((c) => c.id !== id || !c.detail ? c : { ...c, detail: { ...c.detail,
        producing: null, production_stored: 0, idle_production_waste: 0,
        production_queue: [{ kind: 'Building', building: 'Walls' }],
        wonder_lost: { turn: v.turn - 1, winner: rival.id, building: 'MaribDam', production: 140, gold: 70 } } }) };
      s.set({ views });
      return { id: rival.id, view: views[s.seat] };
    }, city.id);
    const rival = withThe(empireOfPlayer(rivalName.view, rivalName.id));
    const cta = page.locator('.cta.cta-production');
    await expect(cta).toContainText('Choose production');
    await expect(cta).toContainText(`${city.name} · Marib Dam lost to ${rival}`);
    await selectThing(page, 'city', city.id);
    await expect(page.getByTestId('wonder-lost-tag')).toHaveText(`lost to ${rival}`);
    const warning = page.locator('.production-warning');
    // gate-allow: the article now comes from data.ts theName(), which still prints "the" before these names
    await expect(warning).toContainText(`${rival} completed the Marib Dam first: ${city.name} stopped building it.`);
    await expect(warning).toContainText(`Choose what ${city.name} builds next.`);
    await expect(warning).not.toContainText("can't start");
    const queued = page.getByTestId('wonder-lost-queue');
    await expect(queued).toContainText('Walls · waits for your choice');
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, 'wonder-race-lost-decision');
    // One click keeps the queue he had planned: the decision is answered.
    await queued.getByRole('button', { name: 'Resume Walls' }).click();
    await expect(page.getByTestId('wonder-lost-tag')).toHaveCount(0);
    await expect(cta).toHaveCount(0);
  });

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
      await p.evaluate(({ index, cityId, award }) => {
        const game = (window as unknown as GameWindow).legatum;
        const state = game.getState();
        const views = [...state.views!];
        const v = views[state.seat];
        const tiles = [...v.tiles];
        tiles[index] = { ...tiles[index], terrain: 'Plains', resource: null, landmark: { building: 'MaribDam', city: cityId, of: v.me } };
        views[state.seat] = { ...v, tiles,
          players: v.players.map((pl) => pl.id === v.me ? { ...pl, vp: pl.vp + award } : pl),
          standings: v.standings.map((row) => row.members.includes(v.me) ? { ...row, vp: row.vp + award } : row),
        };
        game.setState({ views, techOpen: false });
      }, { index: tileIndex(ring(city.pos, 2)[1], s.width, s.height), cityId: city.id, award: regained ? GREAT_WORK_VP : 0 });
      await frameHall(p, city.pos, 1.1);
      const [from, to] = regained ? [1, 0] : [0, 1];
      await stageHallReport(p, [
        { type: 'CityCaptured', city: city.id, from, to },
        regained
          ? { type: 'GreatWorkCompleted', player: 0, of: 0, building: 'MaribDam', vp: GREAT_WORK_VP, again: true }
          : { type: 'GreatWorkLost', player: 0, of: 0, building: 'MaribDam', vp: GREAT_WORK_VP },
      ]);
      return city;
    };

    const regainedCity = await stageWonderCapture(page, true);
    const award = page.getByTestId('vp-takeover');
    await expect(award).toHaveAttribute('data-amount', String(GREAT_WORK_VP));
    await expect(award.getByRole('heading', { name: 'Marib Dam' })).toBeVisible();
    await expect(award.getByTestId('vp-how')).toContainText(`regained ${regainedCity.name}`);
    await expect(award.locator('.vp-keep')).toContainText('and you lose the point');
    await expect(award.getByText('The city makes nothing for 6 turns.')).toBeInViewport({ ratio: 1 });
    await award.getByRole('button', { name: /^Continue/ }).click();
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

for (const phoneSize of [{ name: '390x844', width: 390, height: 844 }, { name: '320x568', width: 320, height: 568 }]) {
  test.describe(`world wonder race phone ${phoneSize.name}`, () => {
    test.use({ viewport: { width: phoneSize.width, height: phoneSize.height }, hasTouch: true, isMobile: true });

    test('the lost-race strip shows the active and queued refunds without clipping or repeating the loss (#2650)', async ({ page }) => {
      const fixture = improvementCity({ techs: ['Masonry'] });
      await openGame(page, coreFixture(fixture), { turn: 12, phone: true, tap: false, waitTurn: false });
      const city = fixture.cities[0];
      const rivalId = await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const v = s.views![s.seat];
        return v.players.find((p) => p.id !== v.me && v.diplomacy.met?.includes(p.team))!.id;
      });
      const activeEvent: Event = { type: 'WonderRaceLost', city: city.id, owner: 0, winner: rivalId, building: 'MaribDam', production: 140, gold: 70, active: true };
      await page.evaluate(({ events, cityId, rivalId }) => {
        const st = (window as unknown as GameWindow).legatum.getState();
        const v = st.views![st.seat];
        const views = [...st.views!];
        views[st.seat] = { ...v, cities: v.cities.map((c) => c.id !== cityId || !c.detail ? c : { ...c, detail: { ...c.detail,
          producing: null, production_stored: 0,
          wonder_lost: { turn: v.turn - 1, winner: rivalId, building: 'MaribDam', production: 140, gold: 70 } } }) };
        st.set({ views, report: { turn: v.turn, hash: 'wrl-phone-active', events: [events], lines: [[]] }, reportOpen: false });
      }, { events: [activeEvent], cityId: city.id, rivalId });
      const strip = page.getByTestId('moment-strip');
      await expect(strip).toBeVisible();
      await expect(strip).toContainText('completed it first.');
      await expect(strip).toContainText(`You got 70 Gold back, half the 140 Production ${city.name} had put into it.`);
      expect((await strip.innerText()).match(/completed/gi)?.length).toBe(1);
      const activeFit = await strip.locator('.m-ms-text small').evaluate((el) => ({ scrollHeight: el.scrollHeight, clientHeight: el.clientHeight }));
      expect(activeFit.scrollHeight, `active strip small fits without clipping: ${JSON.stringify(activeFit)}`).toBeLessThanOrEqual(activeFit.clientHeight);
      await shot(page, phoneSize as unknown as (typeof SIZES)[number], 'phone-wonder-race-lost-strip');

      // Queued wonder lost with a long city name (Constantinople) and no wonder_lost on the city: every word fits without clipping.
      const queuedEvent: Event = { type: 'WonderRaceLost', city: city.id, owner: 0, winner: rivalId, building: 'MaribDam', production: 140, gold: 70, active: false };
      await page.evaluate(({ events, cityId }) => {
        const st = (window as unknown as GameWindow).legatum.getState();
        const v = st.views![st.seat];
        const views = [...st.views!];
        views[st.seat] = { ...v, cities: v.cities.map((c) => c.id !== cityId || !c.detail ? c : { ...c, name: 'Constantinople', detail: { ...c.detail, wonder_lost: null } }) };
        st.set({ views, report: { turn: v.turn, hash: 'wrl-phone-queued', events: [events], lines: [[]] }, reportOpen: false });
      }, { events: [queuedEvent], cityId: city.id });
      await expect(strip).toBeVisible();
      await expect(strip).toContainText('completed it first.');
      await expect(strip).toContainText("Taken out of Constantinople's queue.");
      await expect(strip).toContainText('You got 70 Gold back, half the 140 Production Constantinople had put into it.');
      const queuedFit = await strip.locator('.m-ms-text small').evaluate((el) => ({ scrollHeight: el.scrollHeight, clientHeight: el.clientHeight }));
      expect(queuedFit.scrollHeight, `queued strip small fits without clipping: ${JSON.stringify(queuedFit)}`).toBeLessThanOrEqual(queuedFit.clientHeight);
      await shot(page, phoneSize as unknown as (typeof SIZES)[number], 'phone-wonder-race-lost-queued-strip');
    });
  });
}
