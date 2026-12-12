// Campaigns: three units sent at one enemy city bring the offer; launching hands them to the
// planner (army card, This Turn row, map arrow), which orders them at End turn. Then the offer's
// rules, one scenario each: early game, Return, Not now, Stop offering, marching units, joining,
// a member in its own city, a manual order and Call off. Runs the real engine (WASM) on an injected save.
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { wallsFixture } from '../src/test/wallsFixture';
import { refreshVision, spawnUnit } from '../src/test/fixtureEngine';
import { fromOffset, neighbor } from '../src/hex';

type GameWindow = Window & { legatum: typeof useGame };

/** The game store, in the page (set by the init script). */
declare const S: () => ReturnType<typeof useGame['getState']>;

/** Three Horsemen west of the open enemy city, a fourth for later, and one in your own city. */
async function start(page: Page, size: { width: number; height: number }, turn = 100, arrange?: (f: ReturnType<typeof wallsFixture>, horses: number[]) => void) {
  const setup = wallsFixture();
  const horses = [[5, 6], [6, 6], [5, 7], [6, 7]].map(([c, r]) => spawnUnit(setup.fixture, 0, 'Horseman', fromOffset(c!, r!), false).id);
  const home = setup.fixture.cities.find((c) => c.id === setup.own)!;
  const keeper = spawnUnit(setup.fixture, 0, 'Horseman', home.pos, false).id;
  arrange?.(setup, horses);
  refreshVision(setup.fixture);
  setup.fixture.turn = turn;
  const game = coreFixture(setup.fixture);
  await page.addInitScript(({ game, turn }) => {
    if (!location.protocol.startsWith('http')) return;
    (window as unknown as { S: () => unknown }).S = () => (window as unknown as GameWindow).legatum.getState();
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn, names: ['Ada'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, { game, turn });
  // First-contact films come from the cinematics host; a stand-in that never answers keeps the test off the network.
  await page.route('https://cinematics.playlegatum.com/**', () => {});
  await page.setViewportSize(size);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText(String(turn));
  await page.evaluate(() => S().set({ techOpen: false }));
  return { horses: horses.slice(0, 3), spare: horses[3]!, keeper, city: setup.open };
}

const ordersNow = (page: Page) => page.evaluate(() => { const s = S(); return s.orders[s.seat] ?? []; });
const select = (page: Page, id: number) => page.evaluate((id) => S().select({ kind: 'unit', id }, true), id);
const endTurn = async (page: Page, turn: number) => {
  await page.evaluate(() => S().set({ selection: null }));
  await page.evaluate(() => S().toggleReady());
  await expect(page.getByTestId('turn-number')).toHaveText(String(turn));
  // A rival's peace offer may open after the turn: leave it for later.
  const talks = page.getByTestId('peace-talks');
  await talks.waitFor({ timeout: 5000 }).then(() => talks.getByRole('button', { name: 'Decide later' }).click(), () => undefined);
  await expect(talks).toHaveCount(0);
  await page.evaluate(() => S().set({ reportOpen: false }));
};
const unitsNow = (page: Page, ids: number[]) => page.evaluate((ids) => { const s = S(); return s.views![s.seat]!.units.filter((u) => ids.includes(u.id)).map((u) => ({ id: u.id, pos: u.pos, campaign: u.campaign ?? null })); }, ids);

const orderAt = (page: Page, units: number[], city: number) => page.evaluate(({ units, city }) => {
  const s = S();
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
    // Each unit Launch would send is named on its own row, with where it stands.
    await expect(launch.getByTestId('campaign-offer-unit').first()).toContainText('Horse');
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
    // The campaign gives a member its orders: its card offers none of its own (Leave campaign hands it back).
    await expect(page.locator('.unit-panel').getByRole('button', { name: /^(Move or attack|Fortify|Skip this turn)/ })).toHaveCount(0);
    await shot('2-army-card');
    // End turn: the generals order every member, and the army moves.
    const before = await page.evaluate((ids) => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]!.units.filter((u) => ids.includes(u.id)).map((u) => u.pos); }, horses);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ selection: null }));
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().toggleReady());
    await expect(page.getByTestId('turn-number')).toHaveText('101');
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
        { type: 'CampaignEnded', owner: v.me, city: v.cities.find((c) => c.id !== city)!.id, city_name: 'Second city', reason: 'Taken', turns: 3, lost: 0, army: [] },
      ]] } as never });
    }, { city, horses });
    const stalled = page.getByTestId('campaign-stalled');
    await expect(stalled).toContainText('give orders yourself');
    await expect(stalled.locator('.campaign-seal')).toBeVisible();
    await expect(stalled.getByRole('button', { name: 'Give orders myself' })).toBeVisible();
    // The dispatch's focused button owns Return: the turn's call to action steps back and drops its key chip.
    await expect(page.locator('.turn-action-dock .cta')).toHaveClass(/stepped/);
    await expect(page.locator('.turn-action-dock .cta .kbd')).toHaveCount(0);
    await settled(page);
    await shot('4-stalled');
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await page.evaluate(() => {
      document.addEventListener('animationstart', (event) => {
        if (event.animationName === 'campaign-stamp') document.body.dataset.stamps = String(Number(document.body.dataset.stamps ?? 0) + 1);
      });
    });
    await page.getByTestId('campaign-stalled').getByRole('button', { name: 'Keep attacking' }).click();
    const fallen = page.getByTestId('campaign-fallen');
    await expect(fallen).toContainText('has fallen');
    await expect(fallen.locator('.campaign-seal')).toBeVisible();
    await settled(page);
    const seal = fallen.locator('.campaign-seal');
    await expect(page.locator('body')).toHaveAttribute('data-stamps', '1');
    await shot('5-fallen');
    await fallen.getByRole('button', { name: 'Give orders myself' }).click();
    await expect(fallen).toContainText('Second city');
    await expect(page.locator('body')).toHaveAttribute('data-stamps', '2');
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await expect(seal).toHaveCSS('animation-name', 'none');
  });
}

