import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { siegeFixture } from '../src/test/siegeFixture';
import type { Hex } from '../src/types';
import { loadFixture, stageHallReport, type GameWindow } from './tour/helpers';

// A city the camera brings into view shows its whole banner, not only its tile: the name says which city it is (#2535).
type MapWindow = GameWindow & { legatumMap: {
  toScreen(hex: Hex): { x: number; y: number }; camera: { x: number; y: number; zoom: number }; redraw(): void;
  banners: { city: number; cover: { x: number; y: number; w: number; h: number } }[];
} };

/** Every drawn panel that overlaps the city's banner. */
const coveredBy = (page: Page, id: number) => page.evaluate((id) => {
  const map = (window as unknown as MapWindow).legatumMap, o = document.querySelector('[data-game-map]')!.getBoundingClientRect();
  const { cover } = map.banners.find((b) => b.city === id)!;
  const left = cover.x + o.left, top = cover.y + o.top, right = left + cover.w, bottom = top + cover.h;
  const panels = [...document.querySelectorAll('.game .moment-lane, .game .report, .game .vp, .topbar, .left-dock > *, .seatbar > *, .minimap, .map-lenses')];
  const out = panels.filter((el) => {
    const b = el.getBoundingClientRect();
    return b.width && b.height && left < b.right && right > b.left && top < b.bottom && bottom > b.top;
  }).map((el) => el.className);
  return left < 0 || top < 0 || right > innerWidth || bottom > innerHeight ? [...out, 'window edge'] : out;
}, id);

/** Moves the map so the city's tile stands at this share of the window. */
const placeCity = (page: Page, hex: Hex, at: { x: number; y: number }) => page.evaluate(({ hex, at }) => {
  const map = (window as unknown as MapWindow).legatumMap;
  const p = map.toScreen(hex), o = document.querySelector('[data-game-map]')!.getBoundingClientRect(), zoom = map.camera.zoom;
  map.camera.x += (p.x + o.left - at.x * innerWidth) / zoom;
  map.camera.y += (p.y + o.top - at.y * innerHeight) / zoom;
  map.redraw();
}, { hex, at });

const STARTS = [0.35, 0.6, 0.85].flatMap((x) => [0.3, 0.65].map((y) => ({ x, y })));

for (const [width, height] of [[1000, 600], [1440, 900]]) test.describe(`a city brought into view at ${width}×${height}`, () => {
  test.use({ viewport: { width, height } });

  async function start(page: Page) {
    const setup = siegeFixture({ fresh: true, alarms: 2 });
    setup.fixture.cities.find((c) => c.id === setup.own)!.name = 'Constantinople';
    await loadFixture(page, coreFixture(setup.fixture), 2);
    const pos = setup.fixture.cities.find((c) => c.id === setup.own)!.pos;
    return { id: setup.own, pos };
  }

  test('selecting it leaves its banner clear of the panels, siege alerts included', async ({ page }, info) => {
    const { id, pos } = await start(page);
    await expect(page.locator('.siege-card').first()).toBeVisible();
    const covered: string[] = [];
    // Far out the banner is wider than the tile's margin; close in, a small window has little room for either.
    for (const zoom of [0.6, 1.2, 2]) for (const at of STARTS) {
      await page.evaluate((zoom) => { (window as unknown as MapWindow).legatumMap.camera.zoom = zoom; }, zoom);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
      await expect(page.locator('.city-panel')).toHaveCount(0);
      await placeCity(page, pos, at);
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }), id);
      await expect(page.locator('.city-panel')).toBeVisible();
      await page.waitForTimeout(700);
      const by = await coveredBy(page, id);
      if (by.length) covered.push(`zoom ${zoom} from ${at.x},${at.y}: ${by.join(' + ')}`);
      if (at.x === 0.85) await page.screenshot({ path: info.outputPath(`select-${zoom}-${at.y}.png`), animations: 'disabled' });
    }
    expect(covered).toEqual([]);
  });

  test('a legendary moment there leaves its banner clear of the card and the panels', async ({ page }, info) => {
    const { id, pos } = await start(page);
    const covered: string[] = [];
    for (const at of STARTS.filter((s) => s.y === 0.3)) {
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ report: null, focus: null, reportOpen: false }));
      await expect(page.locator('.moment-card')).toHaveCount(0);
      await placeCity(page, pos, at);
      await stageHallReport(page, [{ type: 'ProductionCompleted', city: id, owner: 0, item: { kind: 'Building', building: 'HighlandParkFordPlant' } }]);
      await expect(page.locator('.moment-card')).toBeVisible();
      await page.waitForTimeout(900);
      const by = await coveredBy(page, id);
      if (by.length) covered.push(`from ${at.x},${at.y}: ${by.join(' + ')}`);
      await page.screenshot({ path: info.outputPath(`legendary-${at.x}.png`), animations: 'disabled' });
    }
    expect(covered).toEqual([]);
  });
});
