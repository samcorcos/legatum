// Campaigns: three units ordered at one enemy city bring the offer; launching hands them to the
// generals (army card, This Turn row, map arrow), and the planner orders them at End turn.
// Runs the real engine (WASM) on an injected save.
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { wallsFixture } from '../src/test/wallsFixture';
import { refreshVision, spawnUnit } from '../src/test/fixtureEngine';
import { fromOffset } from '../src/hex';

type GameWindow = Window & { legatum: typeof useGame };

async function start(page: Page, size: { width: number; height: number }) {
  const setup = wallsFixture();
  const horses = [[5, 6], [6, 6], [5, 7]].map(([c, r]) => spawnUnit(setup.fixture, 0, 'Horseman', fromOffset(c!, r!), false).id);
  refreshVision(setup.fixture);
  setup.fixture.turn = 2;
  const game = coreFixture(setup.fixture);
  await page.addInitScript(({ game }) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 2, names: ['Ada'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, { game });
  await page.setViewportSize(size);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('2');
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));
  return { horses, city: setup.open };
}

const orderAt = (page: Page, units: number[], city: number) => page.evaluate(({ units, city }) => {
  const s = (window as unknown as GameWindow).legatum.getState();
  const to = s.views![s.seat]!.cities.find((c) => c.id === city)!.pos;
  s.editOrders((orders) => [...orders.filter((o) => !('unit' in o && units.includes(o.unit))), ...units.map((unit) => ({ type: 'MoveUnit' as const, unit, to }))]);
}, { units, city });

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`campaign: offer, army card, map arrow and planned orders at ${size.width}x${size.height}`, async ({ page }, info) => {
    const { horses, city } = await start(page, size);
    const shot = (name: string) => page.screenshot({ path: info.outputPath(`${size.width}x${size.height}-${name}.png`) });
    await orderAt(page, horses.slice(0, 2), city);
    await expect(page.getByTestId('campaign-launch')).toHaveCount(0);
    await orderAt(page, horses, city);
    const launch = page.getByTestId('campaign-launch');
    await expect(launch).toBeVisible();
    await expect(launch.getByRole('heading')).toHaveText(/^Take .+\?$/);
    await expect(launch).toContainText('3 Horsemen');
    await shot('1-offer');
    await launch.getByRole('button', { name: 'Launch campaign' }).click();
    await expect(launch).toHaveCount(0);
    const orders = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat]; });
    expect(orders).toEqual(horses.map((unit) => ({ type: 'SetCampaign', unit, city })));
    await expect(page.getByTestId('campaign-rows')).toContainText('Marching · 3 units');
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), horses[0]);
    const card = page.getByTestId('campaign-card');
    await expect(card).toBeVisible();
    await expect(card.getByRole('button', { name: 'Call off' })).toBeVisible();
    await expect(page.locator('.unit-panel .up-status')).toContainText('On campaign:');
    await shot('2-army-card');
    // End turn: the generals order every member, and the army moves.
    const before = await page.evaluate((ids) => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]!.units.filter((u) => ids.includes(u.id)).map((u) => u.pos); }, horses);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ selection: null }));
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().toggleReady());
    await expect(page.getByTestId('turn-number')).toHaveText('3');
    const after = await page.evaluate((ids) => { const s = (window as unknown as GameWindow).legatum.getState(); const v = s.views![s.seat]!; return { pos: v.units.filter((u) => ids.includes(u.id)).map((u) => u.pos), campaigns: v.campaigns }; }, horses);
    expect(after.pos).not.toEqual(before);
    expect(after.campaigns?.map((c) => c.city)).toEqual([city]);
    // A rival's peace offer may open first: leave it for later.
    const later = page.getByRole('button', { name: 'Decide later' });
    await later.waitFor({ timeout: 3000 }).then(() => later.click(), () => undefined);
    await expect(page.getByTestId('campaign-rows')).toBeVisible();
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), horses[1]);
    await expect(page.getByTestId('campaign-card')).toBeVisible();
    await shot('3-next-turn');
    // The dispatches, as the report would bring them, once the turn report is closed.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ reportOpen: false }));
    await page.evaluate(({ city, horses }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const v = s.views![s.seat]!;
      const name = v.cities.find((c) => c.id === city)!.name;
      s.set({ report: { ...(s.report ?? { turn: v.turn, lines: [[]], events: [[]] }), events: [[
        { type: 'CampaignStalled', owner: v.me, city, city_name: name },
        { type: 'CampaignEnded', owner: v.me, city, city_name: name, reason: 'Taken', turns: 6, lost: 1, army: horses.slice(1) },
      ]] } as never });
    }, { city, horses });
    await expect(page.getByTestId('campaign-stalled')).toBeVisible();
    await shot('4-stalled');
    await page.getByTestId('campaign-stalled').getByRole('button', { name: 'Keep the siege' }).click();
    await expect(page.getByTestId('campaign-fallen')).toContainText('has fallen');
    await shot('5-fallen');
  });
}
