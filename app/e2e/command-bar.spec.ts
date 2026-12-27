import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { citiesFixture } from '../src/test/citiesFixture';
import type { useGame } from '../src/store';

for (const [width, height] of [[1000, 600], [1440, 900]]) {
  test('command bar navigates without issuing orders at ' + width, async ({ page }, testInfo) => {
    await page.setViewportSize({ width, height });
    const game = citiesFixture();
    game.setup.deals = true;
    game.cities[0].name = 'Rome';
    await openGame(page, coreFixture(game), { turn: 2, waitTurn: 2 });
    const state = () => page.evaluate(() => {
      const s = (window as unknown as Window & { legatum: typeof useGame }).legatum.getState();
      return { orders: s.orders, selection: s.selection, focus: s.focus, turn: s.views![s.seat]!.turn };
    });
    const before = await state();
    const search = page.getByRole('combobox', { name: 'Find a screen or place' });
    const go = async (q: string) => {
      await page.keyboard.press('Control+k');
      await expect(search).toBeFocused();
      await search.fill(q);
      await search.press('Enter');
      await expect(search).toHaveCount(0);
    };
    await page.keyboard.press('Meta+k');
    await expect(search).toBeFocused();
    await page.screenshot({ path: testInfo.outputPath('command-bar.png') });
    await search.press('ArrowDown');
    await expect(page.getByRole('option', { selected: true })).toContainText('Army');
    await search.press('Enter');
    await expect(page.getByRole('heading', { name: 'Army', exact: true })).toBeVisible();
    await go('cities');
    await expect(page.getByRole('heading', { name: 'Cities', exact: true })).toBeVisible();
    await page.keyboard.press('Control+k');
    await search.fill('zzzzzz');
    await search.press('Enter');
    await expect(search).toBeFocused();
    await search.press('Escape');
    await expect(page.getByTestId('cities-overview')).toBeVisible();
    await go('trade');
    await expect(page.getByTestId('diplomacy-takeover')).toBeVisible();
    await expect(page.getByTestId('quick-trade')).toBeVisible();
    await go('buy');
    await expect(page.getByTestId('quick-deals-tab-buy')).toHaveAttribute('aria-selected', 'true');
    await go('relations');
    await expect(page.getByRole('tab', { name: 'Relations' })).toHaveAttribute('aria-selected', 'true');
    await go('rome');
    await expect(page.getByTestId('diplomacy-takeover')).toBeHidden();
    expect(await state()).toMatchObject({ orders: before.orders, turn: before.turn, selection: { kind: 'city', id: game.cities[0].id }, focus: { hex: game.cities[0].pos } });
    await go('orders');
    await expect(page.locator('.orders-toggle')).toBeFocused();
    await go('research');
    await expect(page.locator('dialog.tech-modal')).toBeVisible();
    await go('shortcuts');
    await expect(page.locator('dialog[data-dismissible="guide"]')).toContainText('⌘K');
    await go('victory');
    await expect(page.getByTestId('objective-sheet')).toBeVisible();
    await go('settings');
    await expect(page.locator('dialog[open]')).toBeVisible();
    await page.keyboard.press('Control+k');
    await expect(search).toHaveCount(0);
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Menu', exact: true }).click();
    await page.getByRole('button', { name: /Command bar/ }).click();
    await expect(search).toBeFocused();
    await page.evaluate(() => {
      const store = (window as unknown as Window & { legatum: typeof useGame }).legatum;
      store.setState({ observer: { ...store.getState().observer, active: true } });
    });
    await expect(search).toHaveCount(0);
    await page.keyboard.press('Control+k');
    await expect(search).toHaveCount(0);
  });
}
