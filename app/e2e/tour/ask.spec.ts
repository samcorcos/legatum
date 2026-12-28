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
    await bar.getByRole('option', { name: /^How can .* build faster/ }).click();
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
    await bar.getByRole('option', { name: /^How can .* build faster/ }).click();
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

  test('phone answers lead past an open city and a waiting promotion', async ({ page }) => {
    test.skip(!phone, 'a desktop panel covers neither');
    test.setTimeout(150_000);
    const state = improvementCity(), home = state.cities[0];
    state.players[0].techs = [...new Set([...state.players[0].techs, 'Masonry'] as const)];
    const id = spawnUnit(state, 0, 'Spearman', home.pos, false).id;
    await loadFixture(page, coreFixture(state), state.turn);
    await dismissCelebrations(page);
    const orders = () => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().orders);
    const before = await orders();
    const bar = page.locator('dialog.command-bar');
    await selectThing(page, 'city', home.id);
    await page.getByTestId('city-tray-page').click();
    await page.getByRole('button', { name: 'Ask a question' }).click();
    await bar.getByRole('combobox').fill('where should I settle?');
    await bar.getByRole('option', { name: /^Where should I settle/ }).click();
    await bar.getByRole('option', { name: 'Show me good sites' }).click();
    await expect(page.getByTestId('city-page')).toHaveCount(0);
    await expect(page.getByText('Exceptional')).toBeVisible();
    await page.screenshot({ path: 'test-results/settle-' + width + '.png' });
    // A hurt veteran with a perk to choose, put into the view as the core would send it.
    await page.evaluate((unit) => {
      const game = (window as unknown as GameWindow).legatum, s = game.getState();
      game.setState({ views: s.views!.map((v, i) => i !== s.seat ? v : { ...v, units: v.units.map((u) => u.id !== unit ? u
        : { ...u, hp: 40, level: 1, promotion_choices: ['Bulwark', 'Shock'], resting_heal: { total: 20, parts: [['Home territory', 20]] } }) }) } as never);
    }, id);
    await page.getByTestId('menu-medallion').click();
    await page.getByTestId('menu-ask').click();
    await bar.getByRole('combobox').fill('how do I heal?');
    await bar.getByRole('option', { name: /^How do I heal my units/ }).click();
    await bar.getByRole('option', { name: 'Show me' }).click();
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    await expect(page.locator('[data-advisor-action="heal"]')).toBeFocused();
    await page.screenshot({ path: 'test-results/heal-show-' + width + '.png' });
    expect(await orders()).toEqual(before);
    // Walls: ringed while the city can start them, then only reported.
    const defend = async () => {
      await page.getByTestId('menu-medallion').click();
      await page.getByTestId('menu-ask').click();
      await bar.getByRole('combobox').fill('how do I defend my cities?');
      await bar.getByRole('option', { name: /^How do I defend/ }).click();
    };
    await defend();
    await bar.getByRole('option', { name: 'Show me ' + home.name }).click();
    await expect(page.locator('[data-advisor-build][data-item="b:Walls"]')).toBeFocused();
    await page.evaluate((city) => (window as unknown as GameWindow).legatum.getState()
      .editOrders((list) => [...list, { type: 'SetProduction', city, item: { kind: 'Building', building: 'Walls' } }]), home.id);
    await defend();
    await expect(bar.getByRole('status')).toContainText('on the way');
    await expect(bar.getByRole('option', { name: /^Show me/ })).toHaveCount(0);
  });

  test('the soldier to train first has a card to point at, whatever waits in the queue', async ({ page }) => {
    test.skip(!phone, 'the desktop panel shows every older unit');
    test.setTimeout(90_000);
    const state = improvementCity(), home = state.cities[0];
    state.players[0].techs = [...new Set([...state.players[0].techs, 'BronzeWorking', 'Masonry', 'Mathematics', 'IronWorking'] as const)];
    await loadFixture(page, coreFixture(state), state.turn);
    await dismissCelebrations(page);
    const orders = () => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().orders);
    const before = await orders();
    const bar = page.locator('dialog.command-bar');
    for (const blocked of [false, true]) {
      // No soldiers, and a Phalangite waiting in an idle city: free to start, then short of Iron.
      await page.evaluate((short) => {
        const game = (window as unknown as GameWindow).legatum, s = game.getState();
        game.setState({ selection: null, views: s.views!.map((v, i) => i !== s.seat ? v : { ...v, units: v.units.filter((u) => u.owner !== v.me),
          cities: v.cities.map((c) => {
            if (c.owner !== v.me || !c.detail) return c;
            const spearman = c.detail.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
            const item = { kind: 'Unit', unit: 'Phalangite' } as const;
            return { ...c, detail: { ...c.detail, producing: null, production_queue: [item], options: c.detail.options
              .filter((o) => !(o.item.kind === 'Unit' && o.item.unit === 'Phalangite')).flatMap((o) => o !== spearman ? [o]
                : [o, { ...o, item, resource_blocker: short ? 'No Iron to spare: 1 of 1 used.' : null, supply_need: short ? 'Iron' : null }]) } };
          }) }) } as never);
      }, blocked);
      await page.getByTestId('menu-medallion').click();
      await page.getByTestId('menu-ask').click();
      await bar.getByRole('combobox').fill('what units are good for attacking cities?');
      await bar.getByRole('option', { name: /^What units are good/ }).click();
      const said = await bar.getByRole('status').innerText();
      await bar.getByRole('option', { name: 'Show me ' + home.name }).click();
      await expect(page.getByTestId('advisor-ring')).toBeVisible();
      const card = page.locator('[data-advisor-build]:focus');
      await expect(card).toBeVisible();
      expect(said).toMatch(new RegExp('Train an? ' + await card.getAttribute('data-name') + ' in ' + home.name));
      if (blocked) await expect(card).toHaveAttribute('data-item', 'u:Spearman');
      await page.screenshot({ path: `test-results/train-${blocked}-${width}.png` });
      expect(await orders()).toEqual(before);
      await page.getByTestId('city-tray-close').click();
    }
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
    await bar.getByRole('option', { name: /^How can .* build faster/ }).click();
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
