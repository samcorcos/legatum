import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { citiesFixture } from '../src/test/citiesFixture';
import type { useGame } from '../src/store';
import { panel } from './sections';

for (const desk of [false, true]) for (const [width, height] of [[1000, 600], [1440, 900]]) test(`This Turn opens right after a city closes the side panel at ${width}${desk ? ' in the desktop frame' : ''}`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  const game = citiesFixture();
  game.cities[0].name = 'Rome';
  await openGame(page, coreFixture(game), { turn: 2, waitTurn: 2, url: desk ? '/?client=wasm&desk=1' : '/?client=wasm' });
  const search = page.getByRole('combobox', { name: 'Ask a question, or find anything in the game' });
  // The panel is still sliding out when Orders is asked for: This Turn must open beside the turn button, not in the panel that goes.
  for (const q of ['relations', 'rome', 'orders']) {
    await page.keyboard.press('Control+k');
    await search.fill(q);
    await search.press('Enter');
    await expect(search).toHaveCount(0);
  }
  const orders = page.locator('.orders-toggle');
  await expect(panel(page)).toBeHidden();
  if (desk) {
    // The rail leaves out an empty list of orders, so its header takes the focus, and at once: a later move would take it from the player.
    const rail = page.getByTestId('desk-rail');
    await expect(rail).toHaveAccessibleName('This Turn');
    await expect(orders).toHaveCount(0);
    await expect(rail.getByRole('button', { name: /^Close/ })).toBeFocused({ timeout: 2_500 });
    return;
  }
  await expect(orders).toBeFocused();
  await expect(orders).toHaveAttribute('aria-expanded', 'true');
});

for (const [width, height] of [[1000, 600], [1440, 900]]) test(`Rivals opens right after a city closes the side panel at ${width} in the desktop frame`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  const game = citiesFixture();
  game.cities[0].name = 'Rome';
  await openGame(page, coreFixture(game), { turn: 2, waitTurn: 2, url: '/?client=wasm&desk=1' });
  const search = page.getByRole('combobox', { name: 'Ask a question, or find anything in the game' });
  // The race is drawn only once the side panel has slid out, so its rail stands empty for a moment.
  for (const q of ['relations', 'rome', 'rivals']) {
    await page.keyboard.press('Control+k');
    await search.fill(q);
    await expect(page.getByRole('option', { selected: true })).toBeVisible();
    await search.press('Enter');
    await expect(search).toHaveCount(0);
  }
  await expect(page.getByTestId('desk-rail')).toHaveAccessibleName('Victory race');
  await expect(page.getByTestId('leader-ribbon-popover')).toBeVisible();
  await expect(page.locator('#leader-ribbon-drawer button').first()).toBeFocused();
});

