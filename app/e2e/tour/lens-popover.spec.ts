import { test, expect } from '../fixtures';
import { wallsFixture } from '../../src/test/wallsFixture';
import { coreFixture } from '../../src/test/coreFixture';
import { loadFixture, type GameWindow } from './helpers';

for (const viewport of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test.describe(`map options ${viewport.width}`, () => {
    test.use({ viewport });
    test('compact chooser contains Yields and Settle controls and legend text', async ({ page }, info) => {
      const { fixture } = wallsFixture();
      await loadFixture(page, coreFixture(fixture), fixture.turn);
      await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const view = s.views![0];
        const unit = view.units.find(u => u.owner === view.me)!;
        s.select({ kind: 'unit', id: unit.id });
      });
      const toggle = page.locator('.lens-toggle');
      const chooser = page.getByRole('region', { name: 'Choose map options' });
      const open = async () => { if (!(await chooser.isVisible())) await toggle.click(); };
      const fits = async () => {
        await expect(chooser).toBeVisible();
        expect(await chooser.evaluate(el => {
          const box = el.getBoundingClientRect();
          const issues: string[] = [];
          if (box.left < 0 || box.right > innerWidth || box.top < 0 || box.bottom > innerHeight) issues.push('off viewport');
          if (el.scrollWidth > el.clientWidth + 1) issues.push('horizontal scroll');
          for (const child of el.querySelectorAll('button, b, small, p, em')) {
            const r = child.getBoundingClientRect();
            if (r.left < box.left || r.right > box.right + 1) issues.push(`${child.tagName} crosses border`);
            const range = document.createRange(); range.selectNodeContents(child);
            for (const text of range.getClientRects()) if (text.left < box.left || text.right > box.right + 1) issues.push(`${child.tagName} text crosses border`);
          }
          return issues;
        })).toEqual([]);
        const title = chooser.locator('.lens-sheet-head b');
        expect(await title.evaluate(el => el.getBoundingClientRect().height)).toBeLessThan(30);
      };
      await open(); await fits();
      await expect(page.locator('.map-lenses')).toHaveAttribute('data-chip', 'true');
      await page.mouse.move(2, 2);
      await page.screenshot({ path: info.outputPath('chip.png'), animations: 'disabled' });
      await chooser.getByRole('checkbox', { name: /^Yields/ }).click();
      await expect(chooser.getByRole('checkbox', { name: /^Yields/ })).toHaveAttribute('aria-checked', 'true');
      await fits(); await page.mouse.move(2, 2);
      await page.screenshot({ path: info.outputPath('yields.png'), animations: 'disabled' });
      await chooser.getByRole('radio', { name: 'Settle', exact: true }).click();
      await open(); await fits();
      await expect(chooser.locator('.settle-legend')).toBeVisible();
      await page.mouse.move(2, 2);
      await page.screenshot({ path: info.outputPath('settle-yields.png'), animations: 'disabled' });
      await page.keyboard.press('Escape');
      await expect(chooser).toBeHidden(); await expect(toggle).toBeFocused();
    });
  });
}
