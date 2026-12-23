// Two Bombers and a city with an Air Defence (#2519): it stops one strike a turn, the lowest aircraft id's. Every
// surface says which strike that is and why the other lands, and a stopped strike shows the strengths of the fight it
// loses. Desktop: target row, hover card, ordered card. Phone: strip, Why?, hangar rows.
import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { refreshVision } from '../../src/test/fixtureEngine';
import { siegeFixture } from '../../src/test/siegeFixture';
import type { GameWindow } from './helpers';

const out = fileURLToPath(new URL('../../test-results/air-defence-strikes/', import.meta.url));
const SPENT = 'Air Defence stops your other strike';

/** Waypost Seven with two Bombers, and a rival city in reach with an Air Defence. */
async function start(page: Page, kind = 'Bomber'): Promise<number> {
  const setup = siegeFixture({ approach: true });
  const f = setup.fixture;
  f.players[0].techs.push('Flight', 'AirPower', 'JetEngines');
  const foe = f.cities.find((c) => c.id === setup.walled)!;
  foe.buildings.push('AirDefence' as (typeof foe.buildings)[number]);
  refreshVision(f);
  const aircraft = JSON.stringify([900, 901].map((id) => ({ id, kind, city: setup.own, hp: 100 })));
  // The save holds u64 bitsets that JSON.parse would round, so the hangar is added as text.
  const game = coreFixture(f).replace(/"next_unit_id":\d+/, '"next_unit_id":910').replace(/^\{/, `{"aircraft":${aircraft},`);
  await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
  await page.addInitScript((g) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 2, names: ['Ada'], savedAt: new Date().toISOString(), game: g }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, game);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; })).toBe(2);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));
  return foe.id;
}

const select = (page: Page, id: number) => page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'air', id }, true), id);
/** Aim `plane` at the city, as a tap on it does. */
const aim = (page: Page, plane: number, city: number) => page.evaluate(({ plane, city }) => {
  const s = (window as unknown as GameWindow).legatum.getState();
  const at = s.views![s.seat].cities.find((c) => c.id === city)!.pos;
  s.set({ air: { plane, what: 'strike', hover: at } });
  s.jumpTo(at);
}, { plane, city });
const strike = (page: Page, plane: number, city: number) => page.evaluate(({ plane, city }) => {
  const s = (window as unknown as GameWindow).legatum.getState();
  const target = s.views![s.seat].cities.find((c) => c.id === city)!.pos;
  s.editOrders((o) => [...o, { type: 'AirStrike', plane, target }]);
}, { plane, city });
/** Hand Bomber 900 to someone else, as a teammate's older aircraft in reach: their orders never show (#2539). */
const giveAway = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState();
  const views = s.views!.map((v, i) => i !== s.seat ? v : { ...v, aircraft: v.aircraft!.map((a) => a.id === 900 ? { ...a, owner: v.me + 1 } : a) });
  s.set({ views });
});
async function snap(page: Page, name: string) {
  await mkdir(out, { recursive: true });
  await page.waitForTimeout(600);
  await page.screenshot({ path: `${out}${page.viewportSize()!.width}-${name}.png`, animations: 'disabled' });
}

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`${size.width}x${size.height}`, () => {
  test.use({ viewport: size });
  test('the target row, the hover card and the ordered card agree on which strike is stopped', async ({ page }) => {
    const city = await start(page);
    const name = await page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat].cities.find((c) => c.id === id)!.name; }, city);
    const card = page.getByTestId('air-wing');
    const row = card.locator('.air-target', { hasText: name });
    const hover = async (plane: number) => {
      await select(page, plane);
      await card.getByRole('button', { name: /^Strike/ }).click();
      await row.scrollIntoViewIfNeeded();
      const toCity = await page.evaluate((id) => {
        const w = window as unknown as GameWindow, s = w.legatum.getState();
        const at = s.views![s.seat].cities.find((c) => c.id === id)!.pos;
        s.jumpTo(at);
        return at;
      }, city);
      await page.waitForTimeout(800);
      const p = await page.evaluate((h) => { const b = document.querySelector('[data-game-map]')!.getBoundingClientRect(), q = (window as unknown as GameWindow).legatumMap.toScreen(h); return { x: q.x + b.left, y: q.y + b.top }; }, toCity);
      await page.mouse.move(p.x + 3, p.y + 3);
      await page.mouse.move(p.x, p.y);
      await expect(page.locator('.forecast')).toBeVisible();
    };

    await strike(page, 901, city);
    await hover(900);
    await expect(row).toContainText(/Air Defence stops it: your Bomber (is destroyed|loses \d+ health) · your strength \d+ against \d+/);
    // The hover card leaves the aircraft's card, with its Strike button and target list, in view (#2532).
    const [aim, own] = await Promise.all([page.locator('.forecast').boundingBox(), card.boundingBox()]);
    expect(aim!.x).toBeGreaterThanOrEqual(own!.x + own!.width);
    // The whole result is on the row, never cut.
    expect(await row.locator('.air-forecast').evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
    const said = (await row.innerText()).match(/your strength (\d+) against (\d+)/)!;
    await expect(page.locator('.forecast .fside-str')).toHaveText([`${said[1]}Strength`, `Air Defence${said[2]}`]);
    await snap(page, '1-stopped');

    await strike(page, 900, city);
    await select(page, 900);
    await expect(card.locator('.up-status')).toHaveText('Striking this turn · Air Defence stops the strike');
    await select(page, 901);
    await expect(card.locator('.up-status')).toHaveText(`Striking this turn · ${SPENT}`);
    await snap(page, '2-ordered');

    await card.getByRole('button', { name: 'Cancel order' }).click();
    await hover(901);
    await expect(page.getByTestId('forecast-air-defence')).toHaveText(`${SPENT}, not this one.`);
    await snap(page, '3-lands');

    await giveAway(page);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().editOrders(() => []));
    await hover(901);
    // Both outcomes in the list too, as on the card (#2539).
    await expect(row).toContainText(/Air Defence may stop it: your Bomber (is destroyed|loses \d+ health) \(your strength \d+ against \d+\)\. If not: (−\d+|Drops|Destroys|No damage)/);
    await expect(page.locator('.forecast')).toContainText(/If Air Defence stops (it|the strike),.*If not, /);
    await expect(page.locator('.forecast details')).toHaveCount(0);
    expect(await row.locator('.air-forecast').evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
    await snap(page, '4-may');
  });
});

