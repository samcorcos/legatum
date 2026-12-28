import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { goalCitiesFixture } from '../../src/test/goalCitiesFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { tileIndex } from '../../src/hex';
import { spawnUnit } from '../../src/test/fixtureEngine';
import { dismissCelebrations, loadFixture, selectThing, type GameWindow } from './helpers';

for (const [width, height] of [[1000, 600], [1440, 900], [390, 664], [320, 568]]) test.describe('Questions at ' + width, () => {
  const phone = width < 700;
  test.use({ viewport: { width, height }, hasTouch: phone, isMobile: phone });
  test('the city’s button answers from its forecast and points at a build without ordering it', async ({ page }) => {
    test.setTimeout(150_000);
    const state = improvementCity();
    await loadFixture(page, coreFixture(state), 12);
    await selectThing(page, 'city', state.cities[0].id);
    if (phone) await page.getByTestId('city-tray-page').click();
    const bar = page.locator('dialog.command-bar'), answer = bar.getByRole('status');
    const orders = () => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().orders);
    const before = await orders();
    const ask = page.getByRole('button', { name: 'Ask a question' });
    await ask.scrollIntoViewIfNeeded();
    await page.screenshot({ path: 'test-results/ask-button-' + width + '.png' });
    await ask.click();
    await page.screenshot({ path: 'test-results/ask-' + width + '.png' });
    await bar.getByRole('option', { name: /build faster/ }).click();
    const production = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const v = s.views![s.seat];
      return v.cities.find(c => c.owner === v.me)!.detail!.yields.total.production;
    });
    await expect(answer).toContainText('You get ' + production + ' Production');
    await page.screenshot({ path: 'test-results/answer-' + width + '.png' });
    await bar.getByRole('option', { name: 'Show me' }).click();
    await expect(bar).toHaveCount(0);
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    await expect(page.locator('.production-choice button.prod:focus, [data-advisor-build]:focus')).toHaveCount(1);
    expect(await orders()).toEqual(before);
    await page.screenshot({ path: 'test-results/show-' + width + '.png' });
    await page.keyboard.press('Tab');
    await expect(page.getByTestId('advisor-ring')).toHaveCount(0);
  });

  test('the menu’s question about production needs no city open', async ({ page }) => {
    test.skip(!phone, 'a desktop panel opens with its city');
    test.setTimeout(150_000);
    await loadFixture(page, coreFixture(improvementCity()), 12);
    await dismissCelebrations(page);
    await page.getByTestId('menu-medallion').click();
    await page.getByTestId('menu-ask').click();
    const bar = page.locator('dialog.command-bar');
    await bar.getByRole('combobox').fill('how do I improve production?');
    await bar.getByRole('option', { name: /build faster/ }).click();
    await expect(bar.getByRole('status')).toContainText('Consider the');
    await bar.getByRole('option', { name: 'Show me' }).click();
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    await page.screenshot({ path: 'test-results/menu-production-' + width + '.png' });
  });

  test('a typed question names the unit that can equip Siege and points at the button', async ({ page }) => {
    test.setTimeout(150_000);
    // A Spearman beside a city that owns an Iron deposit, with the technologies for both.
    const state = improvementCity(), home = state.cities[0];
    const spot = state.tileCity.findIndex((id, i) => id === home.id && i !== tileIndex(home.pos, state.width, state.height));
    (state.resource ??= state.terrain.map(() => null))[spot] = 'Iron';
    state.players[0].techs = [...new Set([...state.players[0].techs, 'BronzeWorking', 'Masonry', 'Mathematics', 'IronWorking'] as const)];
    spawnUnit(state, 0, 'Spearman', home.pos, false);
    await loadFixture(page, coreFixture(state), state.turn);
    await dismissCelebrations(page);
    if (phone) {
      await page.getByTestId('menu-medallion').click();
      await page.getByTestId('menu-ask').click();
    } else await page.keyboard.press('Control+k');
    const bar = page.locator('dialog.command-bar');
    await bar.getByRole('combobox').fill('what units are good for attacking cities?');
    await bar.getByRole('option', { name: /^What units are good/ }).click();
    await expect(bar.getByRole('status')).toContainText('can equip Siege now');
    // The whole answer shows, down to the unit it names.
    expect(await bar.getByRole('status').evaluate((e) => e.scrollHeight - e.clientHeight)).toBeLessThanOrEqual(1);
    await page.screenshot({ path: 'test-results/siege-' + width + '.png' });
    await bar.getByRole('option', { name: 'Show me' }).click();
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    await page.screenshot({ path: 'test-results/siege-show-' + width + '.png' });
  });

  test('the Royal Tomb explains why the Granary is waiting', async ({ page }) => {
    test.setTimeout(150_000);
    const { fixture, b } = goalCitiesFixture('egyptWork');
    await loadFixture(page, coreFixture(fixture), fixture.turn);
    await dismissCelebrations(page);
    await selectThing(page, 'city', b);
    if (phone) await page.getByTestId('city-tray-page').click();
    await page.getByRole('button', { name: 'Ask a question' }).click();
    const bar = page.locator('dialog.command-bar'), answer = bar.getByRole('status');
    await bar.getByRole('option', { name: /build faster/ }).click();
    await expect(answer).toContainText('The Royal Tomb takes');
    await expect(answer).toContainText('Granary waits');
    await page.screenshot({ path: 'test-results/tomb-' + width + '.png' });
    await page.evaluate(city => {
      const game = (window as unknown as GameWindow).legatum.getState();
      game.editOrders((orders, view) => [...orders, {
        type: 'BuyItem', city, item: view.cities.find(c => c.id === city)!.detail!.producing!,
      }]);
    }, b);
    await expect(answer).toContainText('Royal Granary with Gold. It arrives when the turn ends.');
    await expect(answer).not.toContainText('Granary waits');
  });
});
