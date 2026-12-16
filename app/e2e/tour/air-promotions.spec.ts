// Air promotions and nose-art names (rules 146): an aircraft's promotion opens the same popup as a land veteran's,
// its card shows the picker, perks and battle record, and its third perk earns a name in the naming ceremony.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { siegeFixture } from '../../src/test/siegeFixture';
import { endPlanning } from '../turnActions';
import { SIZES, shot, type GameWindow, type Size } from './helpers';

const PHONE = { name: '390x844', width: 390, height: 844 } as const;

type Plane = { id: number; kind: string; xp: number; promotions?: string[]; record?: Record<string, unknown>; name?: string };

/** Waypost Seven (the siege fixture, an enemy army three tiles out) with `planes` in its hangar. */
async function start(page: Page, planes: Plane[]) {
  const setup = siegeFixture({ approach: true });
  setup.fixture.players[0].techs.push('Flight', 'AirPower');
  const aircraft = JSON.stringify(planes.map((p) => ({ city: setup.own, hp: 100, ...p })));
  // The save holds u64 bitsets that JSON.parse would round, so the hangar is added as text.
  const save = coreFixture(setup.fixture).replace(/"next_unit_id":\d+/, '"next_unit_id":910');
  const game = save.replace(/^\{/, `{"aircraft":${aircraft},`);
  await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
  await page.addInitScript((g) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({
      format: 'legatum-save', version: 1, client: 'wasm', turn: 2, names: ['Ada'], savedAt: new Date().toISOString(), game: g,
    }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, game);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('2');
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  return setup;
}

const store = (page: Page) => page.evaluate(() => { const st = (window as unknown as GameWindow).legatum.getState(); return { orders: st.orders[st.seat], view: st.views![st.seat] }; });

for (const size of [...SIZES, PHONE]) test.describe(`air promotions ${size.name}`, () => {
  const phone = size.name === PHONE.name;
  test.use(phone
    ? { viewport: { width: size.width, height: size.height }, hasTouch: true, isMobile: true, promotions: 'show' }
    : { viewport: { width: size.width, height: size.height }, promotions: 'show' });

  test('a Bomber takes its first air perk', async ({ page }) => {
    await start(page, [{ id: 900, kind: 'Bomber', xp: 20 }]);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));
    const modal = page.getByTestId('promotion-modal');
    await expect(modal).toBeVisible();
    await expect(modal).toContainText('Air Promotion');
    await expect(modal).toContainText('this aircraft still flies this turn');
    await expect(page.getByTestId('promo-modal-choice-Dogfighter')).toContainText('+15% in interceptions');
    await page.mouse.move(20, 25);
    await shot(page, size as unknown as Size, '01-air-popup');
    await page.getByTestId('promo-modal-choice-DiveBomber').click();
    await expect(modal).toHaveCount(0);
    const { orders } = await store(page);
    expect(orders).toContainEqual({ type: 'PromoteUnit', unit: 900, perk: 'DiveBomber' });
    // The popup selected the aircraft: its card shows the queued perk on the picker.
    const card = page.getByTestId('air-wing');
    await expect(card).toBeVisible();
    await expect(card.getByTestId('veteran-promotion-picker')).toContainText('Air promotion');
    await page.mouse.move(20, 25);
    await shot(page, size as unknown as Size, '02-air-card-picker');
    // The strike picker's forecast already includes the queued Dive Bomber perk.
    await card.getByRole('button', { name: /^Strike/ }).first().click();
    await page.waitForTimeout(400);
    await shot(page, size as unknown as Size, '03-strike-targets');
  });

  test('a veteran plane earns its name', async ({ page }) => {
    const setup = await start(page, [{
      id: 900, kind: 'Fighter', xp: 95, promotions: ['Dogfighter', 'GroundCrew'],
      record: { battles: 7, kills: 3 },
    }]);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));
    const modal = page.getByTestId('promotion-modal');
    await expect(modal).toBeVisible();
    await expect(page.getByTestId('promo-modal-name')).toContainText('gives the aircraft its name');
    await page.mouse.move(20, 25);
    await shot(page, size as unknown as Size, '04-third-air-perk');
    await page.getByTestId('promo-modal-choice-Ace').click();
    if (phone) {
      // The promoted unit's tray stands in the turn dock's place: × brings the dock, and This Turn, back.
      await page.locator('.left-dock .phone-sheet-close').click();
      await page.getByRole('button', { name: 'This Turn', exact: true }).click();
      await page.getByTestId('phone-end-anyway').click();
      const dialog = page.getByRole('dialog', { name: 'End turn with decisions pending?' });
      if (await dialog.isVisible().catch(() => false)) await dialog.getByRole('button', { name: 'End turn anyway', exact: true }).click();
    } else await endPlanning(page);
    await expect.poll(async () => {
      const d = page.getByRole('dialog', { name: 'End turn with decisions pending?' });
      if (await d.isVisible().catch(() => false)) await d.getByRole('button', { name: 'End turn anyway', exact: true }).click();
      return page.getByTestId('turn-number').textContent();
    }, { timeout: 30_000 }).toBe('3');
    const ceremony = page.getByTestId('naming-ceremony');
    await expect(ceremony).toBeVisible({ timeout: 15_000 });
    await expect(ceremony).toContainText('A name earned in the air');
    await expect(page.getByTestId('naming-record')).not.toContainText('Cities taken');
    const { view } = await store(page);
    const name = view.aircraft?.find((a) => a.id === 900)?.name;
    expect(name).toBeTruthy();
    await expect(page.getByTestId('naming-name')).toHaveText(name!);
    await page.waitForTimeout(900);
    await shot(page, size as unknown as Size, '05-air-naming-ceremony');
    await page.getByTestId('naming-continue').click();
    await expect(ceremony).toHaveCount(0);
    const card = page.getByTestId('air-wing');
    await expect(card).toBeVisible();
    await expect(card.getByTestId('unit-veteran-name')).toHaveText(name!);
    await expect(card.getByTestId('air-veteran-perks')).toContainText('Ace');
    await page.waitForTimeout(500);
    await page.mouse.move(20, 25);
    await shot(page, size as unknown as Size, '06-named-air-card');
    void setup;
  });
});
