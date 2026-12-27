import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { loadFixture, selectThing } from './helpers';

for (const [width, height] of [[1000, 600], [1440, 900], [390, 844]]) {
  test('production advice shows a build without ordering it at ' + width, async ({ page }) => {
    test.setTimeout(150_000);
    await page.setViewportSize({ width, height });
    const state = improvementCity();
    await loadFixture(page, coreFixture(state), 12);
    await selectThing(page, 'city', state.cities[0].id);
    if (width === 390) await page.getByTestId('city-tray-page').click();
    const advice = page.locator('.production-advice');
    await advice.locator('summary').first().click();
    const show = advice.getByRole('button');
    await expect(show).toBeVisible();
    await advice.scrollIntoViewIfNeeded();
    await page.screenshot({ path: 'test-results/ask-' + width + '.png' });
    await show.click();
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    await expect(page.locator('.production-choice button.prod:focus, [data-advisor-build]:focus')).toHaveCount(1);
    await page.screenshot({ path: 'test-results/show-' + width + '.png' });
  });
}
