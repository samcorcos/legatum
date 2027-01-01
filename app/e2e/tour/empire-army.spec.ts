// The Army section of the Empire view (issue 4798): what waits, a type opened, a whole type upgraded and taken back, 60 units of 12 types,
// and every column, then one click per type in a real late game with twenty units. `EmpireArmy.test.tsx` runs everywhere; this needs a graphics card.
import { openGame } from '../autosave';
import { coreFixture } from '../../src/test/coreFixture';
import { hallFixture } from '../../src/test/hallFixture';
import { unitStatsFor } from '../../src/data';
import type { UnitKind } from '../../src/types';
import { test, expect } from '../fixtures';
import { raceSave } from '../raceHolds';
import { beginMedievalAge, changeView, MAP_ARGS, needsTheMap, openEmpire, openMap, share, showEmpire, toEmpire } from './empireMap';
import { shot, SIZES, type GameWindow } from './helpers';

const KINDS = ['Musketman', 'Pikeman', 'MechanisedInfantry', 'RocketArtillery', 'AutonomousArmour', 'Artillery', 'Cavalry', 'Tank', 'Settler', 'Scout', 'FieldCannon', 'Infantry'] as const satisfies readonly UnitKind[];
/** What the player of this save, Switzerland, has in each. A copied unit keeps another type's numbers, and a Musketman then "loses its bow". */
const NUMBERS = KINDS.map((kind) => {
  const { strength, ranged, range, moves, military } = unitStatsFor('Switzerland', kind);
  return { kind, strength, ranged, range, military, max_moves: moves, moves_left: moves };
});

needsTheMap();
test.use({ channel: 'chromium', launchOptions: { args: MAP_ARGS } });

