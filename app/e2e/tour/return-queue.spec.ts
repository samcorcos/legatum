// The Return queue sweeps the map (user, 2026-12-16): two Bombers in one city come back to back, and a Bomber's
// strike moves the selection on by itself, opening the second Bomber as Return would (strike picker up), while the map
// keeps each strike as a line and a reticle. Shots: the turn start, the first Bomber, and after each strike.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { siegeFixture } from '../../src/test/siegeFixture';
import { SIZES, loadFixture, shot, type GameWindow } from './helpers';

type Sel = { kind?: string; id?: number; at?: unknown; air?: number | null; what?: string | null };
const sel = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState(); const v = s.views![s.seat];
  const id = s.selection && 'id' in s.selection ? (s.selection as { id: number }).id : undefined;
  const u = v.units.find((x) => x.id === id); const a = v.aircraft?.find((x) => x.id === id);
  return { kind: s.selection?.kind, id, at: u?.pos ?? (a ? v.cities.find((c) => c.id === a.city)?.pos : undefined), air: s.air.plane, what: s.air.what } as Sel;
});

const strikes = (page: Page) => page.evaluate(() => (window as unknown as { legatumMap: { airOrders: { lines: { air: string }[] } } }).legatumMap.airOrders.lines.filter((l) => l.air === 'strike').length);

async function refuseOffer(page: Page) {
  const talks = page.getByTestId('peace-talks');
  if (!await talks.isVisible()) {
    const cta = page.locator('.seatbar .cta').first();
    if (!(await cta.innerText()).includes('Respond to offer')) return false;
    await cta.click();
  }
  await talks.getByRole('button', { name: 'Refuse, fight on' }).or(page.getByRole('button', { name: /^Decline/ })).first().click();
  await expect(talks).toHaveCount(0);
  await page.keyboard.press('Escape');
  return true;
}

async function strikeFirstTarget(page: Page) {
  const target = await page.evaluate(() => {
    const map = (window as unknown as GameWindow & { legatumMap: { air: { candidates: { q: number; r: number }[] } | null } }).legatumMap;
    const box = document.querySelector<HTMLCanvasElement>('[data-game-map]')!.getBoundingClientRect();
    const h = map.air?.candidates.find((c) => { const p = map.toScreen(c); return document.elementFromPoint(p.x + box.left, p.y + box.top)?.matches('canvas[data-game-map]'); });
    if (!h) return null;
    const p = map.toScreen(h); return { x: Math.round(p.x + box.left), y: Math.round(p.y + box.top) };
  });
  expect(target).not.toBeNull();
  await page.mouse.click(target!.x, target!.y);
}

for (const size of SIZES) test.describe(`return queue ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test('sweeps the map and moves on after a strike', async ({ page }) => {
    const setup = siegeFixture({ approach: true });
    const save = coreFixture(setup.fixture).replace(/"next_unit_id":\d+/, '"next_unit_id":902');
    const aircraft = JSON.stringify([{ id: 900, kind: 'Bomber', city: setup.own, hp: 100 }, { id: 901, kind: 'Bomber', city: setup.own, hp: 100 }]);
    await loadFixture(page, save.replace(/^\{/, `{"aircraft":${aircraft},`), setup.fixture.turn);
    await page.keyboard.press('Escape');
    await refuseOffer(page);
    await page.mouse.move(1, 330);
    await shot(page, size, 'turn-start');
    for (let i = 0; i < 8 && (await sel(page)).kind !== 'air'; i++) {
      if (!await refuseOffer(page)) await page.keyboard.press('Enter');
      await page.waitForTimeout(200);
    }
    expect((await sel(page)).kind).toBe('air');
    const first = (await sel(page)).id!;
    await page.mouse.move(1, 330);
    await shot(page, size, 'first-bomber');
    await strikeFirstTarget(page);
    await page.waitForTimeout(500);
    const second = await sel(page);
    await page.mouse.move(1, 330);
    await shot(page, size, 'after-first-strike');
    // The other Bomber in the same city, back to back, opened with its strike picker; the first strike stays on the map.
    expect(second.kind).toBe('air');
    expect(second.id).not.toBe(first);
    expect(second.at).toEqual(await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat].cities.find((c) => c.owner === s.views![s.seat].me)!.pos; }));
    expect(second.what).toBe('strike');
    expect(await strikes(page)).toBe(1);
    await strikeFirstTarget(page);
    await page.waitForTimeout(500);
    await page.mouse.move(1, 330);
    await shot(page, size, 'after-second-strike');
    // Both strikes answered: the queue has moved on to a land unit, and both strikes are on the map.
    expect((await sel(page)).kind).toBe('unit');
    expect(await strikes(page)).toBe(2);
  });
});
