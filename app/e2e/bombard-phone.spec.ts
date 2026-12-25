// Bombardment on a phone (rules 141), in the phone shell: an Archer tapping an empty fallen city gets the forecast strip,
// which says the shot kills 1 population, and your own exposed city's page says so. BOMBARD_SHOTS=<dir> picks where the
// screenshots go.
import type { Page } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { expectGameTurn } from './tour/helpers';
import { coreFixture } from '../src/test/coreFixture';
import { bombardFixture } from '../src/test/bombardFixture';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number }; camera: { x: number; y: number; zoom: number }; redraw(): void } };
const fx = bombardFixture();
const shots = process.env.BOMBARD_SHOTS ? path.resolve(process.env.BOMBARD_SHOTS) : path.resolve('../.progress/art/bombard');
test.use({ viewport: { width: 390, height: 664 }, hasTouch: true, isMobile: true });

async function start(page: Page) {
  await page.addInitScript((game) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 2, names: ['Explorer'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, coreFixture(fx.fixture));
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
  await expectGameTurn(page, 2);
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await mkdir(shots, { recursive: true });
}

/** Put a hex in the clear map above the bottom surface, then return where it is on screen. */
const centre = (page: Page, hex: Hex) => page.evaluate((hex) => {
  const w = window as unknown as GameWindow, b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
  const bottom = document.querySelector('.m-tray')?.getBoundingClientRect().top ?? innerHeight;
  const p = w.legatumMap.toScreen(hex);
  w.legatumMap.camera.x += (p.x - (innerWidth / 2 - b.left)) / w.legatumMap.camera.zoom;
  w.legatumMap.camera.y += (p.y - (Math.min(bottom, innerHeight) * 0.45 - b.top)) / w.legatumMap.camera.zoom;
  w.legatumMap.redraw();
  const q = w.legatumMap.toScreen(hex);
  return { x: q.x + b.left, y: q.y + b.top };
}, hex);

test('an Archer tapping an empty fallen city gets a strip that says it kills 1 population', async ({ page }) => {
  await start(page);
  await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), fx.archer);
  await expect(page.getByTestId('mobile-unit-tray')).toBeVisible();
  await page.waitForTimeout(900); // the map's reveal glide settles first
  const at = await centre(page, fx.openPos);
  await page.touchscreen.tap(at.x, at.y);
  const strip = page.getByTestId('forecast-strip');
  await expect(strip).toBeVisible();
  await expect(strip).toContainText('Kills 1 population');
  await page.screenshot({ path: path.join(shots, 'phone-forecast.png') });
});

test('your own exposed city says so on its page', async ({ page }) => {
  await start(page);
  await page.evaluate((h) => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
    s.select({ kind: 'city', id: v.cities.find((c) => c.pos.q === h.q && c.pos.r === h.r)!.id });
  }, fx.ownPos);
  await page.getByTestId('city-tray-page').tap();
  const row = page.getByText('Undefended: each hit kills 1 population. Move a unit in: it takes the hits first.');
  await expect(row).toBeVisible();
  await row.scrollIntoViewIfNeeded();
  await expect(row).toBeInViewport({ ratio: 1 });
  await page.screenshot({ path: path.join(shots, 'phone-city.png') });
});
