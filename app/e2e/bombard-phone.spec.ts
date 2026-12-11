// Bombardment on a phone (rules 138): tapping an empty fallen city while aiming previews "Kills 1 population",
// and your own exposed city's sheet says so. BOMBARD_SHOTS=<dir> picks where the screenshots go.
import type { Page } from '@playwright/test';
import { devices } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { bombardFixture } from '../src/test/bombardFixture';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number } } };
const fx = bombardFixture();
const shots = process.env.BOMBARD_SHOTS ? path.resolve(process.env.BOMBARD_SHOTS) : path.resolve('../.progress/art/bombard');
const { defaultBrowserType: _, ...phone } = devices['iPhone 15'];
test.use(phone);

async function start(page: Page) {
  await page.addInitScript((game) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 2, names: ['Explorer'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, coreFixture(fx.fixture));
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.getByTestId('turn-number')).toHaveText('2');
  await mkdir(shots, { recursive: true });
}

test('a phone tap on an empty fallen city previews the population it kills', async ({ page }) => {
  await start(page);
  await page.evaluate(({ id, at }) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.select({ kind: 'unit', id }); s.jumpTo(at);
  }, { id: fx.archer, at: fx.openPos });
  const sheet = page.locator('.phone-sheet');
  await sheet.locator('.phone-sheet-grip').tap();
  await page.getByRole('button', { name: /^Ranged Attack/ }).tap();
  await page.evaluate((at) => (window as unknown as GameWindow).legatum.getState().jumpTo(at), fx.openPos);
  await page.waitForTimeout(500);
  const at = await page.evaluate((hex) => {
    const p = (window as unknown as GameWindow).legatumMap.toScreen(hex);
    const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    return { x: p.x + b.left, y: p.y + b.top };
  }, fx.openPos);
  await page.touchscreen.tap(at.x, at.y);
  await expect(page.getByText('Kills 1 population').first()).toBeVisible();
  await page.screenshot({ path: path.join(shots, 'phone-forecast.png') });
});

test('your own exposed city says so on the phone city sheet', async ({ page }) => {
  await start(page);
  await page.evaluate((h) => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
    s.select({ kind: 'city', id: v.cities.find((c) => c.pos.q === h.q && c.pos.r === h.r)!.id }); s.jumpTo(h);
  }, fx.ownPos);
  await expect(page.getByTestId('city-exposed')).toContainText('Undefended');
  await page.waitForTimeout(600);
  await expect(page.getByTestId('city-exposed')).toBeInViewport({ ratio: 1 });
  await page.screenshot({ path: path.join(shots, 'phone-city.png') });
});
