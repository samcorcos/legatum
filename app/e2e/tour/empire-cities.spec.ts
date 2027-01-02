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

    // Two cities with nothing to build stand after the one under attack. A build in one opens the other, and the view stays.
    await changeView(page, (v) => {
      for (const c of v.cities.filter((c) => c.owner === v.me && c.name !== 'Lucerne').slice(0, 2)) Object.assign(c.detail!, { producing: null, production_queue: [], production_stall: null });
    });
    await expect(page.locator('.ec-table .needs')).toHaveCount(3);
    await rows.nth(1).click();
    const city = page.locator('.city-panel .cp-name'), first = await city.textContent();
    await shot(page, size, 'empire-cities-choose');
    await page.locator('.city-panel .production-choice:not(.unavailable) .prod-build, .city-panel .production-choice:not(.unavailable) button').filter({ hasText: 'Build' }).first().click();
    await expect(city).not.toHaveText(first!);
    await expect(page.locator('.ec-table .needs')).toHaveCount(2);
    expect(await share(page)).toBe(1);
    await page.keyboard.press('Escape');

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
    expect(await panel.evaluate((b) => b.scrollWidth - b.clientWidth)).toBe(0);
    await page.locator('.ec-focus').first().click();
    await expect(page.getByTestId('province-focus')).toBeVisible();
    await shot(page, size, 'empire-cities-25');

    // The wide table takes room from the map, which still shows all the land and never starts to change back.
    const before = await zoom(page);
    const wider = page.getByRole('button', { name: 'All columns' });
    await expect(wider).toBeInViewport();
    await wider.evaluate((button: HTMLElement) => {
      const w = window as unknown as { leastShare: number; legatumMap: { camera: { table?: { empire?: number } } } };
      w.leastShare = 1;
      const watch = () => { w.leastShare = Math.min(w.leastShare, w.legatumMap.camera.table?.empire ?? 0); requestAnimationFrame(watch); };
      watch();
      button.click();
    });
    await expect.poll(async () => (await page.locator('.empire-panel').boundingBox())!.width).toBe(560);
    expect(await page.evaluate(() => (window as unknown as { leastShare: number }).leastShare)).toBe(1);
    expect(await zoom(page)).toBeLessThanOrEqual(before);
    await panel.evaluate((b) => b.scrollTo(0, 0));
    await shot(page, size, 'empire-cities-all-columns');
    await page.getByRole('button', { name: 'Fewer columns' }).click();
    await expect.poll(() => zoom(page)).toBeCloseTo(before, 5);

    // Someone who watches through this empire's eyes: who runs what, with nothing to press.
    await page.evaluate(() => {
      const game = (window as unknown as GameWindow).legatum, s = game.getState();
      game.setState({ observer: { ...s.observer, active: true, perspective: s.views![s.seat]!.me } });
    });
    await expect(page.getByText('Run by hand')).toBeVisible();
    await expect(page.locator('.ec-group button')).toHaveCount(0);
    await shot(page, size, 'empire-cities-watching');
  });

  test('an opened city stands between the two panels, and the map buttons go back with the close map', async ({ page }) => {
    await openEmpire(page, 'p892-race-panel-t203', 203);
    const buttons = async () => (await page.locator('.empire-switch').boundingBox())!.x, place = await buttons();
    await page.keyboard.press('c');
    const rows = page.getByTestId('empire-city');
    const mapAt = () => page.evaluate(() => { const { x, y, zoom } = (window as unknown as { legatumMap: { camera: { x: number; y: number; zoom: number } } }).legatumMap.camera; return [x * zoom, y * zoom].map(Math.round); });
    const home = await mapAt();
    for (const i of [1, 2, 5]) {
      await rows.nth(i).click();
      await expect(page.locator('.city-panel')).toBeVisible();
      await page.waitForTimeout(1000);
      const at = await page.evaluate(() => {
        const w = window as unknown as GameWindow & { legatumMap: { toScreen(hex: unknown): { x: number } } }, s = w.legatum.getState(), sel = s.selection as { id: number };
        return { x: w.legatumMap.toScreen(s.views![s.seat]!.cities.find((c) => c.id === sel.id)!.pos).x, left: document.querySelector('.city-panel')!.getBoundingClientRect().right, right: document.querySelector('.empire-panel')!.getBoundingClientRect().left };
      });
      expect(at.x, JSON.stringify(at)).toBeGreaterThan(at.left);
      expect(at.x, JSON.stringify(at)).toBeLessThan(at.right);
    }
    expect(await mapAt()).not.toEqual(home);
    // With the city closed, the map shows all the land again.
    await page.keyboard.press('Escape');
    await expect(page.locator('.city-panel')).toHaveCount(0);
    await expect.poll(mapAt).toEqual(home);
    await page.getByRole('button', { name: 'All columns' }).click();
    await expect.poll(buttons).toBe(place - 208);
    // With every column, the panel makes room for a city in a small window and grows again as the map goes back: both end in the Empire view.
    await page.waitForTimeout(500);
    const wide = await mapAt();
    await rows.nth(5).click();
    await expect(page.locator('.city-panel')).toBeVisible();
    await page.waitForTimeout(1000);
    await page.keyboard.press('Escape');
    await expect.poll(buttons).toBe(place - 208);
    await page.waitForTimeout(1000);
    expect([await share(page), await mapAt()]).toEqual([1, wide]);
    await shot(page, size, 'empire-cities-closed-with-all-columns');
    await page.getByRole('button', { name: 'Tactical', exact: true }).click();
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(0);
    await expect.poll(buttons).toBe(place);
    await shot(page, size, 'empire-cities-back-on-the-close-map');
  });

  test.describe('on a touch screen', () => {
    test.use({ hasTouch: true });
    test('the card of a tapped tile stays off the panel, beside the wide table too', async ({ page }) => {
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
      await page.keyboard.press('c');
      await page.getByRole('button', { name: 'All columns' }).click();
      await expect.poll(async () => (await panel.boundingBox())!.width).toBe(560);
      await tap('empire-touch-card-wide');
      // A longer card, where a unit can go: the tapped tile, over the middle of the window, stays in view above it.
      await page.keyboard.press('Escape');
      await page.getByRole('button', { name: 'Fewer columns' }).click();
      await expect.poll(async () => (await panel.boundingBox())!.width).toBe(352);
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
      const clearOfOrders = async () => {
        const orders = (await page.locator('.unit-panel').boundingBox())!, card = (await tile.boundingBox())!;
        expect(card.x).toBeGreaterThanOrEqual(orders.x + orders.width);
        return card;
      };
      const card = await clearOfOrders();
      expect(card.x + card.width).toBeLessThanOrEqual((await panel.boundingBox())!.x);
      await shot(page, size, 'empire-touch-card-move');
      // Beside the wide table too, which a small window doesn't offer with a unit open.
      if (size.width > 1000) {
        await page.getByRole('button', { name: 'All columns' }).click();
        await expect.poll(async () => (await panel.boundingBox())!.width).toBe(560);
        await page.waitForTimeout(500);
        await page.touchscreen.tap(at.x, at.y);
        await expect(tile).toBeVisible();
        const beside = await clearOfOrders();
        expect(beside.x + beside.width).toBeLessThanOrEqual((await panel.boundingBox())!.x);
        await shot(page, size, 'empire-touch-card-move-wide');
      }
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
