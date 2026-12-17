// The phone shell's city leftovers (docs/design/phone-native/02-spec.md, section 8; issue 2138). A city that is not
// yours opens a short native tray (its owner's portrait, the name and whose it is, icons and numbers, one line, then
// Diplomacy and what you can do to it), not the old sheet. The city page carries what the old Full city sheet did:
// Raze with its losses and a confirm, Can't be razed on an original capital, Compare (where to build) and an upgrade
// queued after its building. A terrain improvement is aimed on the map like a tile purchase, and the Army list
// upgrades a unit in place.
import type { Page, TestInfo } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { test, expect } from './fixtures';
import type { GameWindow } from './tour/helpers';

const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
const save = (name: string) => gunzipSync(readFileSync(fileURLToPath(new URL(`./saves/${name}.current.legatum.gz`, import.meta.url)))).toString('utf8');

/** Ink-filled controls that act. */
const filled = (page: Page) => page.locator('.m-btn.pri:visible:not(:disabled), .m-orb.pri:visible:not(:disabled), .m-next:visible:not(.quiet)').count();

/** Nothing inside runs past the screen's edge or scrolls sideways; no text under 12 px. */
const fits = (page: Page, selector: string) => page.evaluate((selector) => {
  const root = document.querySelector(selector)!;
  return [root, ...root.querySelectorAll<HTMLElement>('*')].flatMap((el) => {
    const cs = getComputedStyle(el), r = el.getBoundingClientRect();
    if (!r.width || el.closest('.m-sr, .sr-only, .m-bcards')) return [];
    const out: string[] = [];
    if ((/(auto|scroll)/.test(cs.overflowX) && el.scrollWidth > el.clientWidth + 1) || r.right > innerWidth + 1 || r.left < -1) out.push(`${el.className || el.tagName} runs sideways`);
    if ([...el.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim()) && parseFloat(cs.fontSize) < 12) out.push(`${el.className || el.tagName} text ${cs.fontSize}`);
    return out;
  }).concat(document.documentElement.scrollWidth > innerWidth ? ['document'] : []);
}, selector);

/** Every enabled button inside is at least 44 px tall. */
const small = (page: Page, selector: string) => page.evaluate((selector) =>
  [...document.querySelectorAll<HTMLElement>(`${selector} button:not(:disabled)`)].filter((b) => b.getBoundingClientRect().height && b.getBoundingClientRect().height < 43.5)
    .map((b) => `${b.dataset.testid ?? b.className}: ${Math.round(b.getBoundingClientRect().height)}`), selector);

/** Tap a control only once its centre is on screen and nothing covers it. */
async function tapClear(page: Page, testid: string, within = page.locator('body')) {
  const el = within.getByTestId(testid).first();
  await el.scrollIntoViewIfNeeded();
  await expect.poll(() => el.evaluate((node) => {
    const r = node.getBoundingClientRect();
    return r.width > 0 && node.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
  }), { message: `${testid} is uncovered` }).toBe(true);
  await el.tap();
}

async function openLate(page: Page, name = 'p892-race-panel-t203', turn = '203') {
  await page.addInitScript((save) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, save(name));
  await page.goto('/?client=wasm&mobile=1');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
  await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return String(s.views?.[s.seat]?.turn ?? ''); }), { timeout: 90_000 }).toBe(turn);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

const shot = (page: Page, info: TestInfo, size: { width: number }, name: string) => page.screenshot({ path: info.outputPath(`${size.width}-${name}.png`) });
const select = (page: Page, id: number) => page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), id);
const cityId = (page: Page, name: string) => page.evaluate((name) => {
  const s = (window as unknown as GameWindow).legatum.getState();
  return s.views![s.seat].cities.find((c) => c.name === name)!.id;
}, name);
const orders = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat] ?? []; });
const queueOf = (page: Page, id: number) => page.evaluate((id) => {
  const s = (window as unknown as GameWindow).legatum.getState(), o = (s.orders[s.seat] ?? []).find((o) => o.type === 'SetProductionQueue' && o.city === id);
  return o?.type === 'SetProductionQueue' ? o.queue.map((i) => JSON.stringify(i)) : [];
}, id);