for (const size of SIZES) test.describe(`the Empire view's Army ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(180_000);

  test('a stranded Scout opens from Army with only the moves that lead out', async ({ page }) => {
    const { fixture, scout } = hallFixture('rival');
    await openGame(page, coreFixture(fixture), { turn: 12, url: '/?client=wasm&empirezoom=1', storage: { 'legatum.map-view.v1': '3d' } });
    await toEmpire(page);
    // The save selects its only idle unit. Open its card from the Army row instead.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await beginMedievalAge(page);
    await page.getByRole('button', { name: 'Empire', exact: true }).click();
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(1);
    await page.locator('.ep-nav').getByRole('button', { name: 'Army' }).click();
    await page.locator('[data-type="land-Scout"]').click();
    const row = page.locator(`[data-testid="empire-unit"][data-unit="${scout}"]`);
    const why = 'At Peace, leave the Mongols’ land.';
    await expect(row).toContainText(why);
    await expect(row).toContainText(/near Sarai/i);
    await expect(row).toContainText('Walks out automatically');
    await expect(row).not.toContainText(/Sleep|Skip|Fortify/);
    await expect(page.locator('.ea-rest')).toContainText('1 must leave closed land.');
    await expect(page.locator('.ea-do')).toHaveCount(0);
    await expect(page.locator('.unit-panel')).toHaveCount(0);
    await shot(page, size, 'empire-withdrawal');
    await row.click();
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(0);
    await page.getByTestId('leave-land').hover();
    await expect(page.getByTestId('leave-land')).toHaveText(why);
    const card = page.locator('.unit-panel');
    await expect(card.getByRole('button', { name: /Sleep|Skip|Fortify|Explore|Heal/ })).toHaveCount(0);
    await expect(card.getByRole('button', { name: 'Move', exact: true })).toBeVisible();
    await shot(page, size, 'empire-withdrawal-route');
  });

  test('what waits, 12 types, a whole type upgraded and undone, every column, and a unit on the close map', async ({ page }) => {
    await openEmpire(page, 'p892-race-panel-t203', 203);
    // The engine has never heard of the units added below, and would refuse their orders. Another client starts the panel afresh, so this comes first.
    const tab = (name: string) => page.locator('.ep-nav').getByRole('button', { name });
    await tab('Cities').click();
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState();
      store.setState({ client: Object.assign(Object.create(s.client!), { validate: () => [] }) } as never);
    });
    await expect(tab('Overview')).toHaveAttribute('aria-current', 'page');
    await tab('Army').click();
    const types = page.getByTestId('empire-type'), panel = page.locator('.ep-body');
    await expect(types.first()).toBeVisible();
    await shot(page, size, 'empire-army');

    // `changeView` sends its function as text, so the numbers go to the page first.
    await page.evaluate((numbers) => { (window as unknown as { armyNumbers: typeof numbers }).armyNumbers = numbers; }, NUMBERS);
    await changeView(page, (v) => {
      const like = v.units.find((u) => u.owner === v.me && u.military)!, cities = v.cities.filter((c) => c.owner === v.me);
      v.units = v.units.filter((u) => u.owner !== v.me);
      // Each on a tile of its own, and never on a rival's.
      const taken = new Set(v.units.map((u) => `${u.pos.q},${u.pos.r}`));
      const free = v.tiles.flatMap((t, i) => {
        const r = Math.floor(i / v.width), pos = { q: i % v.width - Math.floor(r / 2), r };
        return t.owner === v.me && !['Ocean', 'Coast', 'Mountain'].includes(t.terrain as string) && !taken.has(`${pos.q},${pos.r}`) ? [pos] : [];
      });
      (window as unknown as { armyNumbers: typeof NUMBERS }).armyNumbers.forEach((numbers, k) => {
        for (let i = 0; i < 5; i++) v.units.push({ ...structuredClone(like), id: 9000 + k * 10 + i, ...numbers, pos: free[k * 5 + i] ?? cities[i % cities.length]!.pos, hp: 100 - ((k * 7 + i * 13) % 60), level: i,
          standing_order: 'Sleep', needs_orders: false, promotion_choices: null, upgrade_to: k ? null : 'Rifleman', upgrade_steps: k ? [] : ['Rifleman'], upgrade_cost: k ? null : 85,
          upgrade_breakdown: k ? null : { total: 85, parts: [['Base upgrade Gold', 85]] }, upgrade_supply_needs: k ? [] : [{ kind: 'Munitions', amount: 10 }], upgrade_supply_blocker: null, upgrade_held_back: null });
      });
      v.research.known.push('Rifling', 'ReplaceableParts');
      const stock = v.stockpiles!;
      stock.splice(0, stock.length, ...stock.filter((p) => p.kind !== 'Munitions'), { ...stock[0]!, kind: 'Munitions', revealed: true, held: 25, set_aside: 0, set_aside_by: [], income: { total: 0, parts: [] }, coming: [0], deposits: [] });
    });
    await expect(types).toHaveCount(12);
    expect(await panel.evaluate((b) => b.scrollWidth - b.clientWidth)).toBe(0);
    await expect(panel).not.toContainText('Loses its bow');
    await shot(page, size, 'empire-army-12-types');
    await page.getByRole('button', { name: 'Upgrade 2 of 5' }).click();
    await page.mouse.move(300, size.height - 4);
    await expect(page.locator('.ea-up.done')).toContainText('Upgrading 2');
    await shot(page, size, 'empire-army-upgraded');
    await page.locator('.ea-up.done').getByRole('button', { name: 'Undo' }).click();
    await expect(page.locator('.ea-up.done')).toHaveCount(0);

    await page.getByRole('button', { name: 'All columns' }).click();
    await expect.poll(async () => (await page.locator('.empire-panel').boundingBox())!.width).toBe(560);
    await types.first().click();
    await expect(page.getByTestId('empire-unit')).toHaveCount(5);
    expect(await panel.evaluate((b) => b.scrollWidth - b.clientWidth)).toBe(0);
    await shot(page, size, 'empire-army-all-columns');
    await page.getByTestId('empire-unit').first().click();
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(0);
  });

  test('twenty late-game units: rest each type except those near an enemy or in closed land', async ({ page }) => {
    await openMap(page, 'sim-9233-race-t276', 276, raceSave(276, 0));
    // The save opens on its Settler, and the lens bar of a Settler covers the Empire button at 1000x600.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await showEmpire(page);
    await page.locator('.ep-nav').getByRole('button', { name: 'Army' }).click();
    // The save's own units, so the engine checks every order the buttons give.
    await changeView(page, (v) => {
      for (const u of v.units) if (u.owner === v.me) Object.assign(u, { standing_order: null, needs_orders: true, goto: null, automation: null });
    });
    const state = () => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return { orders: s.orders[s.seat]!.length, errors: s.errors[s.seat]! }; });
    const buttons = page.locator('.ea-do'), undo = page.locator('.ea-undo');
    await expect(buttons.first()).toBeVisible();
    await shot(page, size, 'empire-army-20-wait');
    // Whole types on the screen, with all their lines (#5128).
    const fit = () => page.evaluate(() => { const top = document.querySelector('.ea-table thead th')!.getBoundingClientRect().bottom - 1, end = document.querySelector('.ep-body')!.getBoundingClientRect().bottom + 1; return [...document.querySelectorAll('.ea-table tbody')].map((t) => t.getBoundingClientRect()).filter((r) => r.top >= top && r.bottom <= end).length; });
    expect(await fit()).toBeGreaterThanOrEqual(7);
    const clicks = await buttons.count();
    for (let left = clicks - 1; left >= 0; left--) { await buttons.first().click(); await expect(buttons).toHaveCount(left); }
    const { orders, errors } = await state();
    expect(errors).toEqual([]);
    const lines = await page.locator('.ea-rest p').allTextContents();
    const count = (pattern: RegExp) => lines.reduce((n, t) => n + Number(pattern.exec(t)?.[1] ?? 0), 0);
    const near = count(/(\d+) (?:left )?near an enemy/), leaving = count(/(\d+) must leave closed land/);
    const blocked = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
      return v.units.filter((u) => u.owner === v.me && u.exit_path?.length === 0).length;
    });
    expect({ near, leaving, blocked }).toEqual({ near: 8, leaving: 5, blocked: 1 });
    expect(orders + near + leaving + blocked).toBe(20);
    await page.mouse.move(300, size.height - 4);
    await shot(page, size, 'empire-army-20-rest');
    expect(await fit()).toBeGreaterThanOrEqual(7);
    expect(await page.locator('.ep-body').evaluate((b) => b.scrollWidth - b.clientWidth)).toBe(0);
    for (let left = clicks - 1; left >= 0; left--) { await undo.first().click(); await expect(undo).toHaveCount(left); }
    expect((await state()).orders).toBe(0);
  });
});
