import { test, expect } from './fixtures';
import { FixtureClient, makeStandardSetup } from '../src/test/fixtureEngine';
import { loadFixture, selectThing, type GameWindow } from './tour/helpers';

for (const [width, height] of [[320, 568], [390, 664]]) test.describe(`Production at ${width}×${height}`, () => {
  test.use({ viewport: { width, height }, hasTouch: true, reducedMotion: 'reduce' });

  test('inspect, build, queue and cancel purchases from the city tray', async ({ page }) => {
    test.setTimeout(120_000);
    const client = new FixtureClient();
    const setup = makeStandardSetup('1805', 'Athens', 'India', 'Ada', 'Bo');
    setup.players = setup.players.map((p, team) => ({ ...p, team, is_human: team === 0 }));
    await client.newGame(setup);
    client.debugState().players[0].gold = 500;
    const view = client.view(0);
    const city = view.cities.find((c) => c.owner === view.me)!;
    await loadFixture(page, client.save(), view.turn);
    await selectThing(page, 'city', city.id);

    const tray = page.locator('.build-tray');
    const inspect = (name: string) => tray.getByRole('button', { name: 'Inspect ' + name, exact: true });
    const orders = () => page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return s.orders[s.seat];
    });
    const initial = await orders();
    await expect(tray).toBeVisible();
    const checkTray = async () => {
      await expect.poll(() => tray.evaluate((el) => {
        const sheet = el.closest('.phone-sheet')!.getBoundingClientRect();
        const top = Math.max(...[...document.querySelectorAll('.topbar, .phone-vp-strip')].map((e) => e.getBoundingClientRect().bottom));
        return sheet.height <= 200 && (innerWidth !== 390 || sheet.top - top >= innerHeight / 2);
      })).toBe(true);
      // A tap can scroll a hidden control into view. Check the first three cards and the escape first.
      for (const button of [inspect('Scout'), inspect('Spearman'), inspect('Archer'), tray.getByRole('button', { name: /All builds/ })]) {
        await expect.poll(() => button.evaluate((el) => {
          const r = el.getBoundingClientRect();
          return r.height >= 44 && r.width >= 44 && r.right <= innerWidth && r.bottom <= innerHeight
            && el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
        })).toBe(true);
      }
    };
    await checkTray();
    await expect(tray).toContainText('Choose what Athens builds');
    await expect(inspect('Archer')).toContainText('(Ranged)');
    await inspect('Scout').tap();
    const detail = page.locator('.build-detail');
    const back = detail.getByRole('button', { name: /Back to/ });
    await back.tap();
    expect(await orders()).toEqual(initial);
    await inspect('Spearman').tap();
    expect(await orders()).toEqual(initial);
    await detail.getByRole('button', { name: 'Build Spearman', exact: true }).tap();
    await expect.poll(orders).toContainEqual(expect.objectContaining({
      type: 'SetProductionQueue', city: city.id, queue: [{ kind: 'Unit', unit: 'Spearman' }],
    }));
    await selectThing(page, 'city', city.id);
    await checkTray();
    await expect(tray.locator('.build-status')).toContainText('Spearman');
    await inspect('Scout').tap();
    await detail.getByRole('button', { name: 'Queue Scout' }).tap();
    await back.tap();
    await checkTray();
    await expect(tray).toContainText('+1 queued');
    const queued = await orders();
    expect(queued).toContainEqual(expect.objectContaining({
      type: 'SetProductionQueue', city: city.id, queue: [{ kind: 'Unit', unit: 'Spearman' }, { kind: 'Unit', unit: 'Scout' }],
    }));
    await inspect('Archer').tap();
    expect(await orders()).toEqual(queued);
    const buy = detail.getByRole('button', { name: /^Buy Archer/ });
    await buy.tap();
    await expect(buy).toHaveAttribute('aria-pressed', 'true');
    await buy.tap();
    await back.tap();
    expect(await orders()).toEqual(queued);
    await inspect('Settler').tap();
    await expect(detail.locator('.production-blocker')).toBeVisible();
    await back.tap();
    expect(await orders()).toEqual(queued);
    const food = await tray.locator('.amt-food .amt-n').first().innerText();
    await tray.getByRole('button', { name: /All builds/ }).tap();
    await expect(page.getByTestId('city-food-net')).toHaveText(food);
    await expect(page.locator('[data-advisor="automate"]').first()).toBeAttached();
    await page.locator('.phone-sheet').dispatchEvent('advisor-release');
    await expect(page.locator('.phone-sheet')).toHaveAttribute('data-tall', 'true');
    await page.getByRole('button', { name: /^Buy a tile/ }).first().tap();
    await page.locator('.city-placement-cancel').tap();
    await expect(tray).toBeVisible();
    expect(await orders()).toEqual(queued);
    for (const occupied of [true, false]) {
      await page.evaluate(({ id, occupied }) => {
        const store = (window as unknown as GameWindow).legatum;
        const s = store.getState();
        const views = [...s.views!];
        const v = views[s.seat];
        views[s.seat] = { ...v, cities: v.cities.map((c) => c.id === id ? { ...c, occupation_lock: occupied ? 1 : null } : c) };
        store.setState({ views, observer: { ...s.observer, active: !occupied } });
      }, { id: city.id, occupied });
      await expect(page.locator('.phone-selection-note')).toContainText(occupied ? 'Occupied' : 'Athens');
      await expect(page.locator('.phone-sheet-body button')).toHaveCount(0);
    }
  });
});
