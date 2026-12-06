import { test, expect } from '../fixtures';
import { wallsFixture } from '../../src/test/wallsFixture';
import { coreFixture } from '../../src/test/coreFixture';
import { loadFixture, type GameWindow } from './helpers';

for (const viewport of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test.describe(`map options ${viewport.width}`, () => {
    test.use({ viewport });
    test('docked minimap lens strip stays reachable beside a selected unit with Yields and Settle', async ({ page }, info) => {
      const { fixture } = wallsFixture();
      await loadFixture(page, coreFixture(fixture), fixture.turn);
      await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const view = s.views![0];
        const unit = view.units.find(u => u.owner === view.me)!;
        s.select({ kind: 'unit', id: unit.id });
      });
      const minimap = page.getByRole('region', { name: 'Minimap' });
      await expect(minimap).toBeVisible();
      await expect(minimap.locator('.map-lenses')).toHaveAttribute('data-docked', 'true');
      await expect(page.locator('.lens-toggle')).toHaveCount(0);
      await page.mouse.move(2, 2);
      await page.screenshot({ path: info.outputPath('docked.png'), animations: 'disabled' });
      const yields = minimap.getByRole('checkbox', { name: /^Yields/ });
      await yields.click();
      await expect(yields).toHaveAttribute('aria-checked', 'true');
      await expect(yields).toHaveAttribute('title', /One icon per point/);
      await page.mouse.move(2, 2);
      await page.screenshot({ path: info.outputPath('yields.png'), animations: 'disabled' });
      await minimap.getByRole('radio', { name: 'Settle', exact: true }).click();
      const legend = minimap.locator('.settle-legend');
      await expect(legend).toBeVisible();
      const box = (await legend.boundingBox())!;
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.y).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width).toBeLessThanOrEqual(viewport.width + 1);
      await page.mouse.move(2, 2);
      await page.screenshot({ path: info.outputPath('settle-yields.png'), animations: 'disabled' });
    });
  });
}
