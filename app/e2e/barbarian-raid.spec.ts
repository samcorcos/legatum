import { expect, test } from './devServer';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';

// A looted capital: the map's loot effect, the first-raid film (once per game) and the looted city's card.
const art = path.resolve('../.progress/art/barbarian-raid');

async function inject(page: import('@playwright/test').Page) {
  await page.evaluate(async () => {
    const file = '/src/test/celebrationFixture.ts';
    const { raidCelebrationFixture } = await import(/* @vite-ignore */ file);
    await raidCelebrationFixture();
  });
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`${width}: the raid film plays once, then the looted city's card`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    // The film itself is served from the cinematics host; a stand-in that never loads keeps the film on screen.
    await page.route('https://cinematics.playlegatum.com/**', () => {});
    await page.addInitScript(() => {
      if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    });
    await page.goto('/?client=wasm');
    await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible();
    await mkdir(art, { recursive: true });
    // The game screen loads on the first injection; the second plays the turn over a drawn map.
    await inject(page);
    await expect(page.locator('[data-game-map]')).toBeVisible();
    await page.getByRole('button', { name: /Skip/ }).click();
    await page.keyboard.press('Escape');
    await page.evaluate(() => { for (const k of Object.keys(localStorage)) if (k.startsWith('legatum.raidFilm.')) localStorage.removeItem(k); });
    await inject(page);
    const film = page.getByTestId('raid-film');
    await page.waitForTimeout(900);
    // The film waits for the loot on the map to finish.
    await expect(film).toHaveCount(0);
    await page.screenshot({ path: `${art}/${width}x${height}-01-loot-effect.png` });
    await expect(film).toBeVisible();
    await page.screenshot({ path: `${art}/${width}x${height}-02-film.png` });
    await page.getByRole('button', { name: /Skip/ }).click();
    const card = page.locator('.moment-card');
    await expect(card).toContainText('Looted by Barbarians');
    await expect(card).toContainText('Lost 40 Gold and 1 population');
    await expect(card).toContainText('Barbarians leave it alone for 20 turns.');
    await page.screenshot({ path: `${art}/${width}x${height}-03-card.png` });
    // The same game raided again: the card alone.
    await inject(page);
    await expect(card).toContainText('Looted by Barbarians', { timeout: 15_000 });
    await expect(film).toHaveCount(0);
  });
}
