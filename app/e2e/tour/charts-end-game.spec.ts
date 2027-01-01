// Screen tour, the charts during play and End game: a late eight-empire save whose player has not met three rivals.
// Shots land in test-results/screen-tour/<size>/charts-end-game/.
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
    // The dialog slides up as it opens: measure it at rest.
    await charts.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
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
    await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible();
  });
});
