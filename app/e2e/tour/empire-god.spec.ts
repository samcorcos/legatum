// God view with the sections beside the 2D map (issue 5068): in a game between AI empires, and for a player who is out and watches on.
import type { Page } from '@playwright/test';
import { clearOverlays } from '../../e2e-hosted/clearOverlays';
import { openSaveFile } from '../autosave';
import { test, expect } from '../fixtures';
import { setMapSeed } from '../mapSeed';
import { changeView } from './empireMap';
import { parkMouse, shot, SIZES, type GameWindow } from './helpers';

const panel = (page: Page) => page.locator('.empire-panel'), tabs = (page: Page) => page.locator('.ep-nav > [data-section]');
const tab = (page: Page, name: string) => page.locator(`.ep-nav > [data-section="${name}"]`).click();
/** Nothing in the panel is called "yours", nothing in it gives an order or runs off its side, and no old window is open. */
async function clean(page: Page) {
  const body = page.locator('.ep-body');
  await expect(body).not.toContainText(/\byou(rs?)?\b/i);
  await expect(body.getByRole('button', { name: /^(Buy|Sell|Offer|Upgrade|Declare|Make|Propose|Leave)/ })).toHaveCount(0);
  expect(await body.evaluate((b) => b.scrollWidth - b.clientWidth)).toBe(0);
  expect(await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return [s.orders[s.seat]?.length ?? 0, s.citiesOpen, s.diplomacyOpen]; })).toEqual([0, false, false]);
}
/** The three sections, each looked at. */
async function everyone(page: Page, size: (typeof SIZES)[number], name: string) {
  await expect(tabs(page)).toHaveText(['Overview', 'Trade', 'Diplomacy']);
  const alive = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]!.players.filter((p) => p.alive).length; });
  for (const section of ['Overview', 'Trade', 'Diplomacy']) {
    await tab(page, section);
    if (section === 'Diplomacy') {
      await expect(page.getByTestId('met-empire')).toHaveCount(alive);
      await expect(page.locator('.relations-table tbody tr')).toHaveCount(alive);
    }
    await clean(page);
    await parkMouse(page);
    await shot(page, size, `${name}-${section.toLowerCase()}`);
  }
  await page.getByTestId('met-empire').nth(1).click();
  await expect(page.locator('.ep-body .ed-stands')).toContainText(/since turn|At Peace with every empire/);
  await clean(page);
  await parkMouse(page);
  await shot(page, size, `${name}-empire`);
  await page.getByRole('button', { name: 'Show on map' }).click();
  await expect(panel(page)).toBeHidden();
}

for (const size of SIZES) test.describe(`God view ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(150_000);

  test('a game between AI empires: one empire’s sections, and everyone’s in God view', async ({ page }) => {
    await page.addInitScript(() => { localStorage.setItem('legatum.intro.v1', 'off'); localStorage.setItem('legatum.map-view.v1', '2d'); });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await setMapSeed(page, '424242');
    await page.getByLabel('Seat 1 type').selectOption('ai');
    await page.getByRole('button', { name: /Watch AI vs AI/i }).click();
    await expect(page.getByTestId('observer-bar')).toBeVisible({ timeout: 60_000 });
    await expect(page.getByTestId('cities-button')).toHaveCount(0);
    await page.keyboard.press('c');
    await expect(page.getByTestId('pick-an-empire')).toHaveText('Pick an empire to see its cities.');
    await shot(page, size, 'god-pick-an-empire');
    await page.keyboard.press('Control+k');
    await page.waitForTimeout(500);
    await expect(panel(page)).toBeHidden();
    await expect(page.getByRole('dialog')).toHaveCount(0);

    const eyes = page.getByTestId('obs-perspective');
    await eyes.selectOption({ index: 2 });
    await expect(page.getByTestId('pick-an-empire')).toHaveCount(0);
    // C opens an empire's cities for someone who watches it, as the button does.
    await page.keyboard.press('c');
    await expect(page.getByTestId('empire-city').first()).toBeVisible();
    await page.keyboard.press('c');
    await expect(panel(page)).toBeHidden();
    await page.getByTestId('cities-button').click();
    await expect(tabs(page)).toHaveCount(5);
    await expect(page.getByTestId('empire-city').first()).toBeVisible();
    await clean(page);
    await parkMouse(page);
    await shot(page, size, 'god-one-empire');
    await eyes.selectOption('god');
    await expect(page.locator('.ep-nav > [aria-current]')).toHaveText('Overview');
    await everyone(page, size, 'god-ai');
  });

  test('a player who is out and watches on', async ({ page }) => {
    await openSaveFile(page, 'p892-race-panel-t203.current.legatum.gz', { waitTurn: 203, timeout: 90_000, url: '/?client=wasm' });
    await clearOverlays(page);
    const out = () => changeView(page, (v) => {
      const own = (window as unknown as GameWindow).legatum.getState().spectator.seatPlayer ?? v.me;
      v.players.find((p) => p.id === own)!.alive = false;
    });
    // In the engine they still live, so each view it sends has to be changed again.
    const eyes = async (of: string | { index: number }) => { await page.getByTestId('spectator-perspective').selectOption(of); await out(); };
    await out();
    await page.getByRole('button', { name: 'Watch the rest of the game' }).click();
    await eyes('god');
    await expect(page.getByTestId('cities-button')).toHaveCount(0);
    await page.keyboard.press('c');
    await expect(page.getByTestId('pick-an-empire')).toHaveText('Pick an empire to see its cities.');
    await page.keyboard.press('Control+k');
    await page.waitForTimeout(500);
    await expect(panel(page)).toBeHidden();
    await expect(page.getByRole('dialog')).toHaveCount(0);

    await eyes({ index: 2 });
    await page.getByTestId('cities-button').click();
    await expect(tabs(page)).toHaveCount(5);
    await clean(page);
    await eyes('god');
    await expect(page.locator('.ep-nav > [aria-current]')).toHaveText('Overview');
    await everyone(page, size, 'god-out');
  });
});
