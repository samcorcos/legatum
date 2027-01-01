// The sections beside the map (issue 5068): two of them before the Medieval Age, all five on the 2D map after it, and the same for someone who watches.
// On the 2D map, so it needs no graphics card. `empire-beside-3d.spec.ts` has the 3D map.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { openSaveFile } from '../autosave';
import { clearOverlays } from '../../e2e-hosted/clearOverlays';
import { beginMedievalAge, changeView } from './empireMap';
import { parkMouse, shot, SIZES, type GameWindow } from './helpers';

const url = '/?client=wasm&empirezoom=1';
const EARLY = ['p892-alliance-loop-t20', 20] as const, LATE = ['trade-t120', 120] as const;
async function open(page: Page, [save, turn]: readonly [string, number]) {
  await openSaveFile(page, `${save}.current.legatum.gz`, { waitTurn: turn, timeout: 90_000, url });
  await clearOverlays(page);
}
const panel = (page: Page) => page.locator('.empire-panel');
const tabs = (page: Page) => page.locator('.ep-nav > [data-section]');
const tab = (page: Page, name: string) => page.locator(`.ep-nav > [data-section="${name}"]`).click();
const select = (page: Page, selection: { kind: 'unit' | 'city'; id: number } | null) => page.evaluate((to) => (window as unknown as GameWindow).legatum.getState().select(to), selection);
/** Nothing in the panel runs off its side, and it hides the small map and the race. */
async function stands(page: Page) {
  await expect(panel(page)).toHaveCSS('transform', 'matrix(1, 0, 0, 1, 0, 0)');
  expect(await page.locator('.ep-body').evaluate((b) => b.scrollWidth - b.clientWidth)).toBe(0);
  expect(await page.locator('.ep-nav').evaluate((n) => n.scrollWidth - n.clientWidth)).toBe(0);
  await expect(page.locator('.minimap')).toBeHidden();
  await expect(page.locator('.leader-ribbon-dock')).toHaveCount(0);
  await expect(page.locator('.turn-action-dock .cta')).toBeVisible();
}

for (const size of SIZES) test.describe(`the sections beside the map ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(180_000);

  test('before the Medieval Age: two sections, opened and closed by the player', async ({ page }) => {
    await open(page, EARLY);
    await changeView(page, (v) => { v.world_age = 2; });
    await select(page, null);
    await page.getByTestId('cities-button').click();
    await expect(tabs(page)).toHaveText([/^Cities/, /^Army/]);
    await stands(page);
    await parkMouse(page);
    await shot(page, size, 'beside-cities-early');
    await tab(page, 'Army');
    await stands(page);
    await shot(page, size, 'beside-army-early');

    // Choosing a unit there closes it.
    await page.locator('tbody .ea-name button').first().click();
    await page.locator('.ea-unit .ec-name > div > button').first().click();
    await expect(panel(page)).toBeHidden();
    await expect(page.locator('.unit-panel')).toBeVisible();
    await select(page, null);

    // A rival’s face opens it in Diplomacy.
    await page.locator('.lr-medallion[data-team]:not([data-mine]), .lr-medallion').nth(1).click();
    await expect(tabs(page)).toHaveText([/^Diplomacy/, /^Trade/]);
    await stands(page);
    await parkMouse(page);
    await shot(page, size, 'beside-rival-early');
    await page.getByRole('button', { name: /All empires/ }).click();
    await shot(page, size, 'beside-diplomacy-early');
    await tab(page, 'Trade');
    await stands(page);
    await shot(page, size, 'beside-trade-early');

    await page.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(panel(page)).toBeHidden();
    await expect(page.locator('.minimap')).toBeVisible();
    await expect(page.locator('.leader-ribbon-dock')).toBeVisible();
  });

  test('on the 2D map from the Medieval Age: all five', async ({ page }) => {
    await open(page, LATE);
    await beginMedievalAge(page);
    await select(page, null);
    await page.keyboard.press('c');
    await expect(tabs(page)).toHaveText([/^Overview/, /^Cities/, /^Army/, /^Trade/, /^Diplomacy/]);
    await stands(page);
    for (const name of ['Cities', 'Overview', 'Army', 'Trade', 'Diplomacy']) {
      await tab(page, name);
      await stands(page);
      await parkMouse(page);
      await shot(page, size, `beside-${name.toLowerCase()}-late`);
    }
    await tab(page, 'Trade');
    await page.getByTestId('trade-good-Machines').click();
    await stands(page);
    await shot(page, size, 'beside-material-late');
    await tab(page, 'Cities');
    await page.getByTestId('empire-city').first().locator('button').first().click();
    await expect(page.locator('.city-panel')).toBeVisible();
    await expect(panel(page)).toBeVisible();
    await shot(page, size, 'beside-city-open-late');
    await page.keyboard.press('Escape');
    await expect(panel(page)).toBeHidden();
    await expect(page.locator('.city-panel')).toBeVisible();
  });
});