for (const size of [{ width: 320, height: 568 }, { width: 390, height: 664 }]) test.describe(`phone ${size.width}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true });
  // A Jet Fighter's own status line is the longest there is, so its rows show whether the answer still fits.
  for (const kind of ['Bomber', 'JetFighter']) test(`the strip, Why? and the hangar rows agree on which strike is stopped (${kind})`, async ({ page }) => {
    const city = await start(page, kind);
    const strip = page.getByTestId('air-strike-strip');
    const rows = page.getByTestId('air-tray');
    await strike(page, 901, city);
    await select(page, 900);
    await aim(page, 900, city);
    await expect(strip).toContainText('Air Defence stops the strike');
    await snap(page, `${kind}-1-stopped`);
    await strip.getByRole('button', { name: /^Why/ }).tap();
    await expect(page.getByTestId('forecast-why')).toContainText('Air Defence strength');
    await snap(page, `${kind}-2-stopped-why`);
    await page.getByTestId('forecast-why-close').tap();

    await aim(page, 901, city);
    await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); s.set({ air: { plane: null, what: null, hover: null } }); });
    await strike(page, 900, city);
    await select(page, 901);
    await expect(rows.getByTestId('air-row-900')).toContainText('Air Defence stops the strike');
    await expect(rows.getByTestId('air-row-901')).toContainText(SPENT);
    expect(await rows.locator('.m-plane small').evaluateAll((els) => els.every((el) => el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1))).toBe(true);
    // The first row, beside the ×, says the aircraft and its city whole (#2539).
    expect(await rows.locator('.m-plane .m-row-line').evaluateAll((els) => els.every((el) => el.scrollWidth <= el.clientWidth + 1))).toBe(true);
    // Bad news reads as bad: only the stopped strike is red.
    const colour = (id: number) => rows.getByTestId(`air-row-${id}`).locator('small').evaluate((el) => getComputedStyle(el).color);
    expect(await colour(900)).not.toBe(await colour(901));
    await snap(page, `${kind}-3-ordered`);

    await rows.locator('.m-orb', { hasText: 'Cancel order' }).tap();
    await aim(page, 901, city);
    await expect(strip).toContainText(`${SPENT}, not this one.`);
    await snap(page, `${kind}-4-lands`);
    await strip.getByRole('button', { name: /^Why/ }).tap();
    await expect(page.getByTestId('why-note-air-defence')).toHaveText(`${SPENT}, not this one.`);
    await page.getByTestId('forecast-why-close').tap();

    await giveAway(page);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().editOrders(() => []));
    await aim(page, 901, city);
    await expect(strip).toContainText(/If Air Defence stops (it|the strike),.*If not, /);
    expect(await strip.evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
    await snap(page, `${kind}-5-may`);
    await strip.getByRole('button', { name: /^Why/ }).tap();
    await expect(page.getByTestId('why-note-air-defence')).toHaveText("A teammate's strike may meet the Air Defence first.");
    await snap(page, `${kind}-6-may-why`);
  });
});
