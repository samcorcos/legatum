// Two Bombers and a city with an Air Defence (#2519): it stops one strike a turn, the lowest aircraft id's. Every
// surface says which strike that is and why the other lands, and a stopped strike shows the strengths of the fight it
// loses. Desktop: target row, hover card, ordered card. Phone: strip, Why?, hangar rows.
import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { openGame } from '../autosave';
import { endPlanning } from '../turnActions';
import { fromOffset, toOffset } from '../../src/hex';
import { coreFixture } from '../../src/test/coreFixture';
import { refreshVision } from '../../src/test/fixtureEngine';
import { siegeFixture } from '../../src/test/siegeFixture';
import { SIZES, loadFixture, shot, type GameWindow, type Size } from './helpers';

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
  await openGame(page, game, { turn: 2, waitTurn: false });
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

test.describe('air promotions, rebase anywhere, and return queue', () => {
  type Plane = { id: number; kind: string; xp: number; promotions?: string[]; record?: Record<string, unknown>; name?: string };

  async function startPlanes(page: Page, planes: Plane[]) {
    const setup = siegeFixture({ approach: true });
    setup.fixture.players[0].techs.push('Flight', 'AirPower');
    const aircraft = JSON.stringify(planes.map((p) => ({ city: setup.own, hp: 100, ...p })));
    const save = coreFixture(setup.fixture).replace(/"next_unit_id":\d+/, '"next_unit_id":910');
    const game = save.replace(/^\{/, `{"aircraft":${aircraft},`);
    await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
    await openGame(page, game, { turn: 2 });
    return setup;
  }

  const store = (page: Page) => page.evaluate(() => { const st = (window as unknown as GameWindow).legatum.getState(); return { orders: st.orders[st.seat], view: st.views![st.seat] }; });

  for (const size of SIZES) test.describe(`air promotions ${size.name}`, () => {
    test.use({ viewport: { width: size.width, height: size.height }, promotions: 'show' });

    test('a Bomber takes its first air perk', async ({ page }) => {
      await startPlanes(page, [{ id: 900, kind: 'Bomber', xp: 20 }]);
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
      const card = page.getByTestId('air-wing');
      await expect(card).toBeVisible();
      await expect(card.getByTestId('veteran-promotion-picker')).toContainText('Air promotion');
      await page.mouse.move(20, 25);
      await shot(page, size as unknown as Size, '02-air-card-picker');
      await card.getByRole('button', { name: /^Strike/ }).first().click();
      await page.waitForTimeout(400);
      await shot(page, size as unknown as Size, '03-strike-targets');
    });

    test('a veteran plane earns its name', async ({ page }) => {
      await startPlanes(page, [{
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
      await endPlanning(page);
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
    });
  });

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
      if (!(await cta.innerText()).includes('Answer offer')) return false;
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

  for (const size of SIZES) test.describe(`rebase and return queue ${size.name}`, () => {
    test.use({ viewport: { width: size.width, height: size.height } });

    test('the Rebase picker lists a near and a far city', async ({ page }) => {
      const setup = siegeFixture({ approach: true });
      const own = setup.fixture.cities.find((c) => c.id === setup.own)!;
      const [col, row] = toOffset(own.pos);
      const width = setup.fixture.width;
      for (const { name, dq } of [{ name: 'Emain Macha', dq: 2 }, { name: 'Alesia', dq: 14 }]) {
        const c = col + dq < width - 1 ? col + dq : Math.max(1, col - dq);
        setup.fixture.cities.push({ ...own, id: setup.fixture.nextCityId++, name, pos: fromOffset(c, row) });
      }
      const aircraft = JSON.stringify([{ id: 900, kind: 'Bomber', city: setup.own, hp: 100 }, { id: 901, kind: 'Fighter', city: setup.own, hp: 100 }]);
      const game = coreFixture(setup.fixture).replace(/"next_unit_id":\d+/, '"next_unit_id":902').replace(/^\{/, `{"aircraft":${aircraft},`);
      await openGame(page, game, { turn: 2 });
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'air', id }, true), 901);
      await expect(page.getByTestId('air-wing')).toBeVisible();
      await page.mouse.move(5, size.height / 2);
      await shot(page, size, '01-air-wing-card-with-far-city');
      await page.getByTestId('air-wing').getByRole('button', { name: /Rebase/ }).click();
      await expect(page.getByTestId('air-wing').locator('.air-targets')).toBeVisible();
      await page.mouse.move(5, size.height / 2);
      for (const city of ['Emain Macha', 'Alesia']) {
        const targetRow = page.getByTestId('air-wing').locator('.air-target', { hasText: city });
        await expect(targetRow, `${city} is in view without scrolling the card`).toBeInViewport({ ratio: 1 });
        await expect(targetRow).toContainText('2 of 2 hangar slots free');
      }
      await shot(page, size, '02-rebase-picker-near-and-far');
      await page.getByTestId('air-wing').locator('.air-target', { hasText: 'Alesia' }).hover();
      await shot(page, size, '03-rebase-picker-far-hover');
      await page.getByTestId('air-wing').locator('.air-target', { hasText: 'Alesia' }).click();
      await page.mouse.move(5, size.height / 2);
      await shot(page, size, '04-rebase-far-ordered');
    });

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
      expect(second.kind).toBe('air');
      expect(second.id).not.toBe(first);
      expect(second.at).toEqual(await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat].cities.find((c) => c.owner === s.views![s.seat].me)!.pos; }));
      expect(second.what).toBe('strike');
      expect(await strikes(page)).toBe(1);
      await strikeFirstTarget(page);
      await page.waitForTimeout(500);
      await page.mouse.move(1, 330);
      await shot(page, size, 'after-second-strike');
      expect((await sel(page)).kind).toBe('unit');
      expect(await strikes(page)).toBe(2);
    });
  });
});
