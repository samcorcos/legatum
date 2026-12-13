// On a phone, a Ranged Attack can also start from the full unit card, which covers most of the map. Aiming collapses the
// sheet to its short form, keeping the unit selected and the attack armed, so the target can be tapped.
import type { Page } from '@playwright/test';
import { devices } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { warPromptCoreSave } from '../src/test/warPromptFixture';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number } } };
const CITY = { q: 19, r: 8 }; // Switzerland's capital; the Archer stands 2 tiles west (attack-at-peace.spec.ts).

const { defaultBrowserType: _, ...phone } = devices['iPhone SE'];
test.use(phone);

async function start(page: Page) {
  await page.addInitScript((game) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 1, names: ['Ada'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, warPromptCoreSave(false, true));
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.getByTestId('turn-number')).toHaveText('1');
  return page.evaluate((city) => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
    const u = v.units.find((u) => u.owner === v.me && u.kind === 'Archer')!;
    s.set({ techOpen: false });
    s.select({ kind: 'unit', id: u.id }); s.jumpTo(city);
    return u.id;
  }, CITY);
}

test('aiming a ranged attack collapses the full unit card so the target can be tapped', async ({ page }) => {
  const archer = await start(page);
  const sheet = page.locator('.phone-sheet');
  await expect(sheet).toHaveAttribute('data-peek', 'true');
  await sheet.locator('.phone-sheet-grip').tap();
  await expect(sheet).toHaveAttribute('data-tall', 'true');
  await page.getByRole('button', { name: /^Ranged Attack/ }).tap();
  // Short again, with the attack armed and the unit still selected.
  await expect(sheet).toHaveAttribute('data-peek', 'true');
  await expect(page.getByTestId('phone-targeting')).toContainText('Tap a target within range.');
  // Only the instruction and Cancel: no other order competes with the map tap.
  await expect(sheet.locator('.phone-primary-actions .btn')).toHaveCount(0);
  expect(await page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState();
    return { mode: s.mode, selection: s.selection };
  })).toEqual({ mode: 'ranged', selection: { kind: 'unit', id: archer } });
  // The map pans the target clear of the sheet; the tap lands on the map, not on a layer over it.
  await page.evaluate((city) => (window as unknown as GameWindow).legatum.getState().jumpTo(city), CITY);
  await page.waitForTimeout(500);
  const at = await page.evaluate((hex) => {
    const p = (window as unknown as GameWindow).legatumMap.toScreen(hex);
    const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    const x = p.x + b.left, y = p.y + b.top;
    return { x, y, map: !!document.elementFromPoint(x, y)?.closest('[data-game-map]') };
  }, CITY);
  expect(at.map).toBe(true);
  await page.touchscreen.tap(at.x, at.y);
  // A tap on a touch screen previews the strike first; the target is an empire at Peace, so it offers War.
  await expect(page.getByText('Ranged strike Harmonia')).toBeVisible();
  await expect(page.getByRole('button', { name: /^Declare War/ })).toBeVisible();
});

test('Cancel targeting on the short card disarms the attack and keeps the unit selected', async ({ page }) => {
  const archer = await start(page);
  const sheet = page.locator('.phone-sheet');
  await sheet.locator('.phone-sheet-grip').tap();
  await page.getByRole('button', { name: /^Ranged Attack/ }).tap();
  await page.getByTestId('phone-targeting').getByRole('button', { name: 'Cancel targeting' }).tap();
  await expect(page.getByTestId('phone-targeting')).toHaveCount(0);
  expect(await page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState();
    return { mode: s.mode, selection: s.selection };
  })).toEqual({ mode: 'normal', selection: { kind: 'unit', id: archer } });
});
