// Screen tour, the charts during play and End game: a late eight-empire save whose player has not met three rivals.
// Shots land in test-results/screen-tour/<size>/charts-end-game/ (desktop) and test-results/charts-end-game/ (phone).
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { openSave, readSaveFile } from '../autosave';
import { openRivals } from '../rivalsDrawer';
import { SIZES, shot } from './helpers';

const save = () => readSaveFile('p895-athens-bomber-1916.current.legatum.gz');
test.describe.configure({ mode: 'parallel' });

for (const size of SIZES) test.describe(`charts ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('Charts on the Rivals table, then End game', async ({ page }) => {
    test.setTimeout(180_000);
    await openSave(page, save(), { waitTurn: false });
    await openRivals(page);
    await shot(page, size, '1-rivals');
    await page.getByRole('button', { name: 'Charts', exact: true }).click();
    const charts = page.getByTestId('charts-dialog');
    await expect(charts.locator('.hc svg').first()).toBeVisible();
    await expect(charts.getByRole('tab')).toHaveCount(3);
    const box = (await charts.boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(size.height + 0.5);
    await shot(page, size, '2-charts-vp');
    // Picking out an unmet rival's line never shows its portrait: only your own stays at the end of its line.
    const strangers = charts.locator('.hc-line:has(path[stroke="#9a8f7c"]) .hc-hit');
    await expect(strangers).toHaveCount(3);
    for (const line of await strangers.all()) {
      await line.dispatchEvent('pointerover');
      await expect(charts.locator('.hc-line.focus')).toHaveCount(1);
      await expect(charts.locator('.hc-end')).toHaveCount(1);
      await expect(charts.locator('.hc-end.mine')).toHaveCount(1);
      await line.dispatchEvent('pointerout');
    }
    await charts.locator('[role="tab"][data-tab="growth"]').click();
    for (const name of ['Science', 'Population', 'Army points']) {
      await charts.getByRole('radio', { name }).click();
      await shot(page, size, `3-charts-${name.toLowerCase().replace(' ', '-')}`);
    }
    await charts.locator('[role="tab"][data-tab="stats"]').click();
    await expect(charts).not.toContainText('Not met yet');
    await shot(page, size, '4-charts-stats');
    await page.keyboard.press('Escape');
    await expect(charts).toHaveCount(0);

    await page.getByRole('button', { name: 'Menu', exact: true }).click();
    await shot(page, size, '5-menu');
    await page.getByRole('button', { name: /^End game/ }).click();
    const ask = page.getByTestId('end-game');
    await expect(ask.getByRole('button', { name: 'Keep playing' })).toBeFocused();
    await shot(page, size, '6-end-game-confirm');
    await ask.getByRole('button', { name: 'End game', exact: true }).click();
    const report = page.getByTestId('postgame-report');
    await expect(report).toContainText('Game ended');
    // This save predates the map record, so there is no Map replay tab.
    await expect(report.getByRole('tab')).toHaveCount(4);
    await shot(page, size, '7-ended-report');
    await page.locator('.pg-actions .btn.primary').click();
    await expect(page.getByRole('button', { name: /^(Single Player|New game)/ })).toBeVisible();
  });
});

for (const viewport of [{ width: 390, height: 664 }, { width: 320, height: 568 }]) test.describe(`charts phone ${viewport.width}`, () => {
  test.use({ viewport, hasTouch: true, isMobile: true });
  const snap = async (page: Page, name: string) => {
    const dir = path.resolve('test-results/charts-end-game');
    await mkdir(dir, { recursive: true });
    await page.waitForTimeout(400);
    await page.screenshot({ path: path.join(dir, `${name}-${viewport.width}.png`) });
  };
  const sideways = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);

  test('Charts from the Victory race, then End game', async ({ page }) => {
    test.setTimeout(180_000);
    await openSave(page, save(), { phone: true, waitTurn: false });
    await page.locator('.m-race').tap();
    await snap(page, '1-race');
    await page.getByTestId('race-charts').tap();
    const charts = page.getByTestId('charts-page');
    await expect(charts).toBeVisible();
    await snap(page, '2-charts');
    expect(await sideways(page)).toBeLessThanOrEqual(0);
    for (const [i, tab] of (await charts.getByRole('tab').all()).entries()) { await tab.tap(); await snap(page, `3-charts-part-${i}`); }
    await charts.getByRole('button', { name: 'Back to the Victory race' }).tap();
    await expect(charts).toHaveCount(0);
    await page.keyboard.press('Escape');

    await page.getByTestId('menu-medallion').tap();
    const end = page.getByTestId('menu-end');
    // A double tap only arms it.
    await end.evaluate((el: HTMLElement) => { el.click(); });
    await end.evaluate((el: HTMLElement) => { el.click(); });
    await expect(end).toContainText('Tap again to end the game');
    await snap(page, '4-menu-armed');
    await page.waitForTimeout(400);
    await end.tap();
    await expect(page.getByText('Game ended on turn 172')).toBeVisible();
    await snap(page, '5-ended');
  });
});
