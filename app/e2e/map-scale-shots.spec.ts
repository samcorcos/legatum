// Review shots for the map's world scale: a large town with a world wonder, painted improvements and a unit around it,
// at the opening zoom and close up, on a 2x screen. Run on the cloud box with MAP_SCALE_SHOTS set to an output folder:
//   MAP_SCALE_SHOTS=/tmp/scale npx playwright test e2e/map-scale-shots.spec.ts
import { test as base, expect, type Page } from '@playwright/test';
import { createServer } from 'vite';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { coreFixture } from '../src/test/coreFixture';
import { improvementCity } from '../src/test/improvementsFixture';
import { idxOf } from '../src/test/fixtureEngine';
import { ring } from '../src/hex';
import type { useGame } from '../src/store';
import type { BuildingKind, Resource, TechId, Terrain } from '../src/types';

const output = process.env.MAP_SCALE_SHOTS;
/** The world wonder to stand beside the town (MAP_SCALE_WONDER, default the Grand Canal). */
const wonder = (process.env.MAP_SCALE_WONDER ?? 'GrandCanal') as BuildingKind;
type MapWindow = Window & { legatum: typeof useGame; legatumMap: { camera: { zoom: number }; redraw(): void; terrain: { missing: number; level: number; wanted: number } } };

const test = base.extend<{}, { devURL: string }>({
  devURL: [async ({}, use) => {
    const server = await createServer({ server: { host: '127.0.0.1', port: 0, strictPort: false } });
    await server.listen();
    try {
      const address = server.httpServer!.address();
      if (!address || typeof address === 'string') throw new Error('Vite did not bind');
      await use(`http://127.0.0.1:${address.port}`);
    } finally { await server.close(); }
  }, { scope: 'worker' }],
  baseURL: async ({ devURL }, use) => { await use(devURL); },
});

function scene() {
  const s = improvementCity({ techs: ['Education', 'Gunpowder', 'Industrialization', 'Combustion', 'Electricity'] as TechId[] });
  const c = s.cities[0];
  c.population = 10;
  s.resource = s.terrain.map(() => null);
  s.improved = s.terrain.map(() => 0);
  const put = (h: { q: number; r: number }, terrain: Terrain, resource: Resource | null, improved: boolean) => {
    const i = idxOf(s, h);
    s.terrain[i] = terrain; s.resource![i] = resource; s.improved![i] = improved ? 1 : 0;
  };
  const r1 = ring(c.pos, 1), r2 = ring(c.pos, 2);
  put(r1[0], 'Plains', 'Wheat', true);
  put(r1[1], 'Plains', 'Niter', true);
  put(r1[2], 'Hills', 'Copper', true);
  put(r1[4], 'Grassland', 'Cattle', true);
  put(r1[5], 'Plains', 'Oil', true);
  put(r2[2], 'Hills', 'Stone', true);
  put(r2[6], 'Plains', 'Wheat', true);
  // The wonder on the remaining ring-1 tile, as in a real game.
  const tile = idxOf(s, r1[3]);
  s.terrain[tile] = 'Grassland';
  c.buildings.push(wonder);
  s.landmark = Array(s.terrain.length).fill(null);
  s.landmark[tile] = { building: wonder, city: c.id, of: c.owner };
  // The wonder's tile is left clear so its painting reads whole; one unit stands in the town.
  for (const u of s.units) if (u.pos.q === r1[3].q && u.pos.r === r1[3].r) u.pos = { ...r2[9] };
  const mine = s.units.find((u) => u.owner === c.owner);
  if (mine) mine.pos = { ...c.pos };
  return { game: coreFixture(s), at: c.pos };
}

async function open(page: Page, game: string) {
  await page.addInitScript(({ game }) => {
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 12, names: ['Ada'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    localStorage.setItem('legatum.intro.v1', 'off');
  }, { game });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('12');
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

/** Waits until the zoom's own chunk level is drawn with none missing or stale. A failure carries the cache's counters. */
async function settle(page: Page) {
  // The counters are the last draw's: let the redraw at the new camera happen first.
  await page.evaluate(() => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done()))));
  const stats = () => page.evaluate(() => (window as unknown as MapWindow).legatumMap.terrain);
  try {
    await expect.poll(async () => { const t = await stats(); return t.missing === 0 && t.level === t.wanted; }, { timeout: 30_000 }).toBe(true);
  } catch (e) { throw new Error(`map did not settle: ${(e as Error).message}\n${JSON.stringify(await stats())}`); }
}

test.use({ viewport: { width: 1440, height: 900 }, browserName: 'chromium', deviceScaleFactor: 2, ...(process.env.PW_CHROMIUM ? { launchOptions: { executablePath: process.env.PW_CHROMIUM } } : {}) });

test('map world scale: town, wonder, improvements and a unit', async ({ page }) => {
  test.skip(!output, 'review shots only: set MAP_SCALE_SHOTS');
  test.setTimeout(120_000);
  const { game, at } = scene();
  await open(page, game);
  await mkdir(output!, { recursive: true });
  for (const [name, zoom] of [['normal', 1], ['close', 1.8], ['closest', 2.6]] as const) {
    await page.evaluate(({ at, zoom }) => {
      const w = window as unknown as MapWindow;
      const s = w.legatum.getState();
      s.set({ techOpen: false });
      s.select(null);
      s.jumpTo(at);
      w.legatumMap.camera.zoom = zoom;
      w.legatumMap.redraw();
    }, { at, zoom });
    await settle(page);
    await page.screenshot({ path: path.join(output!, `scale-${wonder}-${name}.png`), clip: { x: 300, y: 120, width: 840, height: 620 }, animations: 'disabled' });
  }
});
