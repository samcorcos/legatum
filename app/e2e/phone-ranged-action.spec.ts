import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { turnReportFixture } from '../src/test/turnReportFixture';
import { loadFixture, selectThing } from './tour/helpers';

for (const [width, height] of [[320, 568], [390, 664]]) test.describe(`Archer at ${width}×${height}`, () => {
  test.use({ viewport: { width, height }, hasTouch: true, reducedMotion: 'reduce' });

  test('a Spearman two tiles away makes Ranged Attack the first peek action beside Move', async ({ page }) => {
    const { fixture, archer } = turnReportFixture();
    fixture.units.find((u) => u.id === archer)!.xp = 0; // No promotion competing for the first action.
    await loadFixture(page, coreFixture(fixture), 2);
    await selectThing(page, 'unit', archer);

    const row = page.locator('.phone-sheet[data-peek="true"] .phone-primary-actions');
    const shot = row.getByRole('button', { name: 'Ranged Attack', exact: true });
    const move = row.getByRole('button', { name: 'Move', exact: true });
    await expect(shot).toHaveAttribute('data-primary-action', 'true');
    await expect(row.locator('button').first()).toHaveAccessibleName('Ranged Attack');
    await expect(row.locator('button').nth(1)).toHaveAccessibleName('Move');
    // Check before tapping because Playwright can scroll a clipped button into view.
    for (const button of [shot, move]) {
      await expect(button).toBeEnabled();
      await expect(button).toBeInViewport({ ratio: 1 });
      await expect.poll(() => button.evaluate((el) => {
        const r = el.getBoundingClientRect();
        return r.height >= 44 && el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight
          && el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
      })).toBe(true);
    }
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/archer-${width}.png` });
    await shot.tap();
    await expect(page.getByTestId('phone-targeting')).toContainText('Tap a target within range.');
  });
});
