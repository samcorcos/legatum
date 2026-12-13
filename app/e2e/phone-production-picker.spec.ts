import { test, expect } from './fixtures';
import { FixtureClient, makeStandardSetup } from '../src/test/fixtureEngine';
import { loadFixture, selectThing, type GameWindow } from './tour/helpers';

for (const [width, height] of [[320, 568], [390, 664]]) test.describe(`Production at ${width}×${height}`, () => {
  test.use({ viewport: { width, height }, hasTouch: true, reducedMotion: 'reduce' });

  test('opening Athens shows multiple builds and inspecting a choice places no order', async ({ page }) => {
    const client = new FixtureClient();
    const setup = makeStandardSetup('1805', 'Athens', 'India', 'Ada', 'Bo');
    setup.players = setup.players.map((p, team) => ({ ...p, team, is_human: team === 0 }));
    await client.newGame(setup);
    const view = client.view(0);
    const city = view.cities.find((c) => c.owner === view.me)!;
    await loadFixture(page, client.save(), view.turn);
    await selectThing(page, 'city', city.id);

    const panel = page.locator('.phone-sheet .city-panel');
    const rows = panel.locator('summary.prod-disclosure');
    const scout = rows.filter({ hasText: 'Scout' });
    const spearman = rows.filter({ hasText: 'Spearman' });
    // Check before tapping. Playwright can scroll an offscreen choice into view on tap.
    const settler = rows.filter({ hasText: 'Settler' });
    for (const row of [scout, settler, spearman]) {
      await expect(row.locator('..')).toHaveJSProperty('open', false);
      await expect.poll(() => row.evaluate((el) => {
        const r = el.getBoundingClientRect();
        const head = document.querySelector('.phone-sheet .cp-head')!.getBoundingClientRect();
        const dock = document.querySelector('.phone-turn-dock')!.getBoundingClientRect();
        return r.height >= 44 && r.top >= head.bottom && r.bottom <= dock.top
          && el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
      })).toBe(true);
    }

    const orders = () => page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return s.orders[s.seat];
    });
    const initial = await orders();
    await scout.tap();
    await expect(scout.locator('..')).toHaveJSProperty('open', true);
    expect(await orders()).toEqual(initial);
    await spearman.tap();
    await expect(spearman.locator('..')).toHaveJSProperty('open', true);
    await expect(scout.locator('..')).toHaveJSProperty('open', false);
    expect(await orders()).toEqual(initial);
    await panel.getByRole('button', { name: 'Build Spearman', exact: true }).tap();
    await expect.poll(orders).toContainEqual(expect.objectContaining({
      type: 'SetProductionQueue', city: city.id, queue: [{ kind: 'Unit', unit: 'Spearman' }],
    }));
  });
});
