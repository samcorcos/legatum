// A unit that fights only at range shoots when you tap an enemy it can hit (Civ 6), on a phone without using the Ranged Attack
// button: tap previews the shot, a second tap confirms it. It never walks in to melee by accident.
// SHOTS=<dir> picks where the screenshots go.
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
const shots = process.env.SHOTS ? path.resolve(process.env.SHOTS) : path.resolve('../.progress/art/ranged-tap');
const { defaultBrowserType: _, ...phone } = devices['iPhone 15'];
test.use(phone);

async function start(page: Page) {
  await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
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

async function tapHex(page: Page, hex: Hex) {
  const at = await page.evaluate((h) => {
    const p = (window as unknown as GameWindow).legatumMap.toScreen(h);
    const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    return { x: p.x + b.left, y: p.y + b.top };
  }, hex);
  await page.touchscreen.tap(at.x, at.y);
}

test('tapping an enemy city in range with an Archer previews and queues a shot, not a march', async ({ page }) => {
  await start(page);
  await page.evaluate(({ id, at }) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.select({ kind: 'unit', id }); s.jumpTo(at);
  }, { id: fx.archer, at: fx.openPos });
  await page.waitForTimeout(500);
  await tapHex(page, fx.openPos);
  await expect(page.getByText(/^Ranged strike/).first()).toBeVisible();
  await page.screenshot({ path: path.join(shots, 'phone-shot-preview.png') });
  await tapHex(page, fx.openPos);
  const order = await page.evaluate((id) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    return (s.orders[s.seat] ?? []).find((o) => 'unit' in o && o.unit === id) ?? null;
  }, fx.archer);
  expect(order).toEqual({ type: 'RangedAttack', unit: fx.archer, target: fx.openPos });
  await page.screenshot({ path: path.join(shots, 'phone-shot-queued.png') });
});