const small = { width: 1000, height: 600 };
const launchCard = (page: Page) => page.getByTestId('campaign-launch');
/** Every fact on the offer shows without scrolling (overlay scrollbars would hide clipping in a screenshot). */
const fitsWhole = async (page: Page) => expect(await page.locator('.campaign-launch .campaign-body').evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(0);
const noCampaignOrders = async (page: Page) => expect((await ordersNow(page)).filter((o) => o.type === 'SetCampaign')).toEqual([]);

test('campaign offer: never early in the game; the unit card still offers one', async ({ page }) => {
  const { horses, city } = await start(page, small, 20);
  await orderAt(page, horses, city);
  await page.waitForTimeout(300);
  await expect(launchCard(page)).toHaveCount(0);
  await select(page, horses[0]!);
  await expect(page.getByRole('button', { name: /^Campaign on / })).toBeVisible();
  await endTurn(page, 21);
  expect((await unitsNow(page, horses)).every((u) => u.campaign === null)).toBe(true);
});

test('campaign offer: Return never launches it, and End turn leaves the units under your orders', async ({ page }, info) => {
  const { horses, city } = await start(page, small);
  await orderAt(page, horses, city);
  await expect(launchCard(page)).toBeVisible();
  // Nothing in the offer holds focus, so the key keeps its turn meaning.
  expect(await page.evaluate(() => !!document.activeElement?.closest('[data-testid="campaign-launch"]'))).toBe(false);
  await fitsWhole(page);
  await page.screenshot({ path: info.outputPath('offer-1000x600.png') });
  for (let i = 0; i < 4; i++) await page.keyboard.press('Enter');
  await noCampaignOrders(page);
  await endTurn(page, 101);
  expect((await unitsNow(page, horses)).every((u) => u.campaign === null)).toBe(true);
});

test('campaign offer: Not now holds it back until another unit is sent there', async ({ page }) => {
  const { horses, spare, city } = await start(page, small);
  await orderAt(page, horses, city);
  await launchCard(page).getByRole('button', { name: 'Not now' }).click();
  await expect(launchCard(page)).toHaveCount(0);
  await orderAt(page, horses, city);
  await page.waitForTimeout(300);
  await expect(launchCard(page)).toHaveCount(0);
  await orderAt(page, [spare], city);
  await expect(launchCard(page)).toContainText('Horseman');
  await noCampaignOrders(page);
});

test('campaign offer: Stop offering turns it off until Settings turns it back on', async ({ page }) => {
  const { horses, city } = await start(page, small);
  await orderAt(page, horses, city);
  await launchCard(page).getByRole('button', { name: 'Stop offering campaigns' }).click();
  await expect(launchCard(page)).toHaveCount(0);
  await noCampaignOrders(page);
  expect(await page.evaluate(() => localStorage.getItem('legatum.campaignOffers'))).toBe('false');
  await page.getByRole('button', { name: 'Menu', exact: true }).click();
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const box = page.getByRole('checkbox', { name: 'Offer campaigns' });
  await expect(box).not.toBeChecked();
  await box.check();
  await page.getByRole('button', { name: 'Close settings' }).click();
  await expect(launchCard(page)).toBeVisible();
});

test('campaign offer: a unit still marching on an earlier order counts', async ({ page }) => {
  const { horses, city } = await start(page, small, 100, (setup, ids) => {
    const target = setup.fixture.cities.find((c) => c.id === setup.open)!;
    setup.fixture.units.find((u) => u.id === ids[2])!.goto = { ...target.pos };
  });
  await orderAt(page, horses.slice(0, 2), city);
  await expect(launchCard(page)).toContainText('Horse');
});

test('campaign: joining, a member in its own city, a manual order and Call off', async ({ page }, info) => {
  const { horses, spare, keeper, city } = await start(page, small);
  await orderAt(page, horses, city);
  await launchCard(page).getByRole('button', { name: 'Launch campaign' }).click();
  // A unit not sent at the city is never offered the campaign on its card, and the members never come up for orders.
  await select(page, keeper);
  await expect(page.locator('.unit-panel')).toBeVisible();
  await expect(page.getByRole('button', { name: /^(Join campaign|Campaign on) / })).toHaveCount(0);
  for (let i = 0; i < 4; i++) {
    await page.evaluate(() => S().nextUnit());
    const sel = await page.evaluate(() => S().selection);
    expect(sel?.kind === 'unit' && horses.includes(sel.id)).toBe(false);
  }
  // More units sent at the same city: the offer asks to add them, never more than once for the same units.
  await orderAt(page, [spare, keeper], city);
  await expect(launchCard(page).getByRole('heading')).toHaveText('Join the campaign?');
  await fitsWhole(page);
  await page.screenshot({ path: info.outputPath('join-1000x600.png') });
  await launchCard(page).getByRole('button', { name: 'Add them to the campaign' }).click();
  await expect(page.getByTestId('campaign-rows')).toContainText('5 units');
  const before = await unitsNow(page, [keeper]);
  await endTurn(page, 101);
  const after = await unitsNow(page, [...horses, spare, keeper]);
  expect(after.every((u) => u.campaign === city)).toBe(true);
  // The Horseman that stood in its own city marched with the army.
  expect(after.find((u) => u.id === keeper)!.pos).not.toEqual(before[0]!.pos);
  // A manual order takes one member out; Call off ends it for the rest.
  await page.evaluate((unit) => S().editOrders((o) => [...o, { type: 'SleepUnit', unit }]), horses[0]!);
  await expect(page.getByTestId('campaign-rows')).toContainText('4 units');
  await select(page, horses[1]!);
  await page.getByTestId('campaign-card').getByRole('button', { name: 'Call off' }).click();
  await expect(page.getByTestId('campaign-rows')).toHaveCount(0);
  await expect(launchCard(page)).toHaveCount(0);
  await endTurn(page, 102);
  expect((await unitsNow(page, [...horses, spare, keeper])).every((u) => u.campaign === null)).toBe(true);
});

test('campaign: a real city fall ends it, brings the dispatch and clears the army card', async ({ page }, info) => {
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await page.addInitScript(() => localStorage.setItem('legatum.combat-fx', JSON.stringify({ enabled: false })));
  // Three Horsemen beside the open city at 1 HP, the nearby Spearman gone: the city buys
  // defenders, the army cuts them down (never a stall), and the city falls within a few turns.
  const { horses, city } = await start(page, small, 100, (setup, ids) => {
    const f = setup.fixture;
    const target = f.cities.find((c) => c.id === setup.open)!;
    target.hp = 1;
    f.units = f.units.filter((u) => u.id !== setup.nearOpen);
    ids.slice(0, 3).forEach((id, i) => { f.units.find((u) => u.id === id)!.pos = neighbor(target.pos, i + 2); });
  });
  await page.evaluate(({ horses, city }) => S().editOrders((o) => [...o, ...horses.map((unit) => ({ type: 'SetCampaign' as const, unit, city }))]), { horses, city });
  const fallen = page.getByTestId('campaign-fallen');
  for (let turn = 101; turn <= 105 && !(await fallen.isVisible()); turn++) {
    await endTurn(page, turn);
    await expect(page.getByTestId('campaign-stalled')).toHaveCount(0);
  }
  await expect(fallen).toContainText('has fallen');
  await expect(fallen.locator('.campaign-seal')).toHaveCSS('animation-name', 'none');
  const taken = await page.evaluate((city) => { const s = S(); const v = s.views![s.seat]!; return v.cities.find((c) => c.id === city)?.owner === v.me && !(v.campaigns ?? []).length; }, city);
  expect(taken).toBe(true);
  await page.screenshot({ path: info.outputPath('real-fall-1000x600.png') });
  const alive = (await unitsNow(page, horses)).map((u) => u.id);
  expect(alive.length).toBeGreaterThan(0);
  expect((await unitsNow(page, horses)).every((u) => u.campaign === null)).toBe(true);
  // The army card under the dispatch is gone: a former member's panel shows plain orders.
  await select(page, alive[0]!);
  await expect(page.getByTestId('campaign-card')).toHaveCount(0);
  await expect(page.locator('.unit-panel .up-status')).not.toContainText('On campaign');
  await expect(page.getByTestId('campaign-rows')).toHaveCount(0);
});

test('campaign offer: the longest card (walled city, defenders, mixed and hurt army) fits at 1000x600', async ({ page }, info) => {
  const army: number[] = [];
  let walled = -1;
  await start(page, small, 100, (setup) => {
    const f = setup.fixture;
    walled = setup.walled;
    f.cities.find((c) => c.id === setup.walled)!.wallsLevel = 2;
    for (const [kind, c, r] of [['Spearman', 9, 3], ['Archer', 10, 4]] as const) spawnUnit(f, 1, kind, fromOffset(c, r), false);
    for (const [kind, c, r] of [['Horseman', 6, 3], ['Spearman', 6, 4], ['Archer', 7, 3], ['Horseman', 5, 4], ['Spearman', 5, 3], ['Pikeman', 7, 4]] as const) army.push(spawnUnit(f, 0, kind, fromOffset(c, r), false).id);
    f.units.find((u) => u.id === army[1])!.hp = 60;
  });
  await orderAt(page, army, walled);
  await expect(launchCard(page)).toContainText('Walls level 2');
  await expect(launchCard(page)).toContainText(/60 health|1 hurt/);
  // Past three rows the rest are counted on one line.
  await expect(launchCard(page).getByTestId('campaign-offer-unit')).toHaveCount(2);
  await expect(launchCard(page)).toContainText('And ');
  await fitsWhole(page);
  await page.screenshot({ path: info.outputPath('worst-1000x600.png') });
});

/** A card's box (the offer, or a dispatch) and the target city's banner on screen, in viewport pixels. */
const offerAndBanner = (page: Page, city: number, testId = 'campaign-launch') => page.evaluate(({ city, testId }) => {
  const w = window as unknown as { legatumMap: { banners: { city: number; cover: { x: number; y: number; w: number; h: number } }[] } };
  const canvas = document.querySelector('[data-game-map]')!.getBoundingClientRect();
  const b = w.legatumMap.banners.find((x) => x.city === city)?.cover;
  const card = document.querySelector(`[data-testid="${testId}"]`)!.getBoundingClientRect();
  return { card: { l: card.left, r: card.right, t: card.top, b: card.bottom },
    banner: b ? { l: canvas.left + b.x, r: canvas.left + b.x + b.w, t: canvas.top + b.y, b: canvas.top + b.y + b.h } : null };
}, { city, testId });

/** Wait until the map's camera has stopped gliding. */
const settled = async (page: Page) => {
  const cam = () => page.evaluate(() => { const c = (window as unknown as { legatumMap: { camera: { x: number; y: number } } }).legatumMap.camera; return `${c.x},${c.y}`; });
  let last = '';
  await expect.poll(async () => { const now = await cam(); const same = now === last; last = now; return same; }, { intervals: [250] }).toBe(true);
};

/** The city's banner overlaps a side panel (unit card, This Turn, minimap). */
const bannerUnderPanel = (page: Page, city: number) => page.evaluate((city) => {
  const w = window as unknown as { legatumMap: { banners: { city: number; cover: { x: number; y: number; w: number; h: number } }[] } };
  const canvas = document.querySelector('[data-game-map]')!.getBoundingClientRect();
  const b = w.legatumMap.banners.find((x) => x.city === city)?.cover;
  if (!b) return false;
  const l = canvas.left + b.x, r = l + b.w, t = canvas.top + b.y, bt = t + b.h;
  return [...document.querySelectorAll('.game .unit-panel, .game .turn-details, .minimap')].map((e) => e.getBoundingClientRect())
    .some((p) => p.width > 0 && p.left < r && l < p.right && p.top < bt && t < p.bottom);
}, city);

/** Pan the map so the city stands at (x, y) in the map canvas. */
const putCityAt = (page: Page, city: number, x: number, y: number) => page.evaluate(({ city, x, y }) => {
  const w = window as unknown as { legatumMap: { toScreen(h: { q: number; r: number }): { x: number; y: number }; camera: { x: number; y: number; zoom: number }; redraw(): void } };
  const s = S();
  const pos = s.views![s.seat]!.cities.find((c) => c.id === city)!.pos;
  const at = w.legatumMap.toScreen(pos);
  w.legatumMap.camera.x += (at.x - x) / w.legatumMap.camera.zoom;
  w.legatumMap.camera.y += (at.y - y) / w.legatumMap.camera.zoom;
  w.legatumMap.redraw();
}, { city, x, y });

/** A fresh turn report holding one stalled campaign at the city, shown once the report is closed. */
const reportStalled = (page: Page, city: number) => page.evaluate((city) => {
  const s = S();
  const v = s.views![s.seat]!;
  const name = v.cities.find((c) => c.id === city)!.name;
  s.set({ reportOpen: false, report: { turn: v.turn, lines: [[]], events: [[{ type: 'CampaignStalled', owner: v.me, city, city_name: name }]] } as never });
}, city);

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`campaign offer: stands clear of its city's banner at ${size.width}x${size.height}`, async ({ page }, info) => {
    const { horses, spare, city } = await start(page, size);
    await orderAt(page, horses, city);
    await expect(launchCard(page)).toBeVisible();
    // Note where the card stands, put it away, and pan the map so the city stands just under that place.
    const box = await launchCard(page).boundingBox();
    await launchCard(page).getByRole('button', { name: 'Not now' }).click();
    await expect(launchCard(page)).toHaveCount(0);
    const map = (await page.locator('[data-game-map]').first().boundingBox())!;
    // Halfway down the card: higher up, the spot beside it can meet the goal chip on the right, depending on the card's height.
    await putCityAt(page, city, box!.x + box!.width / 2 - map.x, box!.y + box!.height / 2 - map.y);
    // Another unit sent there brings the offer back, and the map glides once to bring the city out beside it.
    await orderAt(page, [spare], city);
    await expect(launchCard(page)).toContainText('Horse');
    // A two-line city name with the army listed still shows every line without scrolling.
    if (size.width === 1000) await fitsWhole(page);
    await expect.poll(async () => {
      const { card, banner } = await offerAndBanner(page, city);
      return !!banner && !(card.l < banner.r && banner.l < card.r && card.t < banner.b && banner.t < card.b);
    }).toBe(true);
    await page.screenshot({ path: info.outputPath(`${size.width}x${size.height}-offer-clear-of-city.png`) });
  });
}

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`campaign stalled dispatch: stands clear of its city's banner at ${size.width}x${size.height}`, async ({ page }, info) => {
    const { city } = await start(page, size);
    const stalled = page.getByTestId('campaign-stalled');
    const map = (await page.locator('[data-game-map]').first().boundingBox())!;
    // Note where the dispatch stands, close it, and pan the map so the city stands just under that place.
    await reportStalled(page, city);
    await expect(stalled).toBeVisible();
    const box = (await stalled.boundingBox())!;
    await stalled.getByRole('button', { name: 'Keep attacking' }).click();
    await expect(stalled).toHaveCount(0);
    await putCityAt(page, city, box.x + box.width / 2 - map.x, box.y + box.height / 2 - map.y);
    // The next report's dispatch glides the map once to bring the city out beside it.
    await reportStalled(page, city);
    await expect(stalled).toBeVisible();
    await expect.poll(async () => {
      const { card, banner } = await offerAndBanner(page, city, 'campaign-stalled');
      return !!banner && !(card.l < banner.r && banner.l < card.r && card.t < banner.b && banner.t < card.b);
    }).toBe(true);
    await settled(page);
    expect(await bannerUnderPanel(page, city)).toBe(false);
    await page.screenshot({ path: info.outputPath(`${size.width}x${size.height}-stalled-clear-of-city.png`) });
  });
}

test('campaign stalled dispatch: with a unit card open at 1000x600, never parks its city under a panel', async ({ page }, info) => {
  const { horses, city } = await start(page, small);
  await select(page, horses[0]!);
  await expect(page.locator('.unit-panel')).toBeVisible();
  const stalled = page.getByTestId('campaign-stalled');
  const map = (await page.locator('[data-game-map]').first().boundingBox())!;
  await reportStalled(page, city);
  await expect(stalled).toBeVisible();
  const box = (await stalled.boundingBox())!;
  await stalled.getByRole('button', { name: 'Keep attacking' }).click();
  // Low on the card's left side: the nearer side spot is under the unit card, the other under This Turn, and below is the minimap.
  await putCityAt(page, city, box.x + box.width * 0.3 - map.x, box.y + box.height - 20 - map.y);
  expect(await bannerUnderPanel(page, city)).toBe(false);
  await reportStalled(page, city);
  await expect(stalled).toBeVisible();
  await settled(page);
  expect(await bannerUnderPanel(page, city)).toBe(false);
  await page.screenshot({ path: info.outputPath('1000x600-stalled-unit-card-open.png') });
});
