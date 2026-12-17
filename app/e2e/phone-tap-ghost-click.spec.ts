// On a phone, a tap selects a unit on pointerup and opens the shell's unit tray under the finger. The browser then sends
// that same tap's click to whatever now stands there: it must not press an order on the tray (#1623).
import type { Page } from '@playwright/test';
import { devices } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { expectGameTurn } from './tour/helpers';
import { fromOffset } from '../src/hex';
import { coreFixture } from '../src/test/coreFixture';
import { createState, makeStandardSetup, refreshVision, spawnUnit } from '../src/test/fixtureEngine';

type GameWindow = Window & {
  legatum: typeof useGame;
  legatumMap: { toScreen(hex: Hex): { x: number; y: number }; camera: { x: number; y: number; zoom: number }; redraw(): void };
};
const UNIT = fromOffset(8, 8);

const { defaultBrowserType: _, ...phone } = devices['iPhone 13'];
test.use(phone);

function save() {
  const setup = makeStandardSetup('162300', 'Egypt', 'Switzerland', 'Ada', 'Swiss envoy');
  setup.width = 28; setup.height = 18;
  setup.players = setup.players.slice(0, 2).map((p, id) => ({ ...p, team: id, is_human: id === 0 }));
  const s = createState(setup);
  s.terrain.fill('Grassland'); s.owner.fill(-1); s.tileCity.fill(-1); s.ruin.fill(0); s.wonder = undefined;
  s.units = []; s.nextUnitId = 0; s.cities = []; s.nextCityId = 0;
  spawnUnit(s, 0, 'Spearman', UNIT, false);
  spawnUnit(s, 1, 'Spearman', fromOffset(24, 8), false);
  refreshVision(s);
  return coreFixture(s);
}

async function start(page: Page) {
  await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
  await page.addInitScript((game) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 1, names: ['Ada'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, save());
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expectGameTurn(page, 1);
  await page.evaluate((hex) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.set({ techOpen: false });
    s.select(null); s.jumpTo(hex);
  }, UNIT);
  await page.waitForTimeout(600);
}

test('the tap that selects a unit does not also press the order that opens under it', async ({ page }, info) => {
  await start(page);
  await expect(page.locator('.m-shell')).toBeAttached();
  // Where an order on the unit tray stands once it opens: select the unit with a tap where no tray is yet.
  const first = await page.evaluate((hex) => {
    const w = window as unknown as GameWindow;
    const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    const p = w.legatumMap.toScreen(hex);
    return { x: Math.round(p.x + b.left), y: Math.round(p.y + b.top) };
  }, UNIT);
  await page.touchscreen.tap(first.x, first.y);
  const picked = await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection);
  expect(picked).toMatchObject({ kind: 'unit' });
  const tray = page.getByTestId('mobile-unit-tray');
  const orb = tray.locator('.m-orb:not(:disabled)').first();
  await expect(orb).toBeVisible();
  const box = (await orb.boundingBox())!;
  const target = { x: Math.round(box.x + box.width / 2), y: Math.round(box.y + box.height / 2) };
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
  await expect(tray).toHaveCount(0);
  // Move the camera so the unit stands exactly under that spot.
  await page.evaluate(({ hex, target }) => {
    const w = window as unknown as GameWindow;
    const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    const at = w.legatumMap.toScreen(hex), cam = w.legatumMap.camera;
    cam.x += (at.x + b.left - target.x) / cam.zoom;
    cam.y += (at.y + b.top - target.y) / cam.zoom;
    w.legatumMap.redraw();
  }, { hex: UNIT, target });
  await page.waitForTimeout(300);
  await page.touchscreen.tap(target.x, target.y);
  await page.waitForTimeout(400);
  const after = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return { selection: s.selection, orders: s.orders[s.seat] }; });
  expect(after.selection).toEqual(picked);
  expect(after.orders).toEqual([]);
  await expect(tray).toBeVisible();
  await page.screenshot({ path: info.outputPath('01-unit-selected-tray.png') });
});