for (const [width, height] of [[1000, 600], [1440, 900]]) {
  test('command bar finds, explains and does things at ' + width, async ({ page }, testInfo) => {
    test.slow(); // A long tour: on a busy machine it passes the usual limit with every step passing.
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
    const search = page.getByRole('combobox', { name: 'Ask a question, or find anything in the game' });
    const go = async (q: string) => {
      await page.keyboard.press('Control+k');
      await expect(search).toBeFocused();
      await search.fill(q);
      // The Guide can arrive after the words. Until then Enter takes no row for a rule it explains.
      await expect(page.getByRole('option', { selected: true })).toBeVisible();
      await search.press('Enter');
      await expect(search).toHaveCount(0);
    };
    await page.mouse.move(width / 2, height / 2);
    await page.mouse.wheel(0, width === 1000 ? 120 : -120);
    await page.mouse.move(0, 0);
    await page.keyboard.press('Meta+k');
    await expect(search).toBeFocused();
    await page.screenshot({ path: testInfo.outputPath('command-bar.png') });
    await search.press('ArrowDown');
    await expect(page.getByRole('option', { selected: true })).toContainText('How do I win?');
    await search.fill('army');
    await search.press('Enter');
    const open = panel(page).locator('.ep-nav > [aria-current]');
    await expect(open).toHaveText(/^Army/);
    await go('cities');
    await expect(open).toHaveText(/^Cities/);
    await page.keyboard.press('Control+k');
    await search.fill('zzzzzz');
    await search.press('Enter');
    await expect(search).toBeFocused();
    await expect(search).toHaveValue('zzzzzz');
    await search.press('Escape');
    await expect(open).toHaveText(/^Cities/);
    await go('trade');
    await expect(open).toHaveText(/^Trade/);
    await go('buy resources');
    await expect(open).toHaveText(/^Trade/);
    await go('relations');
    await expect(open).toHaveText(/^Diplomacy/);
    await expect(page.getByTestId('empire-relations')).toHaveAttribute('open', '');
    await go('rome');
    expect(await state()).toMatchObject({ orders: before.orders, turn: before.turn, selection: { kind: 'city', id: game.cities[0].id }, focus: { hex: game.cities[0].pos } });
    await go('orders');
    await expect(page.locator('.orders-toggle')).toBeFocused();
    await go('rivals');
    await expect(page.getByTestId('leader-ribbon-popover')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('leader-ribbon-popover')).toBeHidden();
    await go('research');
    await expect(page.locator('dialog.tech-modal')).toBeVisible();
    await go('shortcuts');
    await expect(page.locator('dialog[data-dismissible="guide"]')).toContainText('⌘K');
    await go('victory');
    await expect(page.getByTestId('objective-sheet')).toBeVisible();
    // Looking something up: what it is, whole inside the window, and Enter opens it.
    const told = page.locator('.command-text');
    for (const [query, name, says] of [['steel', 'Steel', 'Howitzer'], ['uluru', 'Uluru', 'Gold'], ['what is occupation lock', 'Occupation lock', 'stays as its garrison']]) {
      await page.keyboard.press('Control+k');
      await search.fill(query!);
      await expect(page.getByRole('option', { selected: true })).toContainText(name!);
      await expect(told).toContainText(says!);
      const box = (await page.locator('.command-bar').boundingBox())!;
      expect(box.y + box.height).toBeLessThanOrEqual(height);
      await page.screenshot({ path: testInfo.outputPath(`command-bar-${query}.png`) });
      await search.press('Escape');
    }
    await go('steel');
    await expect(page.locator('dialog.tech-modal')).toBeVisible();
    await expect(page.locator('dialog.tech-modal').getByRole('heading', { name: 'Steel' })).toBeInViewport();
    await page.screenshot({ path: testInfo.outputPath('research-at-steel.png') });
    await go('occupation lock');
    await expect(page.locator('dialog[data-dismissible="guide"]').getByText('Occupation lock.')).toBeInViewport();
    await page.screenshot({ path: testInfo.outputPath('guide-at-rule.png') });
    // Doing something: the same order the unit's own button gives, and why not when it can't be done.
    const type = async (q: string) => { await page.keyboard.press('Control+k'); await search.fill(q); };
    const best = page.getByRole('option', { selected: true });
    await type('pause');
    await expect(best).toContainText('Pause the game');
    await expect(told).toContainText('waits until you end');
    await page.screenshot({ path: testInfo.outputPath('command-bar-pause.png') });
    await search.press('Enter');
    await expect(search).toBeFocused();
    await search.fill('save');
    await expect(best).toContainText('Save to file');
    await search.press('Escape');
    await page.keyboard.press('Escape');
    await page.evaluate(() => {
      const s = (window as unknown as Window & { legatum: typeof useGame }).legatum.getState();
      s.select({ kind: 'unit', id: s.views![s.seat]!.units.find((u) => u.owner === s.views![s.seat]!.me && u.military)!.id });
    });
    await expect(page.locator('.unit-panel')).toBeVisible();
    const given = (await state()).orders.flat().length;
    await type('skip');
    await expect(best).toContainText('Skip this turn');
    await page.screenshot({ path: testInfo.outputPath('command-bar-order.png') });
    await search.press('Enter');
    await expect(search).toHaveCount(0);
    expect((await state()).orders.flat().length).toBe(given + 1);
    await type('end turn');
    await expect(best).toContainText('End turn');
    await search.press('Escape');
    await go('victory');
    await page.keyboard.press('Control+k');
    await search.fill('sound');
    await search.press('Enter');
    await expect(page.getByRole('option', { selected: true })).toContainText('Turn on sound');
    await search.press('Enter');
    await expect(page.getByRole('option', { selected: true })).toContainText('Turn off sound');
    await search.fill('settings');
    await page.screenshot({ path: testInfo.outputPath('command-bar-settings.png') });
    await search.press('Escape');
    await expect(page.getByTestId('objective-sheet')).toBeVisible();
    await go('settings');
    await expect(page.locator('dialog[open]')).toBeVisible();
    await page.keyboard.press('Control+k');
    await expect(search).toHaveCount(0);
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: 'Menu', exact: true }).click();
    await page.getByRole('button', { name: /Ask or search/ }).click();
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
