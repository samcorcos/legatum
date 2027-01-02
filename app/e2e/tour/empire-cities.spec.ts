// The Cities section of the Empire view (issue 4798): a few cities and 25 in provinces, a build chosen without leaving, and every column.
// `EmpireCities.test.tsx` runs everywhere; this needs a graphics card.
import { test, expect } from '../fixtures';
import { changeView, MAP_ARGS, needsTheMap, openEmpire, share, toEmpire, zoom } from './empireMap';
import type { PlayerView } from '../../src/types';
import { shot, SIZES, type GameWindow } from './helpers';

needsTheMap();
test.use({ channel: 'chromium', launchOptions: { args: MAP_ARGS } });

for (const size of SIZES) test.describe(`the Empire view's Cities ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(180_000);

  test('a few cities, a build chosen from the list, 25 cities in provinces, and every column', async ({ page }) => {
    await openEmpire(page, 'p892-race-panel-t203', 203);
    await page.keyboard.press('c');
    const rows = page.getByTestId('empire-city'), panel = page.locator('.ep-body');
    await expect(rows.first()).toBeVisible();
    await shot(page, size, 'empire-cities');

    // Three cities with nothing to build stand after the one under attack. Stepping through all three stays in Cities without moving the camera.
    await changeView(page, (v) => {
      for (const c of v.cities.filter((c) => c.owner === v.me && c.name !== 'Lucerne').slice(0, 3)) Object.assign(c.detail!, { producing: null, production_queue: [], production_stall: null });
    });
    const zoomBefore = await zoom(page);
    await expect(page.locator('.ec-table .needs')).toHaveCount(4);
    await rows.nth(1).click();
    const city = page.locator('.city-panel .cp-name');
    const seenCities = new Set<string>();
    for (let step = 0; step < 3; step++) {
      const current = (await city.textContent())!;
      expect(seenCities.has(current)).toBe(false);
      seenCities.add(current);
      // Workspace starts to the right of the city panel, never overlapping it.
      const [cp, ep] = [(await page.locator('.city-panel').boundingBox())!, (await page.locator('.empire-panel').boundingBox())!];
      expect(ep.x).toBeGreaterThanOrEqual(cp.x + cp.width - 1);
      if (step === 0) await shot(page, size, 'empire-cities-choose');
      await page.locator('.city-panel .production-choice:not(.unavailable) .prod-build, .city-panel .production-choice:not(.unavailable) button').filter({ hasText: 'Build' }).first().click();
    }
    expect(seenCities.size).toBe(3);
    await expect(page.locator('.ec-table .needs')).toHaveCount(1);
    expect([await share(page), await zoom(page)]).toEqual([1, zoomBefore]);
    await page.keyboard.press('Escape');
    await page.keyboard.press('c');

    await changeView(page, (v) => {
      // Each on a tile of its own: the 3D map refuses two cities on one.
      const free = v.tiles.flatMap((t, i) => {
        const r = Math.floor(i / v.width), pos = { q: i % v.width - Math.floor(r / 2), r };
        return t.owner === v.me && t.terrain !== 'Ocean' && t.terrain !== 'Coast' && !v.cities.some((c) => c.pos.q === pos.q && c.pos.r === pos.r) ? [pos] : [];
      });
      const own = v.cities.filter((c) => c.owner === v.me), names = ['Lausanne', 'Winterthur', 'Schaffhausen', 'Fribourg', 'Solothurn', 'Bellinzona', 'Rapperswil', 'Chur', 'Sion', 'Aarau', 'Zug', 'Schwyz', 'Altdorf', 'Glarus', 'Herisau', 'Liestal', 'Arbon'];
      for (let i = 0; own.length + i < 25; i++) v.cities.push({ ...structuredClone(own[i % own.length]!), id: 9000 + i, pos: free[i * 2]!, name: names[i]!, is_capital: false });
      const all = v.cities.filter((c) => c.owner === v.me), of = (k: number) => all.slice(5 + 5 * k, 10 + 5 * k);
      v.provinces = { hand_run: all.slice(0, 5).map((c) => c.id), free_choice: true, next_name: null, replacements: [], offer: false,
        provinces: ['Thurgau', 'Engadin', 'Ticino', 'Graubünden'].map((name, k) => ({ id: k + 1, name, focus: (['Balanced', 'Industry', 'Gold', 'Science'] as const)[k]!, cities: of(k).map((c) => c.id) })) };
      for (let k = 0; k < 4; k++) for (const c of of(k)) c.detail!.province = k + 1;
    });
    await expect(rows).toHaveCount(25);
    await expect(page.locator('.ec-table thead th')).toHaveCount(8);
    expect(await panel.evaluate((b) => b.scrollWidth - b.clientWidth)).toBe(0);
    await expect(page.getByTestId('province-focus').first()).toBeVisible();
    await shot(page, size, 'empire-cities-25');

    // Someone who watches through this empire's eyes: who runs what, with nothing to press.
    await page.evaluate(() => {
      const game = (window as unknown as GameWindow).legatum, s = game.getState();
      game.setState({ observer: { ...s.observer, active: true, perspective: s.views![s.seat]!.me } });
    });
    await expect(page.getByText('Run by hand')).toBeVisible();
    await expect(page.locator('.ec-group button')).toHaveCount(0);
    await shot(page, size, 'empire-cities-watching');
  });

  test('opening and closing Cities leaves the Empire map camera and Overview column unchanged', async ({ page }) => {
    await openEmpire(page, 'p892-race-panel-t203', 203);
    const buttons = async () => (await page.locator('.empire-switch').boundingBox())!.x, place = await buttons();
    const mapAt = () => page.evaluate(() => { const { x, y, zoom } = (window as unknown as { legatumMap: { camera: { x: number; y: number; zoom: number } } }).legatumMap.camera; return [x * zoom, y * zoom].map(Math.round); });
    const home = await mapAt();
    await page.keyboard.press('c');
    await expect(page.locator('.empire-panel')).toHaveAttribute('data-workspace', 'true');
    await page.getByTestId('empire-city').nth(1).click();
    await expect(page.locator('.city-panel')).toBeVisible();
    // Workspace sits cleanly to the right of the city panel.
    const [cp, ep] = [(await page.locator('.city-panel').boundingBox())!, (await page.locator('.empire-panel').boundingBox())!];
    expect(ep.x).toBeGreaterThanOrEqual(cp.x + cp.width - 1);
    await page.keyboard.press('Escape');
    await expect(page.locator('.empire-panel')).not.toHaveAttribute('data-workspace');
    await page.keyboard.press('Escape');
    await expect(page.locator('.city-panel')).toHaveCount(0);
    await expect.poll(mapAt).toEqual(home);
    expect([await share(page), await buttons()]).toEqual([1, place]);
    await shot(page, size, 'empire-cities-closed-back-on-empire');
    await page.getByRole('button', { name: 'Tactical', exact: true }).click();
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(0);
    await expect.poll(buttons).toBe(place);
    await shot(page, size, 'empire-cities-back-on-the-close-map');
  });

  test.describe('on a touch screen', () => {
    test.use({ hasTouch: true });
    test('the card of a tapped tile stays off the Empire Overview column', async ({ page }) => {
      await openEmpire(page, 'p892-race-panel-t203', 203);
      const tile = page.locator('.map-touch-card'), panel = page.locator('.empire-panel');
      const tap = async (name: string) => {
        const side = (await panel.boundingBox())!;
        await page.touchscreen.tap(side.x / 2, size.height / 2);
        await expect(tile).toBeVisible();
        const card = (await tile.boundingBox())!;
        expect(card.x).toBeGreaterThan(0);
        // The tapped tile stays in view over it.
        expect(card.y).toBeGreaterThan(size.height / 2);
        expect(card.x + card.width).toBeLessThan(side.x);
        expect(card.y + card.height).toBeLessThan((await page.locator('.empire-switch').boundingBox())!.y);
        await shot(page, size, name);
      };
      await tap('empire-touch-card');
      await page.keyboard.press('Escape');
      await page.evaluate(() => {
        const game = (window as unknown as { legatum: { getState(): { seat: number; views: PlayerView[] }; setState(s: object): void } }).legatum, s = game.getState(), v = s.views[s.seat]!;
        game.setState({ selection: { kind: 'unit', id: v.units.find((u) => u.owner === v.me && u.military)!.id } });
      });
      const side = (await page.locator('.unit-panel').boundingBox())!;
      const spots = await page.evaluate((from) => {
        const w = window as unknown as { legatum: { getState(): { seat: number; views: PlayerView[] } }; legatumMap: { toScreen(h: { q: number; r: number }): { x: number; y: number } } };
        const s = w.legatum.getState(), v = s.views[s.seat]!, taken = new Set([...v.units, ...v.cities].map((o) => `${o.pos.q},${o.pos.r}`)), map = document.querySelector('canvas.map-canvas')!.getBoundingClientRect();
        // Open land beside the unit's panel and over the middle of the window, where the card opens at the bottom: the lowest first.
        return v.tiles.flatMap((t, i) => {
          const r = Math.floor(i / v.width), h = { q: i % v.width - (r - (r & 1)) / 2, r }, p = w.legatumMap.toScreen(h);
          return t.owner === null && t.explored && !['Mountains', 'Coast', 'Ocean'].includes(t.terrain!) && !taken.has(`${h.q},${h.r}`) && p.y <= map.height / 2 && map.left + p.x > from ? [{ x: map.left + p.x, y: map.top + p.y }] : [];
        }).sort((a, b) => b.y - a.y).slice(0, 12);
      }, side.x + side.width + 8);
      expect(spots.length).toBeGreaterThan(0);
      let at = spots[0]!;
      for (at of spots) {
        await page.touchscreen.tap(at.x, at.y);
        await expect(tile).toBeVisible();
        if ((await tile.textContent())!.includes('Move to')) break;
      }
      await expect(tile).toContainText('Move to');
      expect((await tile.boundingBox())!.y).toBeGreaterThan(at.y);
      const orders = (await page.locator('.unit-panel').boundingBox())!, card = (await tile.boundingBox())!;
      expect(card.x).toBeGreaterThanOrEqual(orders.x + orders.width);
      expect(card.x + card.width).toBeLessThanOrEqual((await panel.boundingBox())!.x);
      await shot(page, size, 'empire-touch-card-move');
    });
  });

  test('someone who only watches: one Turn report, and the bar covers no button', async ({ page }) => {
    await openEmpire(page, 'p892-race-panel-t203', 203);
    const clear = async (name: string) => {
      // The map starts again for someone who only watches.
      await toEmpire(page);
      const buttons = page.locator('.empire-switch button');
      await expect(buttons).toHaveCount(2);
      const bar = page.locator('.observer-bar'), report = page.getByRole('button', { name: /^Turn report/ });
      await expect(bar).toBeVisible();
      await expect(report).toHaveCount(1);
      await shot(page, size, name);
      for (const b of [report, ...await buttons.all()])
        expect(await b.evaluate((e) => { const r = e.getBoundingClientRect(); return [[r.left + 3, r.top + 3], [r.right - 3, r.bottom - 3]].every(([x, y]) => e.contains(document.elementFromPoint(x!, y!))); })).toBe(true);
    };
    const set = (watch: 'ai' | 'out') => page.evaluate((watch) => {
      const game = (window as unknown as { legatum: { getState(): { observer: object; spectator: object; seat: number; views: PlayerView[] }; setState(s: object): void } }).legatum, s = game.getState();
      const views = structuredClone(s.views), v = views[s.seat]!;
      if (watch === 'out') v.players.find((p) => p.id === v.me)!.alive = false;
      game.setState({ views, observer: { ...s.observer, active: watch === 'ai' } });
    }, watch);
    await set('ai');
    await clear('empire-watching');
    await set('out');
    // A player who is out first sees the end of their game.
    await page.getByRole('button', { name: 'Watch the rest of the game' }).click();
    // The 3D map starts again with God view. The engine, where they still live, has just sent that view, so they are put out of it again.
    await expect(page.locator('canvas.map-canvas')).toHaveAttribute('data-map-mode', '2d');
    await expect(page.locator('canvas.map-canvas')).toHaveAttribute('data-map-mode', '3d', { timeout: 60_000 });
    await expect(page.getByText('Starting the 3D map')).toHaveCount(0, { timeout: 60_000 });
    await set('out');
    await expect(page.locator('.ep-needs, .siege-alerts')).toHaveCount(0);
    await clear('empire-eliminated');
  });
});
