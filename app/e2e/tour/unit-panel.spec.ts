// The unit action panel's five common states, served from the real build and core view.
import type { Locator } from '@playwright/test';
import { test, expect } from '../fixtures';
import { showMapOptions } from '../overlayHelpers';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { spawnUnit, refreshVision } from '../../src/test/fixtureEngine';
import { ring, tileIndex } from '../../src/hex';
import { callToArmsCoreSave } from '../../src/test/allianceFixture';
import type { VeteranPerk } from '../../src/types';
import { SIZES, loadFixture, selectThing, shot, expectReasonsFit, type GameWindow } from './helpers';

const cases = ['fresh', 'upgrade-available', 'resource-blocked', 'siege-available', 'aircraft', 'aircraft-upgrade'] as const;
/** The perks each kind has taken by its second and third promotion (core `promotion::tier_choices`). */
const LADDERS: Record<string, VeteranPerk[]> = {
  Spearman: ['Bulwark', 'HoldTheLine'], Archer: ['Volley', 'Overwatch'], Horseman: ['Charge', 'HeavyArmour'], Fighter: ['Dogfighter', 'PrecisionBombing'],
};
const TIER_XP = [16, 46, 90];
const overflow = (panel: Locator) => panel.locator('.unit-panel-body').evaluate((body) => body.scrollHeight - body.clientHeight);
const baseline = process.env.UNIT_PANEL_BASELINE === '1';
for (const size of SIZES) test.describe(`unit panel ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  for (const scenario of cases) test(scenario, async ({ page }) => {
    const s = improvementCity({ techs: scenario === 'fresh' ? [] : scenario === 'aircraft-upgrade' ? ['Mathematics', 'IronWorking', 'StealthTechnology'] : ['Mathematics', 'IronWorking'] });
    const air = scenario.startsWith('aircraft');
    s.players[0].faction = 'Sparta';
    s.cities[0].name = 'Sparta'; s.cities[1].name = 'Bern';
    s.players[0].name = 'Sparta'; s.players[1].name = 'Switzerland';
    s.cities[1].hp = 200;
    s.units = s.units.filter((u) => u.owner !== 0);
    const unit = spawnUnit(s, 0, scenario === 'siege-available' ? 'Phalangite' : 'Spearman', ring(s.cities[0].pos, 1)[1], false);
    if (scenario === 'resource-blocked') {
      spawnUnit(s, 0, 'Phalangite', ring(s.cities[0].pos, 1)[2], false);
      spawnUnit(s, 0, 'Phalangite', ring(s.cities[0].pos, 1)[4], false);
    }
    refreshVision(s);
    let save = coreFixture(s);
    if (air) save = save.replace(/"next_unit_id":\d+/, '"next_unit_id":901')
      .replace(/^\{/, `{"aircraft":[{"id":900,"kind":"Fighter","city":${s.cities[0].id},"hp":100}],`);
    await loadFixture(page, save, s.turn);
    if (air) await page.evaluate(() => {
      const st = (window as unknown as GameWindow).legatum.getState();
      st.set({ techOpen: false }); st.select({ kind: 'air', id: 900 }, true);
    });
    else await selectThing(page, 'unit', unit.id);
    await expect(page.locator('.unit-panel')).toBeVisible();
    await expectReasonsFit(page);
    await page.mouse.move(20, 25);
    await shot(page, size, scenario);
    if (baseline) return;
    const panel = page.locator('.unit-panel');
    await expect(panel.locator('button.primary')).toHaveCount(1);
    const layout = await panel.evaluate((el) => {
      const p = el.getBoundingClientRect();
      return { top: p.top, bottom: p.bottom, width: el.scrollWidth - el.clientWidth,
        panelOverflow: el.scrollHeight - el.clientHeight,
        clippedButtons: [...el.querySelectorAll('button')].filter((b) => {
          const r = b.getBoundingClientRect();
          return r.width > 0 && (r.left < p.left || r.right > p.right || r.top < p.top || r.bottom > p.bottom || b.scrollWidth > b.clientWidth + 1);
        }).map((b) => b.textContent),
        dimensions: [...el.querySelectorAll('.up-head, .up-stats, .actions, .unit-panel-body, .up-hints')].map((e) => ({ name: e.className, height: e.clientHeight, scroll: e.scrollHeight })),
        clipped: [...el.querySelectorAll('.unit-panel-body')].some((e) => e.scrollHeight > e.clientHeight + 1 && getComputedStyle(e).display !== 'contents') };
    });
    expect(layout.top).toBeGreaterThanOrEqual(0);
    expect(layout.bottom).toBeLessThanOrEqual(size.height);
    expect(layout.width).toBeLessThanOrEqual(1);
    expect(layout.panelOverflow).toBeLessThanOrEqual(1);
    expect(layout.clippedButtons).toEqual([]);
    expect(layout.clipped, JSON.stringify(layout.dimensions)).toBe(false);
    // Both window sizes use the city dock, with no command strip across the map.
    const dock = await page.locator('.left-dock').boundingBox();
    const box = await panel.boundingBox();
    if (size.width === 1000) {
      const corridor = await page.evaluate((hex) => {
        const map = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        const tile = (window as unknown as GameWindow).legatumMap.toScreen(hex);
        const x = map.left + tile.x, y = map.top + tile.y;
        if (x < map.left || x >= map.right || y < map.top || y >= map.bottom) return 0;
        // The sidebar is transparent between its floating cards. Only count surfaces crossing the selected tile's band.
        const islands = document.querySelectorAll('.unit-panel, .topbar, .minimap, .lens-legend, .map-lenses, .advisor-card, '
          + '.right-sidebar :is(.leader-ribbon, .lr-popover, .sidebar-goal, .sidebar-objective, .hud-card, .turn-details, .turn-action-dock)');
        let left = map.left, right = map.right;
        for (const island of islands) {
          const b = island.getBoundingClientRect();
          const style = getComputedStyle(island);
          if (!b.width || !b.height || style.visibility !== 'visible' || style.opacity === '0' || b.bottom <= y - 12 || b.top >= y + 12) continue;
          if (b.right <= x) left = Math.max(left, b.right);
          else if (b.left >= x) right = Math.min(right, b.left);
          else return 0;
        }
        return right - left;
      }, air ? s.cities[0].pos : unit.pos);
      expect(corridor, 'unobstructed width through the selected tile').toBeGreaterThanOrEqual(400);
    }
    expect(box!.x).toBe(dock!.x);
    expect(box!.width).toBe(dock!.width);
    expect(box!.y).toBeCloseTo(dock!.y, 0);
    const clear = await page.evaluate((positions) => {
      const w = window as unknown as GameWindow;
      const obstacles = [...document.querySelectorAll('.unit-panel, .map-lenses, .vp, .seatbar, .minimap, .topbar')]
        .map((el) => ({ name: el.className, box: el.getBoundingClientRect() }));
      const p = document.querySelector('.unit-panel')!.getBoundingClientRect();
      return {
        overlaps: obstacles.filter((o) => !o.name.includes('unit-panel') && p.left < o.box.right && p.right > o.box.left && p.top < o.box.bottom && p.bottom > o.box.top).map((o) => o.name),
        covered: positions.flatMap((h) => {
          const point = w.legatumMap.toScreen(h);
          return obstacles.filter(({ box: b }) => point.x + 12 > b.left && point.x - 12 < b.right && point.y + 12 > b.top && point.y - 12 < b.bottom).map((o) => o.name);
        }),
      };
    }, air ? [s.cities[0].pos] : [unit.pos, ...ring(unit.pos, 1)]);
    expect(clear.overlaps).toEqual([]);
    expect(clear.covered, 'selected tile and adjacent destinations remain visible').toEqual([]);
    if (scenario === 'fresh') {
      await selectThing(page, 'city', s.cities[0].id);
      const cityBox = await page.locator('.city-panel').boundingBox();
      expect(cityBox!.x).toBe(box!.x);
      expect(cityBox!.width).toBe(box!.width);
      await expect.poll(async () => (await page.locator('.city-panel').boundingBox())!.y).toBeCloseTo(box!.y, 0);
      // A unit clicked near the left edge must be revealed when the panel opens.
      await page.evaluate((id) => {
        const w = window as unknown as GameWindow & { legatumMap: { camera: { x: number; zoom: number } } };
        const st = w.legatum.getState();
        st.select(null);
        const at = st.views![st.seat].units.find((u) => u.id === id)!.pos;
        const point = w.legatumMap.toScreen(at);
        w.legatumMap.camera.x += (point.x - 120) / w.legatumMap.camera.zoom;
      }, unit.id);
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }), unit.id);
      await expect.poll(() => page.evaluate((id) => {
        const w = window as unknown as GameWindow, st = w.legatum.getState();
        const point = w.legatumMap.toScreen(st.views![st.seat].units.find((u) => u.id === id)!.pos);
        const panel = document.querySelector('.unit-panel')!.getBoundingClientRect();
        return point.x - 100 >= panel.right || point.x + 100 <= panel.left || point.y - 100 >= panel.bottom || point.y + 100 <= panel.top;
      }, unit.id)).toBe(true);
      const lens = page.getByRole('button', { name: /^Lens: / });
      const wasCollapsed = await lens.isVisible() && await lens.getAttribute('aria-expanded') !== 'true';
      await showMapOptions(page);
      await expect(page.getByRole('radiogroup', { name: 'Map lens', exact: true })).toBeVisible();
      if (wasCollapsed) await lens.click();
    }
    if (air) {
      const head = await panel.locator('.up-head').evaluate((e) => ({ scroll: e.scrollHeight, client: e.clientHeight }));
      expect(head.scroll, `aircraft head is whole (${JSON.stringify(head)})`).toBeLessThanOrEqual(head.client + 1);
      await expect(panel.locator('.up-hints .hint')).toBeInViewport({ ratio: 1 });
    }
    if (scenario === 'resource-blocked') {
      const ironReason = panel.locator('.improve-reason', { hasText: 'need 1 Iron. Your 2 Iron are all in use' });
      await expect(ironReason.first()).toBeVisible();
      await expect(ironReason.first().locator('.resource-reason-link')).toHaveAttribute('aria-label', 'Open Iron supply');
      for (const button of await panel.locator('.improve-row button.act').all()) await expect(button).toBeDisabled();
    }
    if (scenario === 'upgrade-available' || scenario === 'siege-available') {
      const row = panel.locator('.improve-row').filter({ has: page.locator('button.primary') });
      await row.getByRole('button', { name: 'Show explanation' }).click();
      await expect(page.locator('.tip-bubble.tip-pinned')).toContainText(scenario === 'upgrade-available' ? 'Upgrade cost' : 'Uses 1 Iron supply');
      await page.keyboard.press('Escape');
      if (scenario === 'upgrade-available') {
        await page.locator('[data-game-map]').focus();
        await page.keyboard.press('u');
      } else await row.locator('button.act').click();
      const result = await page.evaluate(() => {
        const st = (window as unknown as GameWindow).legatum.getState();
        return { orders: st.orders[st.seat], errors: st.errors[st.seat] };
      });
      expect(result.errors).toEqual([]);
      expect(result.orders).toContainEqual({ type: scenario === 'upgrade-available' ? 'UpgradeUnit' : 'UpgradeSiege', unit: unit.id });
    }
    if (scenario === 'fresh') {
      await panel.getByRole('button', { name: 'Move or attack' }).click();
      await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().mode)).toBe('move');
      await page.keyboard.press('Escape');
      await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().mode)).toBe('normal');
      await page.keyboard.press('f');
      await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().orders[0].some((o) => o.type === 'SleepUnit'))).toBe(true);
      await selectThing(page, 'unit', unit.id);
      await page.locator('[data-game-map]').focus();
      await page.keyboard.press('Space');
      await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().orders[0].some((o) => o.type === 'SkipUnit'))).toBe(true);
    }
  });
  // A promotion waiting is the panel's tallest state: the picker stands above the orders, and all Iron is in use.
  for (const [kind, ladder] of Object.entries(LADDERS)) test(`promotion waiting: ${kind}`, async ({ page }) => {
    for (const tier of [1, 2, 3]) {
      const s = improvementCity({ techs: ['Mathematics', 'IronWorking'] });
      s.players[0].faction = 'Sparta';
      s.units = s.units.filter((u) => u.owner !== 0);
      const at = ring(s.cities[0].pos, 1);
      const promoted = { xp: TIER_XP[tier - 1], promotions: ladder.slice(0, tier - 1) };
      const unit = kind === 'Fighter' ? null : Object.assign(spawnUnit(s, 0, kind as 'Spearman', at[1], false), promoted);
      for (const pos of [at[2], at[4]]) spawnUnit(s, 0, 'Phalangite', pos, false);
      refreshVision(s);
      let save = coreFixture(s);
      if (!unit) save = save.replace(/"next_unit_id":\d+/, '"next_unit_id":901')
        .replace(/^\{/, `{"aircraft":[${JSON.stringify({ id: 900, kind, city: s.cities[0].id, hp: 100, ...promoted })}],`);
      await loadFixture(page, save, s.turn);
      if (unit) await selectThing(page, 'unit', unit.id);
      else await page.evaluate(() => {
        const st = (window as unknown as GameWindow).legatum.getState();
        st.set({ techOpen: false }); st.select({ kind: 'air', id: 900 }, true);
      });
      const panel = page.locator('.unit-panel');
      await expect(panel.getByTestId('veteran-promotion-picker')).toContainText(`Tier ${tier}`);
      await expectReasonsFit(page);
      await page.mouse.move(20, 25);
      await shot(page, size, `promotion-${kind.toLowerCase()}-${tier}`);
      const fit = await panel.evaluate((el) => {
        const body = el.querySelector('.unit-panel-body')!, head = el.querySelector('.up-head')!;
        return { body: body.scrollHeight - body.clientHeight, head: head.scrollHeight - head.clientHeight, width: el.scrollWidth - el.clientWidth,
          parts: [...el.querySelectorAll('.up-head, .up-stats, .actions > *, .up-hints')].map((e) => `${e.className} ${Math.round(e.getBoundingClientRect().height)}`) };
      });
      // Move, Auto-explore and Ranged Attack share a row while their labels fit. With a longer label none is cut, runs past
      // the body or under its neighbour: the last button takes a row of its own.
      const crowded = () => panel.evaluate((el) => {
        const body = el.querySelector('.unit-panel-body')!;
        const row = [...el.querySelectorAll('.unit-movement-actions .act')].map((b) => ({ text: b.textContent, box: b.getBoundingClientRect(), cut: b.scrollWidth > b.clientWidth + 1 }));
        const bad = row.filter((b, i) => b.cut || b.box.right > body.getBoundingClientRect().right - 11 || (i > 0 && b.box.left < row[i - 1].box.right - 0.5 && b.box.top < row[i - 1].box.bottom - 0.5)).map((b) => b.text);
        return body.scrollWidth > body.clientWidth + 1 ? [...bad, 'the body scrolls sideways'] : bad;
      });
      expect.soft(await crowded(), `${kind} tier ${tier}: the Move row at rest`).toEqual([]);
      if (kind === 'Archer' && tier === 1) for (const label of ['Move', 'Ranged Attack', 'Auto-explore']) {
        await panel.locator('.unit-movement-actions .act', { hasText: label }).click();
        await page.mouse.move(20, 25);
        expect.soft(await crowded(), `the Move row after ${label}`).toEqual([]);
        expect.soft(await overflow(panel), `the panel fits after ${label}`).toBeLessThanOrEqual(1);
        await shot(page, size, `promotion-archer-1-${label.split(' ')[0].toLowerCase()}`);
        if (label !== 'Auto-explore') await page.keyboard.press('Escape');
      }
      for (const over of ['body', 'head', 'width'] as const) expect.soft(fit[over], `${kind} tier ${tier} ${over} fits (${JSON.stringify(fit)})`).toBeLessThanOrEqual(1);
    }
  });
  // A damaged unit adds Heal: in a short window its three idle orders share one row.
  for (const [kind, short] of [['Spearman', 'Iron'], ['Archer', 'Iron'], ['Spearman', 'Gold']] as const) test(`promotion waiting: damaged ${kind}, short of ${short}`, async ({ page }) => {
    const s = improvementCity({ techs: ['Mathematics', 'IronWorking'] });
    s.players[0].faction = 'Sparta';
    s.units = s.units.filter((u) => u.owner !== 0);
    const at = ring(s.cities[0].pos, 1);
    const unit = Object.assign(spawnUnit(s, 0, kind, at[1], false), { hp: 60, xp: TIER_XP[0] });
    if (short === 'Gold') s.players[0].gold = 0;
    else for (const pos of [at[2], at[4]]) spawnUnit(s, 0, 'Phalangite', pos, false);
    refreshVision(s);
    await loadFixture(page, coreFixture(s), s.turn);
    await selectThing(page, 'unit', unit.id);
    const panel = page.locator('.unit-panel');
    await expect(panel.getByTestId('veteran-promotion-picker')).toBeVisible();
    await expect(panel.getByRole('button', { name: 'Heal' })).toBeVisible();
    await expectReasonsFit(page);
    await page.mouse.move(20, 25);
    await shot(page, size, `promotion-damaged-${kind.toLowerCase()}${short === 'Gold' ? '-gold' : ''}`);
    const fit = await panel.evaluate((el) => {
      const body = el.querySelector('.unit-panel-body')!;
      const orders = [...el.querySelectorAll<HTMLElement>('.unit-orders .act-pair .act')];
      return { body: body.scrollHeight - body.clientHeight, rows: new Set(orders.map((b) => Math.round(b.getBoundingClientRect().top))).size,
        clipped: orders.filter((b) => b.scrollWidth > b.clientWidth + 1).map((b) => b.textContent) };
    });
    expect(fit.clipped).toEqual([]);
    if (size.height === 600) expect(fit.rows, 'Fortify, Heal and Skip share a row').toBe(1);
    expect(fit.body, `a damaged unit fits (${JSON.stringify(fit)})`).toBeLessThanOrEqual(1);
  });
  test('queued Siege and aircraft upgrades reduce the next land upgrade treasury', async ({ page }) => {
    const s = improvementCity({ techs: ['Mathematics', 'IronWorking', 'Feudalism', 'Electricity', 'AutonomousSystems', 'JetEngines', 'StealthTechnology'] });
    s.units = s.units.filter((u) => u.owner !== 0);
    const siege = spawnUnit(s, 0, 'Phalangite', ring(s.cities[0].pos, 1)[1], false);
    const next = spawnUnit(s, 0, 'Spearman', ring(s.cities[0].pos, 1)[2], false);
    const silicon = tileIndex(ring(s.cities[0].pos, 3)[5], s.width, s.height);
    s.terrain[silicon] = 'Hills'; s.resource![silicon] = 'Silicon';
    s.improved![tileIndex(ring(s.cities[0].pos, 3)[2], s.width, s.height)] = 1; // The Iron Mine leaves one slot for the next upgrade.
    s.players[0].gold = 600;
    refreshVision(s);
    const save = coreFixture(s).replace(/"next_unit_id":\d+/, '"next_unit_id":901')
      .replace(/^\{/, `{"aircraft":[{"id":900,"kind":"Fighter","city":${s.cities[0].id},"hp":100}],`);
    await loadFixture(page, save, s.turn);
    await selectThing(page, 'unit', siege.id);
    await page.locator('.unit-panel .improve-row').filter({ hasText: 'Siege' }).locator('button.act').click();
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select({ kind: 'air', id: 900 }, true));
    await page.locator('[data-testid="air-wing"] .improve-row button.act').click();
    await selectThing(page, 'unit', next.id);
    const amounts = await page.evaluate(() => {
      const st = (window as unknown as GameWindow).legatum.getState();
      const view = st.views![st.seat];
      const siegeOrder = st.orders[st.seat].find((o) => o.type === 'UpgradeSiege');
      const siege = view.units.find((u) => u.id === (siegeOrder && 'unit' in siegeOrder ? siegeOrder.unit : -1))!;
      const air = view.aircraft!.find((a) => a.id === 900)!;
      return { gold: view.economy.gold, reduced: view.economy.gold - siege.siege_offer!.price.total - air.upgrade_cost!, errors: st.errors[st.seat], orders: st.orders[st.seat] };
    });
    expect(amounts.errors).toEqual([]);
    expect(amounts.orders.map((o) => o.type)).toEqual(['UpgradeSiege', 'UpgradeAircraft']);
    await expect(page.locator('.gold-stat [data-celebration-counter="gold"]')).toContainText(amounts.reduced.toLocaleString('en-US'));
    const row = page.locator('.unit-panel .improve-row').filter({ hasText: 'Upgrade to' });
    await row.getByRole('button', { name: 'Show explanation' }).click();
    await expect(page.locator('.tip-bubble.tip-pinned')).toContainText(`Treasury: ${amounts.reduced.toLocaleString('en-US')} Gold`);
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, 'queued-siege-air-next-upgrade');
  });
  test('role actions and a selected unit beside the call to arms', async ({ page }) => {
    if (baseline) return;
    for (const kind of ['Scout', 'Settler', 'Archer'] as const) {
      const state = improvementCity({ techs: [] });
      state.units = state.units.filter((u) => u.owner !== 0);
      const unit = spawnUnit(state, 0, kind, ring(state.cities[0].pos, 1)[1], false);
      refreshVision(state);
      await loadFixture(page, coreFixture(state), state.turn);
      await selectThing(page, 'unit', unit.id);
      const panel = page.locator('.unit-panel');
      await expect(panel.locator('button.primary')).toHaveCount(1);
      await expect(panel.locator('button.primary')).toContainText(kind === 'Scout' ? 'Auto-explore' : kind === 'Settler' ? 'Found City' : 'Move');
      await expectReasonsFit(page);
      await shot(page, size, `role-${kind.toLowerCase()}`);
      const fit = await panel.evaluate((el) => {
        const body = el.querySelector('.unit-panel-body')!;
        return { scroll: body.scrollHeight, client: body.clientHeight };
      });
      expect(fit.scroll, `${kind} actions fit at scroll zero (${JSON.stringify(fit)})`).toBeLessThanOrEqual(fit.client + 1);
    }
    await loadFixture(page, callToArmsCoreSave(), 16);
    await page.evaluate(() => {
      const st = (window as unknown as GameWindow).legatum.getState();
      const unit = st.views![st.seat].units.find((u) => u.owner === st.views![st.seat].me)!;
      st.select({ kind: 'unit', id: unit.id }, true);
    });
    await expect(page.locator('.unit-panel')).toBeVisible();
    const answer = page.getByRole('button', { name: /Answer call to arms/ }).first();
    await expect(answer).toBeVisible();
    await expect(page.locator('.unit-panel button.primary')).toHaveCount(0);
    await page.mouse.move(size.width / 2, 5);
    await shot(page, size, 'call-to-arms-unit');
    await answer.click();
    await expect(page.locator('.call-card')).toBeVisible();
    await page.locator('.call-card').getByRole('button', { name: 'Decline', exact: true }).click();
    await expect(page.locator('.call-card')).toHaveCount(0);
  });

});