/** Make one of your cities read as captured (and, with `capital`, an original capital) in the view the UI draws. */
const captured = (page: Page, id: number, capital = false) => page.evaluate(({ id, capital }) => {
  const store = (window as unknown as GameWindow).legatum, s = store.getState();
  const views = s.views!.slice(), v = views[s.seat]!;
  views[s.seat] = { ...v, cities: v.cities.map((c) => (c.id === id ? { ...c, founder: 3, original_capital: capital, detail: { ...c.detail!, captured: true, raze_blocker: undefined } } : c)) };
  store.setState({ views });
}, { id, capital });

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`City leftovers at ${size.width}×${size.height}`, () => {
  test.use({ viewport: { width: size.width, height: size.height }, hasTouch: true, isMobile: true });

  test('a rival\'s city opens a short native tray: portrait, name, whose, numbers, Diplomacy; an ally\'s says War is off in a line', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openLate(page);
    // Munich as a Switzerland city would read: what taking it pays sits beside the attack.
    const munich = await cityId(page, 'Munich');
    await page.evaluate((id) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), views = s.views!.slice(), v = views[s.seat]!;
      views[s.seat] = { ...v, cities: v.cities.map((c) => (c.id === id ? { ...c, capture_bounty: 240 } : c)) };
      store.setState({ views });
    }, munich);
    await select(page, munich);
    const tray = page.getByTestId('city-look');
    await expect(tray.getByTestId('look-bounty')).toHaveText('+240 if taken');
    await expect(tray).toBeVisible();
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'look');
    // Not the old sheet: no phone-sheet, no dialog box.
    await expect(page.locator('.phone-sheet')).toHaveCount(0);
    await expect(tray.getByTestId('city-look-title')).toHaveText('Munich');
    await expect(tray).toContainText('Germany');
    await expect(tray.getByTestId('look-pop')).toContainText('14');
    await expect(tray.getByTestId('look-diplomacy')).toBeVisible();
    expect(await filled(page)).toBeLessThanOrEqual(1);
    expect(await fits(page, '[data-testid="city-look"]')).toEqual([]);
    expect(await small(page, '[data-testid="city-look"]')).toEqual([]);
    // Half the screen or more stays map.
    const box = (await tray.boundingBox())!;
    expect(box.height).toBeLessThanOrEqual(size.height * 0.4);
    await shot(page, info, size, 'rival-tray');
    await tapClear(page, 'look-diplomacy', tray);
    await expect(page.getByTestId('empire-page')).toBeVisible();
    await page.getByTestId('empire-back').tap();

    await select(page, await cityId(page, 'Lausanne'));
    await expect(tray.getByTestId('city-look-title')).toHaveText('Lausanne');
    await expect(tray.getByTestId('look-no-war')).toHaveText('Allies: no War while in the Alliance');
    // The owner line is whole at 320 (it wraps rather than cut off).
    expect(await tray.locator('.m-look-owner > span').first().evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
    await expect(tray.locator('.m-look-owner')).toContainText('Switzerland · AI 2');
    await expect(tray.getByTestId('look-war')).toHaveCount(0);
    expect(await fits(page, '[data-testid="city-look"]')).toEqual([]);
    await shot(page, info, size, 'ally-tray');
    await tapClear(page, 'city-look-close', tray);
    await expect(tray).toHaveCount(0);
  });

  test('the city page razes a captured city after a confirm that lists its losses, and an original capital says it can\'t be razed', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openLate(page);
    const basel = await cityId(page, 'Basel');
    await captured(page, basel);
    await select(page, basel);
    await tapClear(page, 'city-tray-page');
    const sheet = page.getByTestId('city-page');
    await expect(sheet).toBeVisible();
    await tapClear(page, 'city-raze-row', sheet);
    const ask = sheet.getByTestId('raze-confirm');
    await expect(ask).toBeVisible();
    await expect(sheet.getByTestId('raze-keep')).toBeFocused();
    await expect(ask).toContainText('Gold');
    expect(await filled(page)).toBeLessThanOrEqual(1);
    expect(await fits(page, '[data-testid="city-page"]')).toEqual([]);
    await shot(page, info, size, 'raze-confirm');
    await tapClear(page, 'raze-confirm-go', sheet);
    await expect.poll(async () => (await orders(page)).filter((o) => o.type === 'Raze')).toEqual([{ type: 'Raze', city: basel, razing: true }]);
    // Ordered this turn: a tap takes it back.
    await expect(sheet.getByTestId('city-raze')).toContainText(/Razing starts|Undo/);
    await sheet.getByTestId('city-raze').getByRole('button').first().tap();
    await expect.poll(async () => (await orders(page)).filter((o) => o.type === 'Raze')).toEqual([]);
    await sheet.getByTestId('city-page-close').tap();

    const lucerne = await cityId(page, 'Lucerne');
    await captured(page, lucerne, true);
    await select(page, lucerne);
    await tapClear(page, 'city-tray-page');
    await expect(sheet.getByTestId('city-raze')).toContainText('Can\'t be razed');
    await expect(sheet.getByTestId('city-raze-row')).toHaveCount(0);
  });

  test('the city page keeps what the old sheet showed: kept progress, locked wonders, the captor\'s take, Compare cities', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openLate(page);
    const basel = await cityId(page, 'Basel');
    // Progress kept for a Library the city is not making (an earlier switch), and a bounty worth defending over.
    await page.evaluate((id) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), views = s.views!.slice(), v = views[s.seat]!;
      const library = { kind: 'Building', building: 'Library' } as const;
      views[s.seat] = { ...v, cities: v.cities.map((c) => (c.id === id ? { ...c, capture_bounty: 180, detail: { ...c.detail!, production_banked: [{ item: library, progress: 20 }],
        options: c.detail!.options.map((o) => (o.item.kind === 'Building' && o.item.building === 'Library' ? { ...o, production_stored: 20, production_banked: 20 } : o)) } } : c)) };
      store.setState({ views });
    }, basel);
    await select(page, basel);
    // The Library's detail says what is kept.
    const library = page.getByTestId('city-tray').locator('[data-testid="build-card"][data-item="b:Library"]');
    await library.scrollIntoViewIfNeeded();
    await library.tap();
    await expect(page.getByTestId('build-kept')).toContainText(/^20 of \d+ kept from before/);
    await page.getByTestId('build-detail-back').tap();
    await tapClear(page, 'city-tray-page');
    const sheet = page.getByTestId('city-page');
    await expect(sheet.getByTestId('city-banked')).toContainText(/Library 20 of \d+/);
    await expect(sheet.getByTestId('city-bounty')).toContainText('A captor takes about 180 Gold');
    // Locked wonders fold into one row; a tap lists each with what it needs.
    await tapClear(page, 'city-page-locked', sheet);
    await expect(sheet.getByTestId('wonder-locked').first()).toBeVisible();
    expect(await sheet.getByTestId('wonder-locked').count()).toBeGreaterThan(0);
    expect(await fits(page, '[data-testid="city-page"]')).toEqual([]);
    expect(await small(page, '[data-testid="city-page"]')).toEqual([]);
    await sheet.getByTestId('wonder-locked').first().scrollIntoViewIfNeeded();
    await shot(page, info, size, 'locked-wonders');
    // Compare cities opens the Cities list.
    await tapClear(page, 'city-page-compare', sheet);
    await expect(page.getByTestId('empire-list')).toBeVisible();
    await expect(sheet).toHaveCount(0);
  });

  test('an upgrade waits behind its building: + Queue after it queues both; Compare lists where else it builds', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openLate(page);
    // An upgrade waiting on a building its city can make but is not making yet (in this save, a Forge on a Workshop).
    const { id: city, item, after } = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      for (const c of v.cities.filter((c) => c.owner === v.me && c.detail)) {
        const d = c.detail!, made = [d.producing, ...(d.production_queue ?? [])].flatMap((i) => (i?.kind === 'Building' ? [i.building] : []));
        const u = d.unavailable.find((u) => u.item.kind === 'Building' && u.prerequisite_building && !made.includes(u.prerequisite_building)
          && d.options.some((o) => o.item.kind === 'Building' && o.item.building === u.prerequisite_building));
        if (u && u.item.kind === 'Building') return { id: c.id, item: u.item.building, after: u.prerequisite_building! };
      }
      throw new Error('no upgrade waiting on a building');
    });
    await select(page, city);
    const tray = page.getByTestId('city-tray');
    await expect(tray).toBeVisible();
    const mill = tray.locator(`[data-testid="build-card"][data-item="b:${item}"]`);
    await mill.scrollIntoViewIfNeeded();
    await mill.tap();
    const detail = page.getByTestId('build-detail');
    await expect(detail).toHaveAttribute('data-item', `b:${item}`);
    await expect(detail.getByTestId('build-queue')).toHaveText(/^\+ Queue after \S/);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    await shot(page, info, size, 'upgrade-chain');
    await tapClear(page, 'build-queue', detail);
    const first = JSON.stringify({ kind: 'Building', building: after }), then = JSON.stringify({ kind: 'Building', building: item });
    await expect.poll(() => queueOf(page, city)).toEqual(expect.arrayContaining([first, then]));
    const q = await queueOf(page, city);
    expect(q.indexOf(first)).toBeLessThan(q.indexOf(then));

    // Thun's saved queue holds a Castle the core refuses, so any edit there raises the game's refusal notice (#2131,
    // the HUD lane's notice pattern): put it away before going on.
    const notice = page.locator('.game-error-toast .toast-close');
    if (await notice.count()) await notice.tap();
    // Compare: the first costly building card that more than one city can make (Zürich: a Forge or University; its orders stand).
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await select(page, await cityId(page, 'Zürich'));
    const keys = await tray.locator('[data-testid="build-card"][data-item^="b:"]:not([data-unavailable])').evaluateAll((els) => els.map((e) => e.getAttribute('data-item')!));
    let found = false;
    for (const key of keys) {
      const card = tray.locator(`[data-testid="build-card"][data-item="${key}"]`);
      await card.scrollIntoViewIfNeeded();
      await card.tap();
      await expect(detail).toHaveAttribute('data-item', key);
      if (await detail.getByTestId('build-where').count()) { found = true; break; }
      await tapClear(page, 'build-detail-back', detail);
    }
    expect(found, 'a building card offers Compare').toBe(true);
    await tapClear(page, 'build-where', detail);
    const where = page.getByTestId('where-page');
    await expect(where).toBeVisible();
    expect(await where.getByTestId('where-row').count()).toBeGreaterThan(1);
    expect(await fits(page, '[data-testid="where-page"]')).toEqual([]);
    expect(await small(page, '[data-testid="where-page"]')).toEqual([]);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    await shot(page, info, size, 'where-to-build');
    await tapClear(page, 'where-back', where);
    await expect(where).toHaveCount(0);
    await expect(detail).toBeVisible();
  });

  test('a terrain improvement is aimed on the map: Queue marks its free tiles, a tap previews one, a second tap queues it', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openLate(page);
    const thun = await cityId(page, 'Thun');
    await select(page, thun);
    const farm = page.getByTestId('city-tray').locator('[data-testid="build-card"][data-item^="i:Farm"]');
    await farm.scrollIntoViewIfNeeded();
    await farm.tap();
    const detail = page.getByTestId('build-detail');
    await expect(detail.getByTestId('build-why')).toContainText('tiles to choose from on the map');
    await tapClear(page, 'build-queue', detail);
    const aim = page.getByTestId('city-placement');
    await expect(aim.getByTestId('aim-title')).toHaveText('Tap a marked tile for the Farm');
    await expect(aim.getByTestId('aim-sub')).toHaveText(/^Queue in Thun · \d+ tiles to choose from$/);
    expect(await filled(page)).toBe(0);
    await page.waitForTimeout(500);
    const at = await page.evaluate((thun) => {
      const w = window as unknown as GameWindow, s = w.legatum.getState(), v = s.views![s.seat];
      const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
      for (const o of v.cities.find((c) => c.id === thun)!.detail!.options) {
        if (o.item.kind !== 'Improvement' || o.item.improvement !== 'Farm' || o.improvement?.resource || o.improvement?.repair) continue;
        const p = w.legatumMap.toScreen(o.item.tile), x = Math.round(p.x + b.left), y = Math.round(p.y + b.top);
        if (x > 20 && y > 120 && x < innerWidth - 20 && y < innerHeight - 20 && document.elementFromPoint(x, y)?.closest('[data-game-map]')) return { x, y, tile: o.item.tile };
      }
      return null;
    }, thun);
    expect(at, 'a free Farm tile in open map').not.toBeNull();
    await page.touchscreen.tap(at!.x, at!.y);
    await expect(aim.getByTestId('aim-title')).toHaveText(/^Farm: /);
    await expect(aim.getByTestId('aim-sub')).toHaveText(/tap the tile again to queue$/);
    await expect(aim.getByTestId('aim-confirm')).toHaveText('Queue');
    expect(await filled(page)).toBe(1);
    await shot(page, info, size, 'improvement-aim');
    await page.touchscreen.tap(at!.x, at!.y);
    await expect(aim).toHaveCount(0);
    await expect.poll(() => queueOf(page, thun)).toContain(JSON.stringify({ kind: 'Improvement', improvement: 'Farm', tile: at!.tile }));
  });

  test('the Army list marks a unit that can upgrade and upgrades it in place', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openLate(page, 'p892-fighter-t204-1432', '207');
    await page.getByTestId('menu-medallion').tap();
    await page.getByTestId('menu-cities').tap();
    const list = page.getByTestId('empire-list');
    await list.getByTestId('list-tab-army').tap();
    const up = list.locator('[data-testid="list-upgrade"]:not(:disabled)');
    if (!(await up.count())) {
      // No unit in this save can upgrade this turn: offer one in the view the UI draws (a unit of one kind into another
      // kind the army already fields, or a Spearman, in one of your cities, for 40 Gold).
      await page.evaluate(() => {
        const store = (window as unknown as GameWindow).legatum, s = store.getState(), views = s.views!.slice(), v = views[s.seat]!;
        const mine = v.units.filter((u) => u.owner === v.me), home = v.cities.find((c) => c.owner === v.me)!;
        const a = mine[0]!, to = mine.find((u) => u.kind !== a.kind)?.kind ?? 'Spearman';
        views[s.seat] = { ...v, units: v.units.map((u) => (u.id === a.id ? { ...u, pos: home.pos, upgrade_to: to, upgrade_cost: 40, upgrade_breakdown: undefined, upgrade_need: null, upgrade_held_back: undefined } : u)) } as typeof v;
        store.setState({ views });
      });
    }
    await expect(up.first()).toBeVisible();
    await expect(list.getByTestId('list-can-upgrade')).toContainText('can upgrade');
    expect(await fits(page, '[data-testid="empire-list"]')).toEqual([]);
    expect(await small(page, '[data-testid="empire-list"]')).toEqual([]);
    await shot(page, info, size, 'army-upgrade');
    const before = (await orders(page)).filter((o) => o.type === 'UpgradeUnit' || o.type === 'UpgradeAircraft').length;
    await up.first().scrollIntoViewIfNeeded();
    await up.first().tap();
    await expect.poll(async () => (await orders(page)).filter((o) => o.type === 'UpgradeUnit' || o.type === 'UpgradeAircraft').length).toBe(before + 1);
    // Queued: a ready line with its own Cancel, never a second tap on the same button.
    await expect(list.getByTestId('list-upgrade-queued')).toHaveCount(1);
    expect(await small(page, '[data-testid="empire-list"]')).toEqual([]);
    expect(await fits(page, '[data-testid="empire-list"]')).toEqual([]);
    await shot(page, info, size, 'army-upgrade-queued');
    await tapClear(page, 'list-upgrade-cancel', list);
    await expect.poll(async () => (await orders(page)).filter((o) => o.type === 'UpgradeUnit' || o.type === 'UpgradeAircraft').length).toBe(before);
    await expect(list.getByTestId('list-upgrade-queued')).toHaveCount(0);
  });
});
