// The Tactical and Empire buttons stay clickable beside an open card with a lens on (issue 5118). Needs a graphics card.
import { test, expect } from '../fixtures';
import { changeView, MAP_ARGS, needsTheMap, openMap, beginIndustrialAge, share } from './empireMap';
import { shot, SIZES, type GameWindow } from './helpers';

needsTheMap();
test.use({ channel: 'chromium', launchOptions: { args: MAP_ARGS } });

for (const size of SIZES) test.describe(`the two map buttons ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(180_000);

  test('no lens bar or legend covers them', async ({ page }) => {
    await openMap(page, 'p892-alliance-loop-t20', 20);
    await beginIndustrialAge(page);
    // A Settler, and a Fighter for the Air lens.
    await changeView(page, (v) => {
      const city = v.cities.find((c) => c.owner === v.me)!, [settler, soldier] = v.units.filter((u) => u.owner === v.me);
      Object.assign(settler!, { kind: 'Settler', military: false, pos: city.pos });
      if (soldier) Object.assign(soldier, { kind: 'Spearman', military: true });
      v.diplomacy.proposals = [];
      v.aircraft = [{ id: 99999, owner: v.me, kind: 'Fighter', city: city.id, hp: 100, level: 0, upgrade_options: [], promotions: [], promotion_choices: null }] as never;
    });
    const ids = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!, own = v.units.filter((u) => u.owner === v.me);
      return { settler: own.find((u) => u.kind === 'Settler')!.id, soldier: own.find((u) => u.kind === 'Spearman')!.id, city: v.cities.find((c) => c.owner === v.me)!.id };
    });
    const lens = page.locator('.map-lenses');
    const clear = () => page.evaluate(() => [...document.querySelectorAll('.empire-switch button')].map((b) => { const r = b.getBoundingClientRect(); return b.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)); }));
    for (const [name, selection] of [['settler', { kind: 'unit', id: ids.settler }], ['soldier', { kind: 'unit', id: ids.soldier }], ['city', { kind: 'city', id: ids.city }]] as const) {
      // A soldier's card or a city's has the lens bar only while a lens is on, so the lens comes first.
      await page.evaluate((sel) => (window as unknown as GameWindow).legatum.getState().select(sel), { kind: 'unit', id: ids.settler } as const);
      await lens.getByRole('radio', { name: 'Settle' }).click();
      await page.evaluate((sel) => (window as unknown as GameWindow).legatum.getState().select(sel), selection);
      await lens.getByRole('radio', { name: 'Settle' }).click();
      await expect(lens.locator('.settle-legend')).toBeVisible();
      await expect.poll(clear, { message: `${name}, Settle` }).toEqual([true, true]);
      if (name === 'settler') await shot(page, size, 'empire-buttons-settler');
      await lens.getByRole('button', { name: 'Pins' }).click();
      await expect(page.getByTestId('pins-help')).toBeVisible();
      await expect.poll(clear, { message: `${name}, Pins` }).toEqual([true, true]);
      await lens.getByRole('button', { name: 'Pins' }).click();
      await lens.getByRole('radio', { name: 'Air' }).click();
      await expect(lens.locator('.lens-legend')).toBeVisible();
      await expect.poll(clear, { message: `${name}, Air` }).toEqual([true, true]);
    }
    await page.evaluate((sel) => (window as unknown as GameWindow).legatum.getState().select(sel), { kind: 'unit', id: ids.settler } as const);
    await lens.getByRole('radio', { name: 'Default' }).click();
    await expect.poll(clear, { message: 'settler, Default' }).toEqual([true, true]);
    await page.getByRole('button', { name: 'Empire', exact: true }).click();
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(1);
  });
});
