import { test, expect } from '../fixtures';
import { wallsFixture } from '../../src/test/wallsFixture';
import { coreFixture } from '../../src/test/coreFixture';
import { loadFixture, type GameWindow } from './helpers';

for (const viewport of [{ width: 800, height: 600 }, { width: 1000, height: 600 }, { width: 1440, height: 900 }, { width: 1440, height: 1200 }]) {
  test.describe(`map options ${viewport.width}x${viewport.height}`, () => {
    test.use({ viewport });
    test('the lens strip works beside the minimap, and a selected unit short of a very tall window keeps only the lens that is on', async ({ page }, info) => {
      const { fixture } = wallsFixture();
      await loadFixture(page, coreFixture(fixture), fixture.turn);
      const select = (open: boolean) => page.evaluate((open) => {
        const s = (window as unknown as GameWindow).legatum.getState(), view = s.views![0];
        s.select(open ? { kind: 'unit', id: view.units.find(u => u.owner === view.me && u.kind !== 'Scout')!.id } : null);
      }, open);
      await select(false);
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
      // The card is too tall to stand above the minimap unless the window is very tall. The legend stays, clear of it.
      const tall = viewport.height > 1120, canvas = page.getByTestId('minimap-canvas'), card = page.locator('.unit-panel');
      await select(true);
      await expect(card).toBeVisible();
      await expect(legend).toBeVisible();
      await expect(canvas).toBeVisible({ visible: tall });
      const unit = (await card.boundingBox())!, key = (await legend.boundingBox())!;
      expect(key.x >= unit.x + unit.width || key.y >= unit.y + unit.height || key.y + key.height <= unit.y).toBe(true);
      await page.screenshot({ path: info.outputPath('unit-settle.png'), animations: 'disabled' });
      await minimap.getByRole('radio', { name: 'Default', exact: true }).click();
      await expect(legend).toHaveCount(0);
      await expect(minimap).toBeVisible({ visible: tall });
      if (tall) {
        // In its own corner, under the card.
        await expect.poll(async () => (await minimap.boundingBox())!.x).toBe(unit.x);
        const map = (await minimap.boundingBox())!, above = (await card.boundingBox())!;
        expect(above.y + above.height).toBeLessThanOrEqual(map.y);
      }
      await page.screenshot({ path: info.outputPath('unit.png'), animations: 'disabled' });
      await select(false);
      await expect(minimap).toBeVisible();
    });
  });
}
