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
import { coreFixture } from '../src/test/coreFixture';
import { buyCityState } from '../src/test/buyCityState';
import { goalCitiesFixture } from '../src/test/goalCitiesFixture';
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

/** Every lesson the advisor knows, seen: `except` stays to be taught (phone-race.spec.ts's list). */
const LESSONS = ['welcome', 'report', 'howToWin', 'researchQueue', 'garrisonLock', 'barbarianGuns', 'cityAutomation', 'autoExplore', 'tileImprovements',
  'productionQueue', 'heal', 'autoFire', 'modernize', 'airOperations', 'airHeal', 'teamPing', 'siege', 'projects', 'mapYields', 'cities', 'diplomacy',
  'deals', 'quickTrade', 'egyptGrow', 'pillage', 'promotion', 'renameVeteran', 'rivers', 'breachWalls', 'harrying', 'coalition', 'waypoints'];
/** The advisor's saved state: off, or on with every lesson seen but `except`; `tips` marks strategy tips as shown this turn,
 * so the one under test wins the rationing (advisorTips.ts::strategyTip). */
const hintsFor = (except: string | null, tips: Record<string, number> = {}) => except === null ? { enabled: false, seen: [] } : { enabled: true, seen: LESSONS.filter((l) => l !== except), tips };

async function openLate(page: Page, name = 'p892-race-panel-t203', turn = '203', advisor: string | null = null, tips: Record<string, number> = {}) {
  await page.addInitScript(({ save, hints }) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify(hints));
  }, { save: save(name), hints: hintsFor(advisor, tips) });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
  await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return String(s.views?.[s.seat]?.turn ?? ''); }), { timeout: 90_000 }).toBe(turn);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

/** A built game (src/test fixtures) in the phone shell, with the advisor teaching `advisor` (null: advisor off). */
async function openFixture(page: Page, game: string, turn: number, advisor: string | null, tips: Record<string, number> = {}) {
  await page.addInitScript(({ game, turn, hints }) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn, names: ['Ada'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify(hints));
  }, { game, turn, hints: hintsFor(advisor, tips) });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
  await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; }), { timeout: 90_000 }).toBe(turn);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

/** Your cities no enemy military unit is within 6 tiles of (the advisor teaches only there: advisorDiscovery.ts `safe`). */
const safeCities = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
  const teamOf = (o: number) => v.players.find((p) => p.id === o)?.team;
  const hostile = (o: number) => { const t = teamOf(o); if (t === undefined) return true; return v.diplomacy?.relations.find((r) => (r.a === v.team && r.b === t) || (r.b === v.team && r.a === t))?.state === 'War'; };
  const dist = (a: { q: number; r: number }, b: { q: number; r: number }) => (Math.abs(a.q - b.q) + Math.abs(a.r - b.r) + Math.abs(a.q + a.r - b.q - b.r)) / 2;
  return v.cities.filter((c) => c.owner === v.me && !v.units.some((u) => u.military && hostile(u.owner) && dist(u.pos, c.pos) <= 6)).map((c) => c.id);
});

/** The save opens on "Answer this first" (Lucerne under attack): set it aside for the turn so the lesson under test can show. */
async function skipAnswers(page: Page) {
  const card = page.getByTestId('advisor');
  await expect(card).toBeVisible({ timeout: 20_000 });
  for (let i = 0; i < 4 && ((await card.getAttribute('data-advisor-id')) ?? '').startsWith('answer:'); i++) {
    const id = await card.getAttribute('data-advisor-id');
    await card.getByRole('button', { name: 'Not now' }).tap();
    await expect.poll(async () => (await card.count()) ? card.getAttribute('data-advisor-id') : null).not.toBe(id);
  }
}

/** Take back this turn's build orders and automation for a city, so a lesson that waits for an undecided city can show. */
const freeCity = (page: Page, id: number) => page.evaluate((id) => {
  const store = (window as unknown as GameWindow).legatum, s = store.getState(), views = s.views!.slice(), v = views[s.seat]!;
  views[s.seat] = { ...v, cities: v.cities.map((c) => (c.id === id ? { ...c, detail: { ...c.detail!, build_automation: null } } : c)) } as typeof v;
  const orders = s.orders.slice();
  orders[s.seat] = (orders[s.seat] ?? []).filter((o) => !((o.type === 'SetProduction' || o.type === 'SetProductionQueue' || o.type === 'SetCityAutomation') && o.city === id));
  store.setState({ views, orders });
}, id);

