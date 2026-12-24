// The phone shell's combat leftovers (docs/design/phone-native/02-spec.md, "Attack and the forecast", "Air wing" and
// section 7 "Campaign"; issue 2142): Why? on the forecast strip is a phone sheet of icon + number rows, a tap on an
// empire at Peace opens the war plate, the air tray's More is the air wing page, and campaigns have their own rows,
// unit page section and plates. No desktop card, tile card or campaign dialog shows in the shell.
import type { Page } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { test, expect } from './fixtures';
import type { GameWindow } from './tour/helpers';
import type { Hex } from '../src/types';
import { assaultFixture } from '../src/test/assaultFixture';
import { coreFixture } from '../src/test/coreFixture';
import { refreshVision, spawnUnit } from '../src/test/fixtureEngine';
import { wallsFixture } from '../src/test/wallsFixture';
import { airWarCoreSave, warPromptCoreSave } from '../src/test/warPromptFixture';
import { fromOffset } from '../src/hex';

const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
const load = (name: string) => gunzipSync(readFileSync(fileURLToPath(new URL(`./saves/${name}.current.legatum.gz`, import.meta.url)))).toString('utf8');
const out = fileURLToPath(new URL('../test-results/phone-combat-leftovers/', import.meta.url));
type MapWindow = GameWindow & { legatumMap: { targetTags: { hex: Hex; text: string }[] | null; toScreen(h: Hex): { x: number; y: number }; camera: { x: number; y: number; zoom: number }; redraw(): void } };
const S = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return { orders: s.orders[s.seat] ?? [] }; });

async function boot(page: Page, save: string, turn: number) {
  await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
  await page.addInitScript((save) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, save);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
  await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; }), { timeout: 90_000 }).toBe(turn);
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); s.set({ techOpen: false }); s.select(null); });
}
const fixtureSave = (game: string, turn = 1) => JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn, names: ['Ada'], savedAt: new Date().toISOString(), game });

