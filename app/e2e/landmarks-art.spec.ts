// Review three world wonders (the Library painted, the others' placeholder badges) on real terrain, beside their cities, in Chromium.
// Run on the cloud box; LANDMARK_SHOTS names the directory returned with the screenshots.
import type { Page } from '@playwright/test';
import { expect, test } from './devServer';
import { openGame, seedGame } from './autosave';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { coreFixture } from '../src/test/coreFixture';
import { citiesFixture } from '../src/test/citiesFixture';
import { mapArtFixture } from '../src/test/mapArtFixture';
import { distance, hexAt } from '../src/hex';
import type { useGame } from '../src/store';
import type { BuildingKind, Hex } from '../src/types';

const output = path.resolve(process.env.LANDMARK_SHOTS ?? '../docs/design/landmarks');
const works: [BuildingKind, string][] = [
  ['GreatLibrary', 'great-library'],
  ['SuezCanal', 'suez-canal'],
  ['HighlandParkFordPlant', 'highland-park'],
];
const fixture = citiesFixture();
fixture.turn = 12;
const owners = fixture.cities.filter((c) => c.owner === 0).sort((a, b) => a.id - b.id);

type MapWindow = Window & {
  legatum: typeof useGame;
  legatumMap: { camera: { zoom: number }; redraw(): void };
};

async function open(page: Page, work: number): Promise<Hex> {
  const state = citiesFixture();
  state.turn = 12;
  const [kind] = works[work];
  const city = state.cities.find((c) => c.id === owners[work].id)!;
  city.buildings.push(kind);
  state.players[0].greatWorkCompleted = kind;
  state.players[0].greatWorkHolder = 0;
  const tile = state.tileCity.map((owner, index) =>
    owner === city.id && state.terrain[index] !== 'Ocean' && distance(city.pos, hexAt(index, state.width)) > 0
      ? index : -1).filter((index) => index >= 0)
    .sort((a, b) => distance(city.pos, hexAt(b, state.width)) - distance(city.pos, hexAt(a, state.width)))[0] ?? -1;
  if (tile < 0) throw new Error(`No landmark tile for ${city.name}`);
  state.landmark = Array(state.terrain.length).fill(null);
  state.landmark[tile] = { building: kind, city: city.id, of: city.owner };
  const site = hexAt(tile, state.width);
  await seedGame(page, coreFixture(state), { turn: 12 });
  await page.goto('/?client=wasm');
  const loadError = await page.evaluate(async () => {
    const { createClient } = await import('../src/client');
    const save = JSON.parse(localStorage.getItem('legatum.autosave.v1')!);
    try { (await createClient()).load(save.game); return null; }
    catch (error) { return String(error); }
  });
  expect(loadError, 'landmark fixture must load in the current engine').toBeNull();
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('12');
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  return site;
}

test.use({ browserName: 'chromium' });

test.describe('world wonders', () => {
test.use({ viewport: { width: 1440, height: 900 } });

for (const [i, [kind, name]] of works.entries()) {
  test(`${name} beside its city at normal and far zoom`, async ({ page }) => {
    const site = await open(page, i);
    const city = owners[i];
    const landmark = await page.evaluate(async ({ id, kind }) => {
      const w = window as unknown as MapWindow;
      const view = w.legatum.getState().views![0];
      const { landmarksOf } = await import('../src/map/landmarks');
      return landmarksOf(view).find((l) => l.city === id && l.building === kind)?.hex ?? null;
    }, { id: city.id, kind });
    expect(landmark, `${name} should use its chosen wonder tile`).toEqual(site);
    await mkdir(output, { recursive: true });
    for (const [tier, zoom] of [['normal', 1.15], ['far', 0.45]] as const) {
      await page.evaluate(({ pos, zoom }) => {
        const w = window as unknown as MapWindow;
        const s = w.legatum.getState();
        s.select(null);
        s.jumpTo(pos);
        w.legatumMap.camera.zoom = zoom;
        w.legatumMap.redraw();
      }, { pos: city.pos, zoom });
      await page.waitForTimeout(800);
      await page.screenshot({ path: path.join(output, `${name}-${tier}.png`), clip: { x: 355, y: 150, width: 730, height: 570 }, animations: 'disabled' });
    }
  });
}
});

test.describe('natural wonders', () => {
  const artSetup = mapArtFixture();
  const wonderIndex = artSetup.fixture.wonder!.findIndex((w) => w !== null);
  const wonder0 = (() => {
    const row = Math.floor(wonderIndex / artSetup.fixture.width);
    const col = wonderIndex % artSetup.fixture.width;
    return { q: col - Math.floor((row - (row & 1)) / 2), r: row };
  })();

  for (const size of [{ name: '1000x600', width: 1000, height: 600 }, { name: '1440x900', width: 1440, height: 900 }] as const) {
    test(`natural wonder on the strategic map at ${size.name}`, async ({ page }) => {
      await page.setViewportSize({ width: size.width, height: size.height });
      expect(wonderIndex).toBeGreaterThanOrEqual(0);
      await openGame(page, coreFixture(artSetup.fixture), { turn: 12 });
      await page.evaluate((at) => {
        const w = window as unknown as MapWindow;
        w.legatum.getState().jumpTo(at);
        w.legatumMap.camera.zoom = 0.9;
        w.legatumMap.redraw();
      }, wonder0);
      await page.waitForTimeout(650);
      await mkdir('test-results/natural-wonder', { recursive: true });
      await page.screenshot({ path: `test-results/natural-wonder/${size.name}.png`, animations: 'disabled' });
    });
  }

  // All eight landmarks side by side on the map, so each cutout's edge is judged against real terrain.
  test('all eight natural wonders on the map at 1440x900', async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    const fx = mapArtFixture();
    const W = fx.fixture.width;
    const all = ['MountFuji', 'VictoriaFalls', 'GrandCanyon', 'GiantsCauseway', 'Uluru', 'HaLongBay', 'IguazuFalls', 'GreatBarrierReef'] as const;
    const wonder = fx.fixture.wonder!.map(() => null) as (typeof all[number] | null)[];
    all.forEach((w, k) => { wonder[wonderIndex + (k % 4) * 3 + Math.floor(k / 4) * 3 * W] = w; });
    fx.fixture.wonder = wonder;
    await openGame(page, coreFixture(fx.fixture), { turn: 12 });
    await page.evaluate((at) => {
      const w = window as unknown as MapWindow;
      w.legatum.getState().jumpTo({ q: at.q + 5, r: at.r + 3 });
      w.legatumMap.camera.zoom = 0.9;
      w.legatumMap.redraw();
    }, wonder0);
    await page.waitForTimeout(650);
    await mkdir('test-results/natural-wonder', { recursive: true });
    await page.screenshot({ path: 'test-results/natural-wonder/all-eight-1440x900.png', animations: 'disabled' });
  });
});
