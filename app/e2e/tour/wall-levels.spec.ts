// City banners show each city's wall level after its name (the Walls mark, then the level numeral from II),
// so an attacker sees how strong a city's Walls are before attacking. A rival city building Walls shows only footings.
// Capitals carry the star seal, so the numeral must clear it. At the user's laptop window and a desktop one.
import { test, expect } from '../fixtures';
import { wallsFixture } from '../../src/test/wallsFixture';
import { coreFixture } from '../../src/test/coreFixture';
import { fromOffset, hexToPixel } from '../../src/hex';
import { HEX_SIZE } from '../../src/map/grid';
import { SIZES, aim, loadFixture, shot, type GameWindow } from './helpers';
import type { Page } from '@playwright/test';
import type { BuildingKind } from '../../src/types';

type MapWindow = GameWindow & { legatumMap: { camera: { x: number; y: number; zoom: number }; redraw(): void } };

async function frame(page: Page, at: { q: number; r: number }, zoom: number) {
  const p = hexToPixel(at, HEX_SIZE);
  await page.evaluate(({ x, y, zoom }) => {
    const w = window as unknown as MapWindow;
    w.legatum.getState().select(null);
    Object.assign(w.legatumMap.camera, { x, y, zoom });
    w.legatumMap.redraw();
  }, { x: p.x, y: p.y, zoom });
  await page.mouse.move(2, 2);
}

for (const size of SIZES) test.describe(`wall levels ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('banners show Walls levels I, II and III; a rival building Walls shows footings', async ({ page }) => {
    test.setTimeout(120_000);
    const setup = wallsFixture(), f = setup.fixture;
    // One human seat: Continue on a save with several humans opens the online-host screen (#138).
    for (const p of f.players.slice(1)) { p.isHuman = false; f.setup.players[p.id].is_human = false; }
    const city = (id: number) => f.cities.find((c) => c.id === id)!;
    // Own capital: Walls III beside its star seal. Rival capital Berea: Walls II. Rival town: building Walls.
    city(setup.own).buildings = ['Walls'] as BuildingKind[];
    city(setup.own).wallsLevel = 3;
    city(setup.walled).buildings = ['Walls'] as BuildingKind[];
    city(setup.walled).wallsLevel = 2;
    // Level VIII is the widest numeral, so its banner is the one most likely to crowd.
    city(setup.bastion).wallsLevel = 8;
    const open = city(setup.open);
    open.buildings = [];
    open.producing = { kind: 'Building', building: 'Walls' } as typeof open.producing;
    open.prod = 40; open.productionQueue = [];
    await loadFixture(page, coreFixture(f), 2);
    for (const [name, zoom] of [['normal', 1.3], ['near', 2.2], ['far', 0.6]] as const) {
      await frame(page, fromOffset(10, 5), zoom);
      await shot(page, size, `wall-levels-${name}`);
    }
    // Hover the Walls II capital's own hex: city banners are full pass-through (#551), so city details live in TileCard.
    await frame(page, city(setup.walled).pos, 2.2);
    const tileCard = page.locator('.tilecard');
    await aim(page, city(setup.walled).pos, tileCard);
    await expect(tileCard).toContainText('Berea');
    await expect(tileCard).toContainText('Walls II · 150 of 150');
    await shot(page, size, 'wall-levels-tile-hover');
    await frame(page, open.pos, 2.6);
    await shot(page, size, 'wall-levels-rival-building');
    await frame(page, city(setup.own).pos, 2.6);
    await shot(page, size, 'wall-levels-capital-iii');
    await frame(page, city(setup.bastion).pos, 2.6);
    await shot(page, size, 'wall-levels-viii');
  });
});