const snap = async (page: Page, width: number, name: string) => {
  await mkdir(out, { recursive: true });
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${out}${width}-${name}.png`, animations: 'disabled' });
};
// Filled primaries the player can actually see and tap: covered ones (the turn plaque under a plate) don't count.
const filled = (page: Page) => page.evaluate(() => [...document.querySelectorAll<HTMLElement>('.m-btn.pri:not(:disabled), .m-orb.pri:not(:disabled), .m-next:not(.quiet):not(:disabled)')].filter((e) => {
  const b = e.getBoundingClientRect();
  if (!b.width || !b.height) return false;
  const top = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2);
  return !!top && (top === e || e.contains(top));
}).length);
const onScreen = (page: Page, hex: Hex) => page.evaluate((hex) => {
  const p = (window as unknown as MapWindow).legatumMap.toScreen(hex), b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
  const x = p.x + b.left, y = p.y + b.top;
  return { x, y, map: x > 8 && y > 8 && x < innerWidth - 8 && y < innerHeight - 8 && !!document.elementFromPoint(x, y)?.closest('[data-game-map]') };
}, hex);
const centre = (page: Page, hex: Hex) => page.evaluate((hex) => {
  const w = window as unknown as MapWindow, b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
  const bottom = document.querySelector('.m-tray')?.getBoundingClientRect().top ?? innerHeight;
  const p = w.legatumMap.toScreen(hex);
  w.legatumMap.camera.x += (p.x - (innerWidth / 2 - b.left)) / w.legatumMap.camera.zoom;
  w.legatumMap.camera.y += (p.y - (Math.min(bottom, innerHeight) * 0.5 - b.top)) / w.legatumMap.camera.zoom;
  w.legatumMap.redraw();
}, hex);
async function reveal(page: Page, hex: Hex) {
  let at = await onScreen(page, hex);
  for (let i = 0; i < 4 && !at.map; i++) { await page.waitForTimeout(500); await centre(page, hex); await page.waitForTimeout(300); at = await onScreen(page, hex); }
  let last = { x: NaN, y: NaN };
  await expect.poll(async () => { at = await onScreen(page, hex); const still = Math.hypot(at.x - last.x, at.y - last.y) < 0.5; last = at; return still; }, { intervals: [150] }).toBe(true);
  return at;
}
/** Nothing under 12 px, no sideways scroll, every button a 44 px target. */
async function phoneRules(page: Page, selector: string) {
  const el = page.locator(selector);
  expect(await el.evaluate((e) => [...e.querySelectorAll<HTMLElement>('*')].filter((x) => x.childNodes.length && [...x.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim()) && parseFloat(getComputedStyle(x).fontSize) < 12).map((x) => x.textContent))).toEqual([]);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  expect(await el.evaluate((e) => [...e.querySelectorAll('*')].filter((x) => x.getBoundingClientRect().right > innerWidth + 1).length)).toBe(0);
  for (const b of await el.locator('button:visible').all()) expect((await b.boundingBox())!.height, await b.textContent() ?? '').toBeGreaterThanOrEqual(43.99);
}

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`Phone combat leftovers at ${size.width}×${size.height}`, () => {
  test.use({ viewport: { width: size.width, height: size.height }, hasTouch: true, isMobile: true });

  test('Why? on the forecast strip is a phone sheet: every number as icon + number rows', async ({ page }) => {
    test.setTimeout(180_000);
    await boot(page, load('p895-athens-bomber-1916'), 172);
    const ids = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]; return v.units.filter((u) => u.owner === v.me && u.military).map((u) => u.id); });
    let tag: Hex | null = null;
    for (const id of ids) {
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), id);
      await page.waitForTimeout(120);
      const t = await page.evaluate(() => (window as unknown as MapWindow).legatumMap.targetTags);
      if (t?.length) { tag = t[0].hex; break; }
    }
    expect(tag, 'a unit with a target').not.toBeNull();
    const promo = page.getByTestId('promo-tray-close');
    if (await promo.isVisible()) await promo.tap();
    const at = await reveal(page, tag!);
    await page.touchscreen.tap(at.x, at.y);
    const strip = page.getByTestId('forecast-strip');
    await expect(strip).toBeVisible();
    // The strip names the units without "Your" (it was cut at 320).
    await expect(strip.getByTestId('strip-you').locator('.m-fname b')).not.toHaveText(/^Your /);
    await strip.getByTestId('strip-why').tap();
    const why = page.getByTestId('forecast-why');
    await expect(why).toBeVisible();
    // No desktop card inside: rows of an icon and a figure, each side's strength and health.
    await expect(why.locator('.forecast')).toHaveCount(0);
    const terms = why.getByTestId('why-term');
    expect(await terms.count()).toBeGreaterThanOrEqual(2);
    for (const t of await terms.all()) {
      await expect(t.locator('.icon, img').first()).toBeAttached();
      await expect(t.locator('.m-num')).toHaveText(/^[+−]?\d+$/);
    }
    expect(await why.getByTestId('why-health').count()).toBeGreaterThanOrEqual(2);
    // Only this attack on the city: its garrison joins Health and the result sits under it, with no whole-fight block.
    await expect(why.getByTestId('why-assault')).toHaveCount(0);
    await expect(why.getByTestId('why-result')).toBeVisible();
    await phoneRules(page, '[data-testid="forecast-why"]');
    // The sheet slides in for 200 ms: measure it where it stops.
    await why.evaluate((el) => Promise.all((el.closest('.m-sheet') ?? el).getAnimations().map((a) => a.finished)));
    const box = (await why.boundingBox())!;
    expect(Math.abs(box.y + box.height - size.height)).toBeLessThanOrEqual(2);
    await page.waitForTimeout(300);
    await snap(page, size.width, '1-why');
    // Two long notices over the tall sheet (#2131): when the stack does not fit above it, only the newest shows, and
    // nothing overlaps the sheet's top.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ autosaveNotice: true, error: "Byzantium would join this War, but their Peace with Switzerland holds through turn 140" }));
    await expect(page.getByTestId('phone-error')).toBeVisible();
    await expect.poll(() => page.evaluate((top) => [...document.querySelectorAll('.m-notes > *')].map((e) => e.getBoundingClientRect()).filter((r) => r.height).every((r) => r.bottom <= top + 1), box.y)).toBe(true);
    await snap(page, size.width, '1-why-notices');
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ autosaveNotice: false, error: null }));
    await why.getByTestId('forecast-why-close').tap();
    await expect(why).toHaveCount(0);
    await expect(strip).toBeVisible();
  });

  for (const fallen of [false, true]) test(`Why? with several attacks on a garrisoned ${fallen ? 'city on 0 health' : 'capital'}: no line covers another, and the numbers add up (#2682)`, async ({ page }) => {
    test.setTimeout(150_000);
    const fx = assaultFixture(true), c = fallen ? fx.open : fx.walled;
    const city = fx.fixture.cities.find((x) => x.id === c.city)!;
    if (fallen) city.hp = 0;
    else city.originalCapital = true;
    await boot(page, fixtureSave(coreFixture(fx.fixture), 2), 2);
    await page.evaluate(({ c, units }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.editOrders((o) => [...o, ...units.map((unit) => ({ type: 'MoveUnit' as const, unit, to: c.pos }))]);
      s.select({ kind: 'unit', id: c.first }, true);
    }, { c, units: fallen ? [c.second] : [c.second, ...fx.walled.more] });
    const at = await reveal(page, c.pos);
    await page.touchscreen.tap(at.x, at.y);
    const strip = page.getByTestId('forecast-strip');
    await expect(strip).toBeVisible();
    await strip.getByTestId('strip-why').tap();
    const why = page.getByTestId('forecast-why');
    await expect(why.getByTestId('why-assault')).toContainText('attacks this turn');
    if (!fallen) await expect(why.getByTestId('why-note-capital-vp')).toBeVisible();
    // Every line sits in the flow below the one before it, inside the sheet.
    const clash = await why.evaluate((el) => {
      const lines = [...el.querySelectorAll<HTMLElement>('.m-why-notes > li, .m-why-sec, .m-why-rules > p, .m-why-detail')].filter((x) => x.getBoundingClientRect().height);
      const sheet = el.getBoundingClientRect(), boxes = lines.map((x) => ({ text: x.textContent!.slice(0, 40), b: x.getBoundingClientRect() }));
      return boxes.flatMap((p, i) => [
        ...(p.b.left < sheet.left || p.b.right > sheet.right + 1 ? [`outside: ${p.text}`] : []),
        ...boxes.slice(i + 1).filter((q) => p.b.left < q.b.right - 1 && q.b.left < p.b.right - 1 && p.b.top < q.b.bottom - 1 && q.b.top < p.b.bottom - 1).map((q) => `${p.text} / ${q.text}`)]);
    });
    expect(clash).toEqual([]);
    const you = await why.getByTestId('why-health').first().innerText();
    const [, hp, after] = you.match(/(\d+) → (\d+|lost)/)!;
    const parts = [...you.matchAll(/(?:City fire|Counterattack) −(\d+)/g)].map((m) => Number(m[1]));
    if (!fallen) expect(parts.length, you).toBeGreaterThan(0);
    if (parts.length) expect(parts.reduce((a, b) => a + b, 0), you).toBe(Number(hp) - (after === 'lost' ? 0 : Number(after)));
    if (fallen) {
      // The garrison once, with both attacks in its figure.
      await expect(why.getByTestId('why-health')).toHaveCount(2);
      const left = (await why.getByTestId('why-health').last().innerText()).match(/→ (\d+)/)![1];
      await expect(why.getByTestId('why-assault')).toContainText(`survives with ${left} health`);
      await expect(why.getByTestId('why-assault').locator('li')).toHaveCount(0);
    }
    await phoneRules(page, '[data-testid="forecast-why"]');
    await snap(page, size.width, `1b-why-${fallen ? 'fallen' : 'capital'}`);
    await why.locator('.m-sheet-body').evaluate((el) => { el.scrollTop = el.scrollHeight; });
    await snap(page, size.width, `1c-why-${fallen ? 'fallen' : 'capital'}-end`);
  });

  test('A tap on an empire at Peace opens the war plate, never the tile card; Declare War queues the war and the shot', async ({ page }) => {
    test.setTimeout(150_000);
    await boot(page, fixtureSave(warPromptCoreSave(false, true)), 1);
    const city = { q: 19, r: 8 }; // Harmonia, fromOffset(23, 8)
    const archer = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      const u = v.units.find((u) => u.owner === v.me && u.kind === 'Archer')!;
      s.select({ kind: 'unit', id: u.id }, true);
      return u.id;
    });
    await expect(page.getByTestId('mobile-unit-tray')).toBeVisible();
    let at = await reveal(page, city);
    expect(at.map).toBe(true);
    await page.touchscreen.tap(at.x, at.y);
    const plate = page.getByTestId('war-plate');
    await expect(plate).toBeVisible();
    await expect(page.locator('.map-touch-card')).toHaveCount(0);
    await expect(plate.getByRole('heading', { level: 1 })).toHaveText(/^Declare War on .+\?$/);
    // What the attack does, as the strip would say it at War, then what it costs, as icon rows, and one filled answer.
    await expect(plate.locator('.m-war-rows > li').first()).toContainText(/^War starts now\. Your Archer fires on their Harmonia: Harmonia.*(health|unhurt), (you lose \d+ health|your Archer is unhurt)\./);
    expect(await plate.locator('.m-war-rows > li').count()).toBeGreaterThan(0);
    expect(await filled(page)).toBe(1);
    await snap(page, size.width, '2-war-plate');
    await plate.getByTestId('war-keep').tap();
    await expect(plate).toHaveCount(0);
    expect((await S(page)).orders).toEqual([]);
    // Again, and declare: the War and the shot go in together.
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), archer);
    at = await reveal(page, city);
    await page.touchscreen.tap(at.x, at.y);
    await expect(plate).toBeVisible();
    await plate.getByTestId('war-declare').tap();
    await expect.poll(async () => (await S(page)).orders.map((o) => o.type)).toEqual(expect.arrayContaining(['DeclareWar', 'RangedAttack']));
    expect((await S(page)).orders.some((o) => o.type === 'RangedAttack' && o.unit === archer && o.target.q === city.q && o.target.r === city.r)).toBe(true);
  });

  test('Air war: a target at Peace asks for War first; once declared, the target list forecasts it and Strike orders it', async ({ page }) => {
    test.setTimeout(180_000);
    await boot(page, fixtureSave(airWarCoreSave()), 1);
    const select = () => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select({ kind: 'air', id: 900 }, true));
    await select();
    const tray = page.getByTestId('air-tray');
    await expect(tray).toBeVisible();
    // The hangar row says why it waits, whole (#2131): its pip already says it needs orders. Clamped text passes a
    // scrollWidth check, so fit is scrollHeight; the longest real cases (a long name, then empires not met) fit too.
    const status = tray.locator('[data-testid="air-row-900"] small');
    await expect(status).toHaveText(/^At Peace with \S/);
    const fits = () => status.evaluate((el) => el.scrollHeight <= el.clientHeight + 1);
    expect(await fits()).toBe(true);
    // Measured on a copy in the same place, so React's own node is left alone.
    for (const words of ['At Peace with Switzerland and an unknown empire', 'At Peace with Switzerland and 2 unknown empires', 'Not at War with Switzerland and an unknown empire']) expect(await status.evaluate((el, words) => {
      const copy = el.cloneNode() as HTMLElement;
      copy.textContent = words;
      el.after(copy);
      const ok = copy.scrollHeight <= copy.clientHeight + 1;
      copy.remove();
      return ok;
    }, words), `${words} fits the row`).toBe(true);
    await tray.locator('.m-orb', { hasText: 'Strike' }).tap();
    await page.getByTestId('air-target-list').tap();
    const sheet = page.getByTestId('air-target-sheet');
    const peace = sheet.locator('[data-testid="air-target-row"][data-relation="Peace"]');
    await expect(peace).toHaveCount(1);
    await expect(peace).toContainText('Declare War and strike');
    await snap(page, size.width, '3-air-peace-list');
    await peace.tap();
    const plate = page.getByTestId('war-plate');
    await expect(plate).toBeVisible();
    await plate.getByTestId('war-declare').tap();
    await expect(plate).toHaveCount(0);
    await expect.poll(async () => (await S(page)).orders.map((o) => o.type)).toEqual(expect.arrayContaining(['DeclareWar', 'AirStrike']));
    // Take the strike back: the War stays declared, and the list now forecasts the target at War.
    await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); s.editOrders((o) => o.filter((x) => x.type !== 'AirStrike')); });
    await select();
    await expect(tray).toBeVisible();
    await tray.locator('.m-orb', { hasText: 'Strike' }).tap();
    await page.getByTestId('air-target-list').tap();
    const war = sheet.locator('[data-testid="air-target-row"][data-relation="War"]');
    await expect(war).toHaveCount(1);
    await expect(war).not.toContainText('When the War starts');
    await expect(war.locator('.m-ftag')).toBeVisible();
    await snap(page, size.width, '4-air-war-list');
    await war.tap();
    const strip = page.getByTestId('air-strike-strip');
    await expect(strip).toBeVisible();
    await expect(strip.getByTestId('strip-order')).toHaveText('Strike');
    expect(await filled(page)).toBe(1);
    await strip.getByTestId('strip-why').tap();
    await expect(page.getByTestId('forecast-why').getByTestId('why-term').first()).toBeVisible();
    await page.getByTestId('forecast-why-close').tap();
    await strip.getByTestId('strip-order').tap();
    await expect.poll(async () => (await S(page)).orders.some((o) => o.type === 'AirStrike' && o.plane === 900)).toBe(true);
  });

  test("The air tray's More opens the air wing page: figures, rules and Disband armed by a second tap", async ({ page }) => {
    test.setTimeout(150_000);
    await boot(page, fixtureSave(airWarCoreSave()), 1);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select({ kind: 'air', id: 900 }, true));
    await page.getByTestId('air-tray').locator('.m-orb', { hasText: 'More' }).tap();
    const wing = page.getByTestId('air-wing-page');
    await expect(wing).toBeVisible();
    await expect(page.locator('[data-testid="air-wing"]')).toHaveCount(0);
    expect(await wing.getByTestId('air-stat-tiles').locator('.m-tile').count()).toBeGreaterThanOrEqual(4);
    await expect(wing.getByTestId('air-rules')).toContainText('tiles from Astra');
    // Supply is a cost: −1 Oil. Each tile's icon keeps its 4 px from the number, as on the unit page.
    await expect(wing.getByTestId('air-stat-tiles').locator('.m-tile').last()).toContainText('−1');
    for (const gap of await wing.getByTestId('air-stat-tiles').locator('.m-tile-num').evaluateAll((els) => els.map((e) => {
      const icon = e.firstElementChild!.getBoundingClientRect(), num = e.querySelector('b')!.getBoundingClientRect();
      return Math.round(num.left - icon.right);
    }))) expect(gap).toBeGreaterThanOrEqual(4);
    expect(await filled(page)).toBe(0);
    await phoneRules(page, '[data-testid="air-wing-page"]');
    await snap(page, size.width, '5-air-wing-page');
    const disband = wing.getByTestId('air-disband');
    await disband.tap();
    await expect(disband).toHaveText('Tap again to disband');
    expect((await S(page)).orders).toEqual([]);
    await disband.tap();
    await expect.poll(async () => (await S(page)).orders.some((o) => o.type === 'DisbandUnit' && o.unit === 900)).toBe(true);
    await expect(wing).toHaveCount(0);
  });

  test('Campaigns: the offer is a phone plate; This turn lists the campaign; its unit page carries the army and Call off; dispatches are plates', async ({ page }) => {
    test.setTimeout(180_000);
    const setup = wallsFixture();
    const horses = [[5, 6], [6, 6], [5, 7]].map(([c, r]) => spawnUnit(setup.fixture, 0, 'Horseman', fromOffset(c!, r!), false).id);
    refreshVision(setup.fixture);
    setup.fixture.turn = 100;
    await boot(page, fixtureSave(coreFixture(setup.fixture), 100), 100);
    await expect(page.getByTestId('campaign-launch')).toHaveCount(0);
    await page.evaluate(({ horses, city }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const to = s.views![s.seat]!.cities.find((c) => c.id === city)!.pos;
      s.editOrders((orders) => [...orders, ...horses.map((unit) => ({ type: 'MoveUnit' as const, unit, to }))]);
    }, { horses, city: setup.open });
    const launch = page.getByTestId('campaign-launch');
    await expect(launch).toBeVisible();
    await expect(page.locator('.campaign-launch')).toHaveCount(0);
    await expect(launch.locator('h2')).toHaveText(/^Take .+\?$/);
    await expect(launch.getByTestId('campaign-offer-unit').first()).toContainText('Horse');
    expect(await filled(page)).toBe(1);
    await phoneRules(page, '[data-testid="campaign-launch"]');
    await snap(page, size.width, '6-campaign-offer');
    await launch.getByTestId('campaign-go').tap();
    await expect(launch).toHaveCount(0);
    expect((await S(page)).orders).toEqual(horses.map((unit) => ({ type: 'SetCampaign', unit, city: setup.open })));

    // This turn: the campaign's own row, which goes to its first unit.
    await page.locator('.m-turn').tap();
    const rows = page.getByTestId('campaign-rows');
    await expect(rows).toContainText('Marching · 3 units');
    await expect(page.locator('.campaign-rows')).toHaveCount(0);
    await snap(page, size.width, '7-campaign-row');
    await rows.getByTestId('campaign-row').tap();
    await expect(page.getByTestId('mobile-unit-tray')).toBeVisible();
    await page.getByTestId('mobile-unit-tray').locator('.m-orb', { hasText: 'More' }).tap();
    const section = page.getByTestId('campaign-section');
    await expect(section).toBeVisible();
    await expect(section.getByTestId('campaign-army').locator('li')).toHaveCount(4);
    await expect(page.locator('[data-testid="campaign-card"]')).toHaveCount(0);
    await section.scrollIntoViewIfNeeded();
    // The title takes the header's free width, the seal keeps its size; in March the track alone names the stage.
    await expect(section.locator('.m-camp-title')).toHaveText(/^Campaign against .+$/);
    const head = await section.locator('.m-camp-head').evaluate((h) => {
      const icon = h.querySelector('.mask-icon')!.getBoundingClientRect(), title = h.querySelector('.m-camp-title')!.getBoundingClientRect();
      return { icon: icon.width, gap: title.left - icon.right, title: title.width };
    });
    expect(head.icon).toBe(16);
    expect(head.gap).toBeLessThanOrEqual(8);
    expect(head.title).toBeGreaterThan(100);
    await expect(section.getByTestId('campaign-stage')).toHaveCount(0);
    await snap(page, size.width, '8-campaign-section');
    const callOff = section.getByTestId('campaign-call-off');
    await callOff.tap();
    await expect(callOff).toHaveText('Tap again to call off');
    // Armed, the link stays on one line; the hint beside it wraps instead.
    expect((await callOff.boundingBox())!.height).toBeLessThanOrEqual(44.5);
    await snap(page, size.width, '8b-campaign-call-off-armed');
    await callOff.tap();
    await expect.poll(async () => (await S(page)).orders.filter((o) => o.type === 'SetCampaign')).toEqual([]);

    // The dispatches, as the report would bring them, once the report is closed: a plate each, one at a time.
    await page.evaluate(({ city, horses }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const v = s.views![s.seat]!;
      const name = v.cities.find((c) => c.id === city)!.name;
      s.select(null);
      s.set({ reportOpen: false, report: { ...(s.report ?? { turn: v.turn, lines: [[]], events: [[]] }), events: [[
        { type: 'CampaignStalled', owner: v.me, city, city_name: name },
        { type: 'CampaignEnded', owner: v.me, city, city_name: name, reason: 'Taken', turns: 6, lost: 1, army: horses.slice(1) },
      ]] } as never });
    }, { city: setup.open, horses });
    const stalled = page.getByTestId('campaign-stalled');
    await expect(stalled).toBeVisible();
    expect(await filled(page)).toBe(1);
    await snap(page, size.width, '9-campaign-stalled');
    await stalled.getByTestId('campaign-keep').tap();
    const fallen = page.getByTestId('campaign-fallen');
    await expect(fallen).toContainText('has fallen');
    expect(await filled(page)).toBe(1);
    await phoneRules(page, '[data-testid="campaign-fallen"]');
    await snap(page, size.width, '10-campaign-fallen');
    await fallen.getByTestId('campaign-orders-myself').tap();
    await expect(fallen).toHaveCount(0);
  });
});
