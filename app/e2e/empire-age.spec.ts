// When the sections beside the map become five (#4798, #5068), with the address every player has. Nothing here sets the Age: the game does.
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { clearOverlays } from '../e2e-hosted/clearOverlays';
import { openSaveFile } from './autosave';
import { setMapSeed } from './mapSeed';
import { openDiplomacy } from './sections';
import { startOnline } from './startOnline';
import type { PlayerView } from '../src/types';

type Game = Window & { legatum: { getState(): { views: PlayerView[]; seat: number; select(s: null): void } } };
const PAIR = [/^Cities/, /^Army/], FIVE = [/^Overview/, /^Cities/, /^Army/, /^Trade/, /^Diplomacy/];
const age = (page: Page) => page.evaluate(() => { const s = (window as unknown as Game).legatum.getState(); return s.views[s.seat]!.world_age ?? 1; });
/** C opens the sections, and no old window. */
async function sections(page: Page, names: RegExp[]) {
  await page.evaluate(() => (window as unknown as Game).legatum.getState().select(null));
  await page.getByTestId('cities-button').click();
  await expect(page.locator('.ep-nav > [data-section]')).toHaveText(names);
  await expect(page.getByTestId('cities-overview')).toHaveCount(0);
  await expect(page.getByTestId('empire-city').first()).toBeVisible();
}
test.use({ viewport: { width: 1000, height: 600 } });
test.setTimeout(120_000);

for (const [name, save, turn, names, open] of [
  ['before the Medieval Age', 'p892-alliance-loop-t20', 20, PAIR, false],
  ['after it began', 'p892-race-panel-t203', 203, FIVE, true],
] as const) test(`a game saved ${name}`, async ({ page }) => {
  await openSaveFile(page, `${save}.current.legatum.gz`, { waitTurn: turn, timeout: 90_000 });
  await clearOverlays(page);
  expect(await age(page) >= 3).toBe(open);
  await sections(page, [...names]);
});

test('a new game, and a game between AI empires to watch', async ({ page }) => {
  const start = async (button: RegExp) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await setMapSeed(page, '424242');
    if (/Watch/.test(button.source)) await page.getByLabel('Seat 1 type').selectOption('ai');
    await page.getByRole('button', { name: button }).click();
  };
  await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })));
  await start(/Watch AI vs AI/i);
  await expect(page.getByTestId('observer-bar')).toBeVisible({ timeout: 60_000 });
  await page.getByTestId('obs-perspective').selectOption({ index: 2 });
  expect(await age(page)).toBe(1);
  await sections(page, FIVE);

  await start(/^Start game/);
  await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
  expect(await age(page)).toBe(1);
  await sections(page, PAIR);
  await page.keyboard.press('Escape');
  await openDiplomacy(page);
  await expect(page.locator('.ep-nav > [data-section]')).toHaveText([/^Diplomacy/, /^Trade/]);
});

// The way back, until the old windows are deleted (#4798, part 3).
test('?empirezoom=0 still opens the old windows', async ({ page }) => {
  await openSaveFile(page, 'p892-race-panel-t203.current.legatum.gz', { waitTurn: 203, timeout: 90_000, url: '/?client=wasm&empirezoom=0' });
  await clearOverlays(page);
  await page.evaluate(() => (window as unknown as Game).legatum.getState().select(null));
  await page.getByTestId('cities-button').click();
  await expect(page.getByTestId('cities-overview')).toBeVisible();
  await page.keyboard.press('Escape');
  await page.locator('.lr-medallion').nth(1).click();
  await expect(page.getByTestId('diplomacy-takeover')).toBeVisible();
  await expect(page.locator('.ep-nav')).toHaveCount(0);
});

test('the first turn of an online game, for the host and for the guest', async ({ page: host, guestPage: guest, relay }) => {
  expect(relay).toBeTruthy();
  for (const p of [host, guest]) await p.addInitScript(() => {
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  });
  await startOnline(host, guest);
  for (const p of [host, guest]) { expect(await age(p)).toBe(1); await sections(p, PAIR); }
});
