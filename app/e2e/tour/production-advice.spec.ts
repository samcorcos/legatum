import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { goalCitiesFixture } from '../../src/test/goalCitiesFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { dismissCelebrations, loadFixture, selectThing, type GameWindow } from './helpers';

for (const [width, height] of [[1000, 600], [1440, 900], [390, 664], [320, 568]]) test.describe('City question at ' + width, () => {
  const phone = width < 700;
  test.use({ viewport: { width, height }, hasTouch: phone, isMobile: phone });
  test('production advice shows a build without ordering it at ' + width, async ({ page }) => {
    test.setTimeout(150_000);
    const state = improvementCity();
    await loadFixture(page, coreFixture(state), 12);
    await selectThing(page, 'city', state.cities[0].id);
    if (phone) await page.getByTestId('city-tray-page').click();
    const advice = page.locator('.production-advice');
    const orders = () => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().orders);
    const before = await orders();
    const enabled = () => page.evaluate(() => JSON.parse(localStorage.getItem('legatum.first-game-hints.v2')!).enabled);
    expect(await enabled()).toBe(false);
    await expect(advice).toHaveJSProperty('open', false);
    await advice.locator('summary').first().click();
    const show = advice.getByRole('button');
    await expect(show).toBeVisible();
    await advice.scrollIntoViewIfNeeded();
    await page.screenshot({ path: 'test-results/ask-' + width + '.png' });
    const production = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const v = s.views![s.seat];
      return v.cities.find(c => c.owner === v.me)!.detail!.yields.total.production;
    });
    await expect(advice).toContainText('You get ' + production + ' Production');
    await show.click();
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    await expect(page.locator('.production-choice button.prod:focus, [data-advisor-build]:focus')).toHaveCount(1);
    expect(await orders()).toEqual(before);
    expect(await enabled()).toBe(false);
    await page.screenshot({ path: 'test-results/show-' + width + '.png' });
    await page.keyboard.press('Tab');
    await expect(page.getByTestId('advisor-ring')).toHaveCount(0);
  });

  test('the Royal Tomb explains why the Granary is waiting', async ({ page }) => {
    test.setTimeout(150_000);
    const { fixture, b } = goalCitiesFixture('egyptWork');
    await loadFixture(page, coreFixture(fixture), fixture.turn);
    await dismissCelebrations(page);
    await selectThing(page, 'city', b);
    if (phone) await page.getByTestId('city-tray-page').click();
    const advice = page.locator('.production-advice');
    await advice.locator('summary').first().click();
    await expect(advice).toContainText('The Royal Tomb takes');
    await advice.getByText('What if I keep my plan?').click();
    await expect(advice).toContainText('Granary waits');
    await expect(advice.getByRole('button')).toHaveCount(0);
    await advice.scrollIntoViewIfNeeded();
    await page.screenshot({ path: 'test-results/tomb-' + width + '.png' });
    await page.evaluate(city => {
      const game = (window as unknown as GameWindow).legatum.getState();
      game.editOrders((orders, view) => [...orders, {
        type: 'BuyItem', city, item: view.cities.find(c => c.id === city)!.detail!.producing!,
      }]);
    }, b);
    await expect(advice).toContainText('Royal Granary with Gold. It arrives when the turn ends.');
    await expect(advice).not.toContainText('Granary waits');
    await page.screenshot({ path: 'test-results/bought-' + width + '.png' });
  });
});
