// On a phone, the first tap on a garrisoned city selects the garrison and opens its card. The map must not shift
// while the city is still in view, so a second tap at the same spot opens the city (the advisor's "Tap <city>").
import type { Page } from '@playwright/test';
import { devices } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { expectGameTurn } from './tour/helpers';
import { fromOffset, within } from '../src/hex';
import { coreFixture } from '../src/test/coreFixture';
import { createState, idxOf, makeStandardSetup, refreshVision, spawnUnit } from '../src/test/fixtureEngine';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number } } };
const CITY = fromOffset(8, 8);

const { defaultBrowserType: _, ...phone } = devices['iPhone 13'];
test.use(phone);

function garrisonSave() {
  const setup = makeStandardSetup('157000', 'Egypt', 'Switzerland', 'Ada', 'Swiss envoy');
  setup.width = 28; setup.height = 18;
  setup.players = setup.players.slice(0, 2).map((p, id) => ({ ...p, team: id, is_human: id === 0 }));
  const s = createState(setup);
  s.terrain.fill('Grassland'); s.owner.fill(-1); s.tileCity.fill(-1); s.ruin.fill(0); s.wonder = undefined;
  s.units = []; s.nextUnitId = 0;
  s.cities = [0, 1].map((owner) => ({ id: owner, owner, founder: owner, name: owner ? 'Harmonia' : 'Thebes',
    pos: owner ? fromOffset(24, 8) : CITY, population: 2, food: 0, prod: 0, producing: null, bought: null,
    buildings: [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: true, foundedTurn: 1, resistance: 0 }));
  s.nextCityId = 2;
  for (const c of s.cities) for (const h of within(c.pos, 1)) {
    const i = idxOf(s, h); s.owner[i] = c.owner; s.tileCity[i] = c.id;
  }
  spawnUnit(s, 0, 'Spearman', CITY, false);
  spawnUnit(s, 1, 'Spearman', s.cities[1].pos, false);
  refreshVision(s);
  return coreFixture(s);
}

async function start(page: Page) {
  await page.addInitScript((game) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 1, names: ['Ada'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, garrisonSave());
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expectGameTurn(page, 1);
  await page.evaluate((city) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.set({ techOpen: false });
    s.select(null); s.jumpTo(city);
  }, CITY);
  await page.waitForTimeout(600);
}

const cityOnScreen = (page: Page) => page.evaluate((hex) => {
  const p = (window as unknown as GameWindow).legatumMap.toScreen(hex);
  const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
  return { x: Math.round(p.x + b.left), y: Math.round(p.y + b.top) };
}, CITY);
const selection = (page: Page) => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection);

test('a second tap at the same spot opens the garrisoned city', async ({ page }, info) => {
  await start(page);
  const at = await cityOnScreen(page);
  await page.touchscreen.tap(at.x, at.y);
  expect(await selection(page)).toMatchObject({ kind: 'unit' });
  // Past the reveal delay: the city stays under the finger.
  await page.waitForTimeout(900);
  expect(await cityOnScreen(page)).toEqual(at);
  await page.screenshot({ path: info.outputPath('01-garrison-selected.png') });
  await page.touchscreen.tap(at.x, at.y);
  expect(await selection(page)).toEqual({ kind: 'city', id: 0 });
  await page.waitForTimeout(900);
  await page.screenshot({ path: info.outputPath('02-city-selected.png') });
});