/** In the shell the advisor's step docks in the aim tray's foot (never the desktop placement card), with no Turn off. */
async function dockedIn(card: ReturnType<Page['locator']>, tray: ReturnType<Page['locator']>) {
  await expect(card).not.toHaveClass(/in-placement/);
  await expect.poll(async () => {
    const c = await card.boundingBox(), t = await tray.boundingBox();
    return !!c && !!t && c.x >= t.x - 1 && c.y >= t.y - 1 && c.x + c.width <= t.x + t.width + 1 && c.y + c.height <= t.y + t.height + 1;
  }, { message: 'the advisor card sits inside the aim tray' }).toBe(true);
  await expect(card.getByRole('button', { name: 'Turn off' }).filter({ visible: true })).toHaveCount(0);
}

/** The advisor's ring sits on `target`: its centre inside the target, and nothing covers the target there. */
async function ringedOn(page: Page, target: ReturnType<Page['locator']>) {
  const ring = page.getByTestId('advisor-ring');
  await expect(ring).toBeVisible({ timeout: 20_000 });
  await expect.poll(async () => {
    const r = await ring.boundingBox(), t = await target.boundingBox();
    if (!r || !t) return false;
    const x = r.x + r.width / 2, y = r.y + r.height / 2;
    return x >= t.x - 1 && x <= t.x + t.width + 1 && y >= t.y - 1 && y <= t.y + t.height + 1;
  }, { message: 'the ring centres on the target', timeout: 10_000 }).toBe(true);
  const box = (await target.boundingBox())!;
  expect(await target.evaluate((el, { x, y }) => { const top = document.elementFromPoint(x, y); return !!top && (el === top || el.contains(top)); },
    { x: box.x + box.width / 2, y: box.y + box.height / 2 }), 'nothing covers the ringed control').toBe(true);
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
    const munich = await cityId(page, 'Munich');
    await select(page, munich);
    const tray = page.getByTestId('city-look');
    await expect(tray).toBeVisible();
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'look');
    // Not the old sheet: no dialog box.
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
    await expect(tray.getByTestId('look-no-war')).toHaveText(/^You can't declare War on an ally\.\s*Why ›$/);
    // The line stays at text height: the Why tip's hit area does not stretch it.
    expect((await tray.getByTestId('look-no-war').boundingBox())!.height).toBeLessThanOrEqual(36);
    // No War with an ally: no "move it closer", and no captor's take.
    await expect(tray.getByTestId('look-too-far')).toHaveCount(0);
    await expect(tray.getByTestId('look-bounty')).toHaveCount(0);
    // The owner line is whole at 320 (it wraps rather than cut off).
    expect(await tray.locator('.m-look-owner > span').first().evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
    await expect(tray.locator('.m-look-owner')).toContainText('Switzerland · AI 2');
    await expect(tray.getByTestId('look-war')).toHaveCount(0);
    expect(await fits(page, '[data-testid="city-look"]')).toEqual([]);
    await shot(page, info, size, 'ally-tray');
    await tapClear(page, 'city-look-close', tray);
    await expect(tray).toHaveCount(0);
  });

  test('a rival\'s city where War is open: the captor\'s take, then its race facts, an original capital\'s 1 VP a tap from the rule', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openLate(page);
    // A rival city of an empire you are at War with (or could declare War on), as a Swiss city reads, and made an
    // original capital in the view the UI draws.
    const id = await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), views = s.views!.slice(), v = views[s.seat]!;
      const teamOf = (owner: number) => v.players.find((p) => p.id === owner)?.team;
      const state = (team: number | undefined) => v.diplomacy?.relations.find((r) => (r.a === v.team && r.b === team) || (r.b === v.team && r.a === team))?.state;
      const rival = v.cities.find((c) => c.visible && c.owner !== v.me && c.owner >= 0 && teamOf(c.owner) !== v.team && state(teamOf(c.owner)) === 'War')!;
      views[s.seat] = { ...v, cities: v.cities.map((c) => (c.id === rival.id ? { ...c, capture_bounty: 240, original_capital: true, original_capital_of: c.owner } : c)) };
      store.setState({ views });
      return rival.id;
    });
    await select(page, id);
    const tray = page.getByTestId('city-look');
    await expect(tray).toBeVisible();
    await expect(tray.getByTestId('look-bounty')).toHaveText('+240 if taken');
    // The one line: an original capital's VP, its full rule a tap away.
    const capital = tray.getByTestId('look-capital');
    await expect(capital).toContainText('Original capital: hold it for 1 VP');
    await capital.locator('.m-look-why').tap();
    await expect(page.locator('.tip-bubble:visible').filter({ hasText: /VP/ }).first()).toBeVisible();
    expect(await fits(page, '[data-testid="city-look"]')).toEqual([]);
    expect(await small(page, '[data-testid="city-look"]')).toEqual([]);
    await shot(page, info, size, 'rival-capital');
  });

  test('the city page razes a captured city after a confirm that lists its losses, and an original capital says it can\'t be razed', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openLate(page);
    const basel = await cityId(page, 'Basel');
    await captured(page, basel);
    await select(page, basel);
    // The tray says what is waiting: keep or raze, on its page.
    await expect(page.getByTestId('city-captured-status')).toHaveText('Captured: keep or raze on its page ›');
    await page.getByTestId('city-captured-status').getByRole('button').tap();
    const sheet = page.getByTestId('city-page');
    await expect(sheet).toBeVisible();
    // No heading over the single Raze row; its row says how long and what it pays.
    await expect(sheet.locator('h3', { hasText: /^Raze$/ })).toHaveCount(0);
    await expect(sheet.getByTestId('city-raze-row')).toContainText(/Gone in \d+ turns? · \+\d+ Gold a turn/);
    await tapClear(page, 'city-raze-row', sheet);
    const ask = sheet.getByTestId('raze-confirm');
    await expect(ask).toBeVisible();
    await expect(sheet.getByTestId('raze-keep')).toBeFocused();
    // One consequence line, then one line of numbers.
    await expect(ask.locator('.m-raze-q')).toHaveText(/^Raze Basel\? (It loses 1 population a turn and is destroyed in \d+ turns?|It is destroyed at the end of this turn)\.$/);
    await expect(ask.locator('.m-raze-loses')).toHaveText(/\+\d+ Gold in all\.$/);
    await expect(ask).not.toContainText('Turning Raze off');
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
    await expect(sheet.getByTestId('city-raze-never')).toContainText('An original capital is never razed or burnt.');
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
    await expect(sheet.getByTestId('city-banked')).toContainText(/Library: 20 of \d+ kept/);
    // A standing fact, so quiet: alarm is for a city under attack.
    await expect(sheet.getByTestId('city-bounty')).toContainText('A captor takes about 180 Gold');
    await expect(sheet.getByTestId('city-bounty').locator('.m-row')).not.toHaveClass(/alarm/);
    await expect(sheet.getByTestId('city-bounty')).toContainText(/Its share of your treasury|Doubled: it is your capital/);
    // No "One per empire" section: the locked wonders close the World wonders group, folded into one row; a tap lists
    // each with what it needs.
    await expect(sheet.getByTestId('city-page-once')).toHaveCount(0);
    const wonders = sheet.locator('section[aria-label="World wonders"]');
    await expect(wonders.getByTestId('city-page-locked')).toHaveCount(1);
    await tapClear(page, 'city-page-locked', sheet);
    await expect(sheet.getByTestId('wonder-locked').first()).toBeVisible();
    expect(await sheet.getByTestId('wonder-locked').count()).toBeGreaterThan(0);
    expect(await fits(page, '[data-testid="city-page"]')).toEqual([]);
    expect(await small(page, '[data-testid="city-page"]')).toEqual([]);
    await sheet.getByTestId('wonder-locked').first().scrollIntoViewIfNeeded();
    await shot(page, info, size, 'locked-wonders');
    // Cities › (under Built) opens the Cities list.
    await expect(sheet.getByTestId('city-page-compare')).toHaveText('Cities ›');
    await tapClear(page, 'city-page-compare', sheet);
    await expect(page.getByTestId('empire-list')).toBeVisible();
    await expect(sheet).toHaveCount(0);
  });

  test('a lost wonder race is named in the tray with a queue waiting behind it, and Resume answers it (#2883)', async ({ page }, info) => {
    await openLate(page);
    const id = (await safeCities(page))[0]!;
    const lose = (queued: boolean) => page.evaluate(({ id, queued }) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      const rival = v.players.find((p) => p.faction === 'Byzantium')!;
      const views = [...s.views!];
      views[s.seat] = { ...v, diplomacy: { ...v.diplomacy, met: [...new Set([...(v.diplomacy.met ?? []), rival.team])] }, cities: v.cities.map((c) => c.id !== id || !c.detail ? c : { ...c, detail: { ...c.detail,
        producing: null, production_stored: 0, production_queue: queued ? [c.detail.options.find((o) => o.item.kind === 'Unit' && !o.resource_blocker)!.item] : [],
        wonder_lost: { turn: v.turn - 1, winner: rival.id, building: 'MaribDam', production: 140, gold: 70 } } }) };
      const orders = [...s.orders];
      orders[s.seat] = (orders[s.seat] ?? []).filter((o) => !('city' in o) || o.city !== id);
      s.set({ views, orders });
      s.select({ kind: 'city', id }, true);
    }, { id, queued });

    await lose(true);
    const line = page.getByTestId('city-race-lost');
    await expect(line).toContainText('Marib Dam lost to Byzantium');
    await expect(page.getByTestId('city-now')).toContainText('Waiting');
    expect(await fits(page, '[data-testid="city-tray"]')).toEqual([]);
    expect((await page.getByTestId('city-tray').boundingBox())!.height).toBeLessThanOrEqual(252);
    await info.attach('race lost, queue waiting', { body: await page.screenshot(), contentType: 'image/png' });
    // Resume keeps its size beside the line, and a tap up to 8 px above or below it is still Resume, not City or ×.
    const resume = page.getByTestId('race-lost-resume');
    expect(await resume.evaluate((el) => {
      const r = el.getBoundingClientRect(), x = r.x + r.width / 2;
      return [r.top - 8, r.top + r.height / 2, r.bottom + 7].map((y) => el.contains(document.elementFromPoint(x, y)));
    })).toEqual([true, true, true]);
    // A purchase ordered this turn takes the line, so its Cancel stays in reach.
    const purchase = (on: boolean) => page.evaluate(({ id, on }) => {
      const s = (window as unknown as GameWindow).legatum.getState(), orders = [...s.orders];
      const mine = (orders[s.seat] ?? []).filter((o) => o.type !== 'BuyItem');
      orders[s.seat] = on ? [...mine, { type: 'BuyItem', city: id, item: { kind: 'Building', building: 'Forge' } }] : mine;
      s.set({ orders });
    }, { id, on });
    await purchase(true);
    await expect(page.getByTestId('pending-purchase')).toContainText('Buying Forge');
    await expect(line).toHaveCount(0);
    await purchase(false);
    await resume.tap();
    await expect(line).toHaveCount(0);
    await expect(page.getByTestId('city-now')).not.toContainText('Waiting');

    await lose(false);
    // The title asks for the choice, so the line only says why.
    await expect(line).toHaveText('Marib Dam lost to Byzantium');
    await expect(page.getByTestId('city-tray-title')).toHaveText(/^Choose what .+ builds$/);
    await expect(page.getByTestId('race-lost-resume')).toHaveCount(0);
    expect(await fits(page, '[data-testid="city-tray"]')).toEqual([]);
    await info.attach('race lost, nothing queued', { body: await page.screenshot(), contentType: 'image/png' });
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

    // Compare: the first costly building card that more than one city can make (Zürich: a Forge or University).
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
    // Its row names what it becomes, so the price on its button reads as a buy.
    const row = list.locator('li:has([data-testid="list-upgrade"]:not(:disabled))').first();
    await expect(row.getByTestId('list-upgrade-to')).not.toHaveText('');
    await expect(row.locator('.m-row-text small')).toContainText(/ · To \S/);
    expect(await fits(page, '[data-testid="empire-list"]')).toEqual([]);
    // A tapped tab is drawn a little smaller until its press animation ends.
    await expect.poll(() => small(page, '[data-testid="empire-list"]')).toEqual([]);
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

  test('with the advisor on, Improve your tiles walks a Farm through its tile aim: Build, the marked tile, then Build', async ({ page }, info) => {
    test.setTimeout(180_000);
    await openLate(page, 'p892-race-panel-t203', '203', 'tileImprovements');
    await skipAnswers(page);
    // A city the advisor teaches in (no enemy near) with at least two free Farm tiles.
    const safe = await safeCities(page);
    const thun = await page.evaluate((safe) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      return v.cities.find((c) => safe.includes(c.id) && (c.detail?.options.filter((o) => o.item.kind === 'Improvement' && o.item.improvement === 'Farm' && o.improvement && !o.improvement.resource && !o.improvement.repair).length ?? 0) >= 2)?.id ?? null;
    }, safe);
    expect(thun, 'a safe city with two free Farm tiles').not.toBeNull();
    await freeCity(page, thun!);
    // Thun has nothing to build, and its nearest free Farm tile is the first improvement it offers (the lesson's pick).
    await page.evaluate((id) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), views = s.views!.slice(), v = views[s.seat]!;
      const dist = (a: { q: number; r: number }, b: { q: number; r: number }) => (Math.abs(a.q - b.q) + Math.abs(a.r - b.r) + Math.abs(a.q + a.r - b.q - b.r)) / 2;
      views[s.seat] = { ...v, cities: v.cities.map((c) => {
        if (c.id !== id) return c;
        const farm = (o: NonNullable<typeof c.detail>["options"][number]) => o.item.kind === 'Improvement' && o.item.improvement === 'Farm' && !!o.improvement && !o.improvement.resource && !o.improvement.repair;
        const farms = c.detail!.options.filter(farm).sort((a, b) => dist(c.pos, (a.item as { tile: { q: number; r: number } }).tile) - dist(c.pos, (b.item as { tile: { q: number; r: number } }).tile));
        const rest = c.detail!.options.filter((o) => !farms.includes(o)).map((o) => (o.item.kind === 'Improvement' ? { ...o, turns: -1 } : o));
        return { ...c, detail: { ...c.detail!, producing: null, production_queue: [], options: [...farms, ...rest] } };
      }) };
      store.setState({ views });
    }, thun);
    await select(page, thun!);
    const card = page.locator('[data-testid="advisor"][data-advisor-id="tileImprovements"]');
    await expect(card).toBeVisible({ timeout: 20_000 });
    await expect(card).toContainText(/Step 1 of 2\s*Tap Farm/);
    const farmCard = page.getByTestId('city-tray').locator('[data-testid="build-card"][data-item^="i:Farm"]');
    await ringedOn(page, farmCard);
    await farmCard.tap();
    const detail = page.getByTestId('build-detail');
    await ringedOn(page, detail.locator('[data-advisor-action="build"]'));
    await detail.locator('[data-advisor-action="build"]').tap();
    // The tile aim is open: the lesson stays, on its marked tile.
    const aim = page.getByTestId('city-placement');
    await expect(aim).toBeVisible();
    await expect(card).toContainText('Tap the marked tile.');
    await dockedIn(card, aim);
    await expect(page.locator('.advisor-ring.map-target')).toBeVisible({ timeout: 10_000 });
    await page.waitForTimeout(800);
    const at = await page.evaluate((id) => {
      const w = window as unknown as GameWindow, s = w.legatum.getState(), v = s.views![s.seat];
      const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
      const o = v.cities.find((c) => c.id === id)!.detail!.options[0]!;
      const p = w.legatumMap.toScreen((o.item as { tile: { q: number; r: number } }).tile);
      return { x: Math.round(p.x + b.left), y: Math.round(p.y + b.top), tile: (o.item as { tile: { q: number; r: number } }).tile };
    }, thun);
    // The ring is on that tile.
    const ring = (await page.locator('.advisor-ring.map-target').boundingBox())!;
    expect(Math.abs(ring.x + ring.width / 2 - at.x)).toBeLessThan(ring.width / 2);
    expect(Math.abs(ring.y + ring.height / 2 - at.y)).toBeLessThan(ring.height / 2);
    await shot(page, info, size, 'advisor-improvement-tile');
    await page.touchscreen.tap(at.x, at.y);
    await expect(card).toContainText('Tap Build.');
    await dockedIn(card, aim);
    await ringedOn(page, aim.getByTestId('aim-confirm'));
    await shot(page, info, size, 'advisor-improvement-build');
    await aim.getByTestId('aim-confirm').tap();
    await expect(aim).toHaveCount(0);
    await expect.poll(async () => (await orders(page)).find((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === thun))
      .toMatchObject({ city: thun });
  });

  test('with the advisor on, a world wonder\'s site is taught in the aim tray: the Grand Canal\'s marked tile, then Build, no Turn off', async ({ page }, info) => {
    test.setTimeout(180_000);
    await openLate(page, 'p892-race-panel-t203', '203', 'none');
    await skipAnswers(page);
    // A safe city that can build the Grand Canal, offered only it (wonder-placement.spec.ts's way), so the advisor's pick is
    // the wonder and its site.
    const safe = await safeCities(page);
    const city = await page.evaluate((safe) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      return v.cities.find((c) => safe.includes(c.id) && c.detail?.options.some((o) => o.item.kind === 'Wonder' && o.item.building === 'GrandCanal'))?.id ?? null;
    }, safe);
    expect(city, 'a safe city that can build the Grand Canal').not.toBeNull();
    await freeCity(page, city!);
    await page.evaluate((id) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), views = s.views!.slice(), v = views[s.seat]!;
      views[s.seat] = { ...v, cities: v.cities.map((c) => c.id !== id ? c : { ...c, detail: { ...c.detail!, producing: null, production_queue: [],
        options: c.detail!.options.filter((o) => o.item.kind === 'Wonder' && o.item.building === 'GrandCanal') } }) };
      store.setState({ views });
    }, city);
    await select(page, city!);
    const card = page.locator(`[data-testid="advisor"][data-advisor-id="city:${city}"]`);
    await expect(card).toBeVisible({ timeout: 20_000 });
    const canal = page.getByTestId('city-tray').locator('[data-testid="build-card"][data-item^="w:GrandCanal"]').first();
    await ringedOn(page, canal);
    await canal.tap();
    const detail = page.getByTestId('build-detail');
    await ringedOn(page, detail.locator('[data-advisor-action="build"]'));
    await detail.locator('[data-advisor-action="build"]').tap();
    // The site aim: the step docks in the aim tray's foot, never the desktop placement card, and the ring is on a site.
    const aim = page.getByTestId('city-placement');
    await expect(aim).toBeVisible();
    await expect(aim.getByTestId('aim-title')).toHaveText(/Grand Canal/);
    await expect(card).toContainText('Tap the marked tile.');
    await dockedIn(card, aim);
    const ring = page.locator('.advisor-ring.map-target');
    await expect(ring).toBeVisible({ timeout: 10_000 });
    await page.waitForTimeout(800);
    await shot(page, info, size, 'advisor-wonder-site');
    const r = (await ring.boundingBox())!;
    await page.touchscreen.tap(Math.round(r.x + r.width / 2), Math.round(r.y + r.height / 2));
    await expect(card).toContainText('Tap Build.');
    await dockedIn(card, aim);
    await ringedOn(page, aim.getByTestId('aim-confirm'));
    await shot(page, info, size, 'advisor-wonder-build');
    await aim.getByTestId('aim-confirm').tap();
    await expect(aim).toHaveCount(0);
    await expect.poll(async () => (await orders(page)).find((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city))
      .toMatchObject({ city });
  });

  test('with the advisor on, Byzantium\'s Buy a city rings Buy in the rival city tray, with no sheet opened', async ({ page }, info) => {
    test.setTimeout(150_000);
    const fx = buyCityState('buyer');
    await openFixture(page, coreFixture(fx.state), fx.turn, 'none', { buy: fx.turn });
    await select(page, fx.pylos);
    const look = page.locator('.m-look');
    await expect(look).toBeVisible();
    await expect(page.locator('[data-testid="advisor"][data-advisor-id="tip:buy"]')).toBeVisible({ timeout: 20_000 });
    await ringedOn(page, look.locator('[data-testid="buy-city-offer"]'));
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'look');
    await expect(page.locator('[data-testid="city-page"]')).toHaveCount(0);
    await shot(page, info, size, 'advisor-buy-city');
  });

  test('with the advisor on, Automate is rung on the city page it opens', async ({ page }) => {
    test.setTimeout(180_000);
    // A mature empire's city of 4 or more.
    await openLate(page, 'p892-race-panel-t203', '203', 'cityAutomation');
    await skipAnswers(page);
    const safe = await safeCities(page);
    const big = await page.evaluate((safe) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      return v.cities.find((c) => safe.includes(c.id) && c.population >= 4 && c.detail && c.detail.resistance === 0 && c.occupation_lock == null)?.id ?? null;
    }, safe);
    expect(big, 'a safe city of 4 or more').not.toBeNull();
    await freeCity(page, big!);
    await select(page, big!);
    await expect(page.locator('[data-testid="advisor"][data-advisor-id="cityAutomation"]')).toBeVisible({ timeout: 20_000 });
    await expect(page.getByTestId('city-page')).toBeVisible({ timeout: 10_000 });
    await ringedOn(page, page.getByTestId('city-page').locator('[data-advisor-target="automate"]'));
  });

  test('with the advisor on, Buy a tile is rung on the city page it opens', async ({ page }) => {
    test.setTimeout(180_000);
    await openLate(page, 'p892-race-panel-t203', '203', 'none', { 'resource:Iron': 203 });
    await skipAnswers(page);
    // The empire is short of Iron and a city can buy an Iron tile (phone-tile-aim.spec.ts's way).
    const id = await page.evaluate(() => {
      const g = (window as unknown as GameWindow).legatum, s = g.getState(), v = structuredClone(s.views![s.seat]);
      const city = v.cities.find((c) => c.owner === v.me && (c.detail?.buyable_tiles?.length ?? 0) > 0 && !c.detail?.buy_tile_blocker)!;
      const t = city.detail!.buyable_tiles[0]!;
      const r = t.tile.r, idx = r * v.width + (t.tile.q + Math.floor(r / 2));
      v.tiles[idx] = { ...v.tiles[idx]!, resource: 'Iron', owner: null };
      v.economy = { ...v.economy, gold: Math.max(v.economy.gold, t.price + 100) };
      v.supply = [{ resource: 'Iron', revealed_by: 'BronzeWorking', revealed: true, supplied: { total: 0, parts: [] }, used: { total: 0, parts: [] }, spare: 0 } as unknown as NonNullable<typeof v.supply>[number]];
      city.detail = { ...city.detail!, buyable_tiles: [t] };
      for (const c of v.cities) if (c.id !== city.id && c.detail) c.detail = { ...c.detail, buyable_tiles: [] };
      v.tiles[idx] = { ...v.tiles[idx]!, explored: true } as typeof v.tiles[number];
      const orders = s.orders.slice();
      orders[s.seat] = (orders[s.seat] ?? []).filter((o) => !((o.type === 'BuyTile' || o.type === 'BuyItem') && o.city === city.id));
      g.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)), orders });
      return city.id;
    });
    await select(page, id);
    const card = page.locator('[data-testid="advisor"][data-advisor-id="tip:resource:Iron"]');
    await expect(card).toBeVisible({ timeout: 20_000 });
    await expect(page.getByTestId('city-page')).toBeVisible({ timeout: 10_000 });
    await ringedOn(page, page.getByTestId('city-page').locator('[data-advisor-target="buyTile"]'));
  });

  test('with the advisor on, Egypt\'s Grow instead is rung on the city page it opens', async ({ page }) => {
    test.setTimeout(150_000);
    const f = goalCitiesFixture('egyptIdle');
    const c = f.fixture.cities.find((x) => x.id === f.c)!;
    c.population = 2;
    // Nothing to spend: the fixture's 300 Gold brings up the Spend your Gold tip, which rightly goes before a lesson.
    f.fixture.players[0]!.gold = 0;
    await openFixture(page, coreFixture(f.fixture), f.fixture.turn, 'egyptGrow');
    await select(page, f.c);
    await expect(page.locator('[data-testid="advisor"][data-advisor-id="egyptGrow"]')).toBeVisible({ timeout: 20_000 });
    await expect(page.getByTestId('city-page')).toBeVisible({ timeout: 10_000 });
    await ringedOn(page, page.getByTestId('city-page').locator('[data-advisor-target="egyptGrow"]'));
  });
});
