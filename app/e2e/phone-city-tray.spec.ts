// The phone shell's city tray, build detail and city page (docs/design/phone-native/02-spec.md, section 8; issue 2060).
// Your city's tray leaves at least half the map clear at 390 px and stays within 252 px, in its tallest real state too
// (a build, a queue and the advisor's line): its name and yields, what it makes and what follows, and a sideways strip of
// build cards. A card opens the build's detail: Build is the filled button while the city is idle, + Queue while it is
// busy. The quiet City link opens the city page: 44 px rows in the sheet's language, nothing sideways, no tracked
// capitals.
import { devices, type Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { openGame, readSaveFile, seedSave } from './autosave';
import { setMapSeed } from './mapSeed';
import { fromOffset, within } from '../src/hex';
import { coreFixture } from '../src/test/coreFixture';
import { createState, idxOf, makeStandardSetup, refreshVision, spawnUnit } from '../src/test/fixtureEngine';
import { expectGameTurn, type GameWindow } from './tour/helpers';

// The 390 px column is the gate (half the map clear with a city's tray up); 320 px may fall at most 8 points below it.
const SIZES = [{ width: 390, height: 664, clear: 50 }, { width: 320, height: 568, clear: 42 }] as const;
const save = () => readSaveFile('p892-race-panel-t203.current.legatum.gz');

/** The shell's chrome over the map (as mobile-shell.spec.ts measures it). */
const CHROME = '.m-fl, .m-extras .stat, .m-mini, [data-testid="advisor"], .map-lenses, .m-tools > .ping-row, .map-touch-card';
/** The share of the screen under no chrome, in percent: the union of the chrome's boxes, counted on a 2 px grid. */
const clearMap = (page: Page) => page.evaluate((selector) => {
  const W = innerWidth, H = innerHeight, cell = 2, cols = Math.ceil(W / cell), rows = Math.ceil(H / cell);
  const covered = new Uint8Array(cols * rows);
  for (const el of document.querySelectorAll<HTMLElement>(selector)) {
    const style = getComputedStyle(el);
    if (style.display === 'none' || style.visibility === 'hidden') continue;
    const r = el.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) continue;
    for (let y = Math.max(0, Math.floor(r.top / cell)); y < Math.min(rows, Math.ceil(r.bottom / cell)); y++)
      for (let x = Math.max(0, Math.floor(r.left / cell)); x < Math.min(cols, Math.ceil(r.right / cell)); x++) covered[y * cols + x] = 1;
  }
  return 100 - (covered.reduce((n, c) => n + c, 0) * 100) / covered.length;
}, CHROME);

/** Ink-filled controls that act: an enabled filled button or orb, or the Next decision pill. */
const filled = (page: Page) => page.locator('.m-btn.pri:visible:not(:disabled), .m-orb.pri:visible:not(:disabled), .m-next:visible:not(.quiet)').count();

/** No tracked capitals anywhere inside. */
const untracked = (page: Page, selector: string) => page.evaluate((selector) => {
  const root = document.querySelector(selector)!;
  return [root, ...root.querySelectorAll('*')].filter((el) => {
    const cs = getComputedStyle(el);
    return cs.textTransform === 'uppercase' || (parseFloat(cs.letterSpacing) || 0) > 0.5;
  }).map((el) => el.textContent?.slice(0, 30));
}, selector);

/** The ceiling on the city tray's height (spec section 4). */
const TRAY_MAX = 252;

/**
 * Nothing inside scrolls sideways or runs past the screen's edge (the tray's card strip is the one sideways list), and no
 * text in a build card or a stat tile is wider than its box (spilled past it, or cut off with an ellipsis).
 */
const sideways = (page: Page, selector: string) => page.evaluate((selector) => {
  const root = document.querySelector(selector)!;
  const loose = [root, ...root.querySelectorAll<HTMLElement>('*')].filter((el) => {
    if (el.closest('.m-bcards')) return false;
    const cs = getComputedStyle(el), r = el.getBoundingClientRect();
    return (/(auto|scroll)/.test(cs.overflowX) && el.scrollWidth > el.clientWidth + 1) || (r.width > 0 && (r.right > innerWidth + 1 || r.left < -1));
  }).map((el) => el.className || el.tagName);
  const spilled = [...root.querySelectorAll<HTMLElement>('.m-bcard, .m-tile')].flatMap((box) => {
    const b = box.getBoundingClientRect();
    return [...box.querySelectorAll<HTMLElement>('*')].filter((el) => {
      const r = el.getBoundingClientRect(), cs = getComputedStyle(el);
      if (!r.width || cs.position === 'absolute' || el.classList.contains('m-sr')) return false;
      // Cut off: spilled past the box, or clipped by an ellipsis or a line clamp.
      return r.right > b.right + 1 || r.left < b.left - 1 || (cs.overflowX !== 'visible' && (el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1));
    }).map((el) => `${box.dataset.item ?? 'tile'}: "${el.textContent?.trim().slice(0, 24)}" cut off or wider than its box`);
  });
  return [...loose, ...spilled].concat(document.documentElement.scrollWidth > innerWidth ? ['document'] : []);
}, selector);

/** The city tray's height, the clear map and whether the advisor's line sits in its foot. */
const trayState = (page: Page) => page.evaluate(() => ({
  height: document.querySelector('[data-testid="city-tray"]')?.getBoundingClientRect().height ?? 0,
  advisor: !!document.querySelector('.advisor-card:not(.welcome, .in-dialog, .in-placement)'),
}));

const cityState = (page: Page, id: number) => page.evaluate((id) => {
  const s = (window as unknown as GameWindow).legatum.getState(), orders = s.orders[s.seat] ?? [];
  const pending = orders.find((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === id);
  const queue = pending?.type === 'SetProductionQueue' ? pending.queue : pending?.type === 'SetProduction' ? [pending.item] : [];
  return { selection: s.selection, queue: queue.map((i) => JSON.stringify(i)), automation: orders.flatMap((o) => (o.type === 'SetCityAutomation' && o.city === id ? [o.focus] : []))[0] };
}, id);

const selectCity = (page: Page, nth = 0) => page.evaluate((nth) => {
  const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = s.views![s.seat];
  const own = v.cities.filter((c) => c.owner === v.me);
  const city = own[Math.min(nth, own.length - 1)]!;
  s.select({ kind: 'city', id: city.id }, true);
  return city.id;
}, nth);

async function startTurnOne(page: Page, advisor = false) {
  await page.addInitScript((advisor) => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: advisor, seen: advisor ? ['welcome'] : [] })), advisor);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^(Single Player|New game)/ }).tap();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 60_000 });
}

async function openLate(page: Page) {
  await seedSave(page, save());
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
  await expect(page.getByTestId('turn-number')).toHaveText('203', { timeout: 90_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`City tray at ${size.width}×${size.height}`, () => {
  test.use({ viewport: { width: size.width, height: size.height }, hasTouch: true, isMobile: true });

  test('a new city asks for its build, leaves the map clear, and a card opens its detail where Build and + Queue order it', async ({ page }) => {
    test.setTimeout(150_000);
    await startTurnOne(page);
    const id = await selectCity(page);
    const tray = page.getByTestId('city-tray');
    await expect(tray).toBeVisible();
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'city');
    // Nothing competes with the one question.
    await expect(page.getByTestId('city-tray-title')).toHaveText(/^Choose what \S.* builds$/);
    await expect(page.getByTestId('city-now')).toHaveCount(0);
    await expect(tray.getByTestId('city-stat-food')).toBeVisible();
    await expect(tray.getByTestId('city-stat-production')).toBeVisible();
    // A tray, not a dialog; the map keeps at least half the screen.
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    await expect.poll(() => clearMap(page), { message: 'clear map with the city tray up' }).toBeGreaterThanOrEqual(size.clear);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    expect(await untracked(page, '[data-testid="city-tray"]')).toEqual([]);
    expect(await sideways(page, '[data-testid="city-tray"]')).toEqual([]);
    expect((await trayState(page)).height, 'the tray stays short').toBeLessThanOrEqual(TRAY_MAX);

    // The first ready card opens the build's detail: with the city idle, Build is the one filled button.
    const card = tray.locator('[data-advisor-build]:not([data-unavailable]):not(.blocked)').first();
    await card.tap();
    const detail = page.getByTestId('build-detail');
    await expect(detail).toBeVisible();
    const name = (await detail.locator('h2').innerText()).trim();
    await expect(detail.getByTestId('build-now')).toHaveClass(/\bpri\b/);
    expect(await filled(page)).toBe(1);
    await expect(detail.getByTestId('build-queue')).not.toHaveClass(/\bpri\b/);
    expect(await untracked(page, '[data-testid="build-detail"]')).toEqual([]);
    expect(await sideways(page, '[data-testid="build-detail"]')).toEqual([]);
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    // Back returns to the tray without ordering anything.
    await detail.getByTestId('build-detail-back').tap();
    await expect(tray).toBeVisible();
    expect((await cityState(page, id)).queue).toEqual([]);

    // Build sets the city's production.
    await tray.locator('[data-advisor-build]:not([data-unavailable]):not(.blocked)').first().tap();
    await detail.getByTestId('build-now').tap();
    await expect.poll(async () => (await cityState(page, id)).queue.length).toBe(1);
    // Build moves on to the next decision (on turn 1, Research, the shell's Research page): put it away and come back to the city.
    const research = page.getByTestId('research-page');
    await research.waitFor({ timeout: 10_000 }).catch(() => {});
    if (await research.count()) { await research.getByTestId('research-done').tap(); await expect(research).toHaveCount(0); }
    await selectCity(page);
    await expect(page.getByTestId('city-now')).toContainText(name);
    await expect(page.getByTestId('city-tray-title')).not.toHaveText(/^Choose/);

    // What it makes leaves the strip. Another card's detail: the city is busy, so + Queue is the filled button and Build
    // now (which sets the work aside) is quiet.
    await expect(tray.locator(`[data-advisor-build][data-name="${name}"]`)).toHaveCount(0);
    const second = tray.locator('[data-advisor-build]:not([data-unavailable]):not(.blocked)').first();
    await second.tap();
    const queued = (await detail.locator('h2').innerText()).trim();
    await expect(detail.getByTestId('build-queue')).toHaveClass(/\bpri\b/);
    await expect(detail.getByTestId('build-now')).not.toHaveClass(/\bpri\b/);
    await expect(detail.getByTestId('build-now')).toHaveText('Build now');
    expect(await filled(page)).toBe(1);
    await detail.getByTestId('build-queue').tap();
    await expect.poll(async () => (await cityState(page, id)).queue.length).toBe(2);
    await expect(detail.getByTestId('build-queue')).toHaveText(/^Queued/);
    await detail.getByTestId('build-detail-back').tap();
    // What follows has its Queued strip card, so the now row's second line doesn't name it again (#2176); the queue
    // itself is managed on the page.
    await expect(tray.locator(`[data-testid="build-card"][data-name="${queued}"] .m-bcard-q`)).toHaveText('Queued');
    await expect(page.getByTestId('city-now-next')).not.toContainText('then ');
    await expect(tray).not.toContainText('Waiting in queue');
    await expect.poll(() => clearMap(page), { message: 'clear map with a build and a queue' }).toBeGreaterThanOrEqual(size.clear);
    expect((await trayState(page)).height, 'the tray with a build and a queue').toBeLessThanOrEqual(TRAY_MAX);

    // The City link opens the page; × closes it and the tray's × puts the city away.
    await page.getByTestId('city-tray-page').tap();
    const sheet = page.getByTestId('city-page');
    await expect(sheet).toBeVisible();
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    await expect(sheet.getByTestId('city-page-queue-row')).toContainText(queued);
    await sheet.getByTestId('city-page-close').tap();
    await expect(sheet).toHaveCount(0);
    await expect(tray).toBeVisible();
    await page.getByTestId('city-tray-close').tap();
    await expect(tray).toHaveCount(0);
    expect((await cityState(page, id)).selection).toBeNull();
  });

  test('the city page of a grown city: 44 px rows in the sheet language, nothing sideways, Automate, and a build row that opens its detail', async ({ page }) => {
    test.setTimeout(180_000);
    await openLate(page);
    const id = await selectCity(page, 1);
    const tray = page.getByTestId('city-tray');
    await expect(tray).toBeVisible();
    // Its tallest real state: a build and a queue behind it.
    if (!(await page.getByTestId('city-now').count())) {
      await tray.locator('[data-advisor-build]:not([data-unavailable]):not(.blocked)').first().tap();
      await page.getByTestId('build-now').tap();
    }
    if ((await cityState(page, id)).queue.length < 2) {
      await tray.locator('[data-advisor-build]:not([data-unavailable]):not(.blocked)').first().tap();
      await page.getByTestId('build-queue').tap();
      await page.getByTestId('build-detail-back').tap();
    }
    await expect(tray.locator('.m-bcard-q').first()).toBeVisible();
    await expect.poll(() => clearMap(page), { message: 'clear map with a grown city\'s tray up, a build and a queue' }).toBeGreaterThanOrEqual(size.clear);
    expect((await trayState(page)).height, 'the tray with a build and a queue').toBeLessThanOrEqual(TRAY_MAX);
    expect(await sideways(page, '[data-testid="city-tray"]')).toEqual([]);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    expect(await untracked(page, '[data-testid="city-tray"]')).toEqual([]);

    await page.getByTestId('city-tray-page').tap();
    const sheet = page.getByTestId('city-page');
    await expect(sheet).toBeVisible();
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    expect(await untracked(page, '[data-testid="city-page"]')).toEqual([]);
    expect(await sideways(page, '[data-testid="city-page"]')).toEqual([]);
    // No boxed tables: rows, not grids of cells.
    await expect(sheet.locator('table')).toHaveCount(0);
    // Every row and row button is a 44 px target or taller, measured once the page has risen into place.
    await sheet.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
    const short = await sheet.locator('.m-row, .m-qx').evaluateAll((els) => els.filter((e) => (e as HTMLElement).getBoundingClientRect().height > 0 && (e as HTMLElement).getBoundingClientRect().height < 44).map((e) => e.textContent?.slice(0, 30)));
    expect(short).toEqual([]);
    // Each queue button takes taps only where it is drawn, also once the page has scrolled (its tap area moves with it).
    const strays = await sheet.evaluate(async (root) => {
      const buttons = [...root.querySelectorAll<HTMLElement>('.m-qx')];
      let list: HTMLElement | null = buttons[0]?.parentElement ?? null;
      while (list && !(/(auto|scroll)/.test(getComputedStyle(list).overflowY) && list.scrollHeight > list.clientHeight)) list = list.parentElement;
      if (!list) return ['the city page does not scroll'];
      const found: string[] = [];
      for (const top of [0, 90]) {
        list.scrollTop = top;
        await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
        for (const b of buttons) {
          const r = b.getBoundingClientRect();
          for (let y = 0; y < innerHeight; y += 4) if ((y < r.top - 2 || y > r.bottom + 2) && b.contains(document.elementFromPoint(r.left + r.width / 2, y))) { found.push(`${b.getAttribute('aria-label')} at y ${y}, scrolled ${list.scrollTop}`); break; }
        }
      }
      list.scrollTop = 0;
      return found;
    });
    expect(strays).toEqual([]);
    await expect(sheet.getByTestId('city-defence')).toBeVisible();
    await expect(sheet.getByTestId('city-buildings')).toBeVisible();

    // Automate is a switch row.
    const automate = sheet.locator('[data-advisor-target="automate"]');
    await automate.scrollIntoViewIfNeeded();
    const before = (await automate.getAttribute('aria-checked')) === 'true';
    await automate.tap();
    await expect(automate).toHaveAttribute('aria-checked', String(!before));
    expect((await cityState(page, id)).automation ?? null).toBe(before ? null : 'Economy');
    await automate.tap();
    await expect(automate).toHaveAttribute('aria-checked', String(before));

    // A build row opens that build's detail in the tray.
    const row = sheet.locator('[data-advisor-build]:not([data-unavailable])').first();
    const key = await row.getAttribute('data-item');
    await row.scrollIntoViewIfNeeded();
    await row.tap();
    await expect(sheet).toHaveCount(0);
    await expect(page.getByTestId('build-detail')).toHaveAttribute('data-item', key!);
    expect(await filled(page)).toBeLessThanOrEqual(1);

    // The page's × closes it.
    await page.getByTestId('build-detail-back').tap();
    await page.getByTestId('city-tray-page').tap();
    await expect(sheet).toBeVisible();
    await sheet.getByTestId('city-page-close').tap();
    await expect(sheet).toHaveCount(0);
    await expect(tray).toBeVisible();
  });

  test('a build with five figures keeps each inside its tile (#2522)', async ({ page }) => {
    test.setTimeout(150_000);
    await openLate(page);
    await selectCity(page);
    await page.locator('[data-testid="build-card"][data-item="u:Cavalry"]').tap();
    const tiles = page.locator('.m-build-tiles .m-tile');
    await expect(tiles).toHaveCount(5);
    const spilled = await tiles.evaluateAll((els) => els.filter((el) => {
      const box = el.getBoundingClientRect(), figure = el.querySelector('.m-tile-num')!.getBoundingClientRect(), row = el.parentElement!.getBoundingClientRect();
      return figure.left < box.left || figure.right > box.right || box.right > row.right + 0.5;
    }).map((el) => el.textContent));
    expect(spilled).toEqual([]);
    // A Settler's four share one line, at 320 px too.
    await page.getByTestId('build-detail-back').tap();
    await page.locator('[data-testid="build-card"][data-item="u:Settler"]').tap();
    await expect(tiles).toHaveCount(4);
    expect(new Set(await tiles.evaluateAll((els) => els.map((el) => Math.round(el.getBoundingClientRect().top)))).size).toBe(1);
  });

  test('with the advisor on, its ring follows a card the strip has scrolled away, and the tray stays within its height', async ({ page }) => {
    test.setTimeout(180_000);
    await startTurnOne(page, true);
    await selectCity(page);
    const tray = page.getByTestId('city-tray'), ring = page.getByTestId('advisor-ring'), card = page.getByTestId('advisor');
    await expect(tray).toBeVisible();
    await expect(card).toContainText(/to see it\./, { timeout: 20_000 });
    await expect(ring).toBeVisible();
    expect((await trayState(page)).height, 'the tray with the advisor\'s line').toBeLessThanOrEqual(TRAY_MAX);
    await expect.poll(() => clearMap(page), { message: 'clear map with the advisor\'s line in the tray' }).toBeGreaterThanOrEqual(size.clear);
    // The advisor brings the card into view as the step arrives, the last time 600 ms after it (Advisor.tsx, AdvisorRing).
    await page.waitForTimeout(700);
    // Once the ringed card has been shown, scrolling the strip away belongs to the player (#2131 / #3237):
    // the ring hides instead of floating over another card or pulling the strip back, and returns when scrolled back.
    const item = await page.evaluate(() => {
      const el = document.querySelector<HTMLElement>('[data-testid="advisor-ring"]')!.getBoundingClientRect();
      const hit = [...document.querySelectorAll<HTMLElement>('[data-testid="build-card"]')].find((c) => {
        const r = c.getBoundingClientRect();
        return r.left >= el.left - 1 && r.right <= el.right + 1;
      });
      document.querySelector('.m-bcards')!.scrollLeft = 1e6;
      return hit?.dataset.item ?? null;
    });
    expect(item, 'the ring sits on a build card').not.toBeNull();
    await expect(ring).toHaveCount(0);
    // Past AdvisorRing's 500 ms retry window, the player's scroll still holds.
    await page.waitForTimeout(1_200);
    const scrolledAway = await page.evaluate((item) => {
      const r = document.querySelector(`[data-testid="build-card"][data-item="${item}"]`)!.getBoundingClientRect();
      return r.right <= 0;
    }, item);
    expect(scrolledAway, 'scrolling away after seeing the ring is not undone').toBe(true);
    await expect(ring).toHaveCount(0);
    // Scrolling back to the card restores the ring right on that card.
    await page.evaluate(() => { document.querySelector('.m-bcards')!.scrollLeft = 0; });
    await expect(ring).toBeVisible();
    const backOnItem = await page.evaluate((item) => {
      const el = document.querySelector<HTMLElement>('[data-testid="advisor-ring"]')?.getBoundingClientRect();
      const cardEl = document.querySelector<HTMLElement>(`[data-testid="build-card"][data-item="${item}"]`)?.getBoundingClientRect();
      return !!el && !!cardEl && cardEl.left >= el.left - 1 && cardEl.right <= el.right + 1;
    }, item);
    expect(backOnItem, 'the ring returns onto the same build card').toBe(true);
  });
});

test.describe('phone garrison second tap', () => {
  const { defaultBrowserType: _, ...phone } = devices['iPhone 13'];
  test.use(phone);
  const CITY = fromOffset(8, 8);

  function garrisonSave() {
    const setup = makeStandardSetup('157000', 'Egypt', 'Switzerland', 'Ada', 'Swiss envoy');
    setup.width = 28; setup.height = 18;
    setup.players = setup.players.slice(0, 2).map((p, id) => ({ ...p, team: id, is_human: id === 0 }));
    const s = createState(setup);
    s.terrain.fill('Grassland'); s.owner.fill(-1); s.tileCity.fill(-1); s.ruin.fill(0); s.wonder = undefined;
    s.units = []; s.nextUnitId = 0;
    s.cities = [0, 1].map((owner) => ({ id: owner, owner, founder: owner, name: owner ? 'Harmonia' : 'Thebes',
      pos: owner ? fromOffset(24, 8) : CITY, population: 2, food: 0, prod: 0, producing: null, bought: null,
      buildings: [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: true, foundedTurn: 1, resistance: 0 }));
    s.nextCityId = 2;
    for (const c of s.cities) for (const h of within(c.pos, 1)) {
      const i = idxOf(s, h); s.owner[i] = c.owner; s.tileCity[i] = c.id;
    }
    spawnUnit(s, 0, 'Spearman', CITY, false);
    spawnUnit(s, 1, 'Spearman', s.cities[1].pos, false);
    refreshVision(s);
    return coreFixture(s);
  }

  test('a second tap at the same spot opens the garrisoned city', async ({ page }, info) => {
    await openGame(page, garrisonSave(), { turn: 1, tap: true, waitTurn: false, waitLoaded: false });
    await expectGameTurn(page, 1);
    await page.evaluate((city) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.set({ techOpen: false });
      s.select(null); s.jumpTo(city);
    }, CITY);
    await page.waitForTimeout(600);
    const cityOnScreen = () => page.evaluate((hex) => {
      const p = (window as unknown as GameWindow).legatumMap.toScreen(hex);
      const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
      return { x: Math.round(p.x + b.left), y: Math.round(p.y + b.top) };
    }, CITY);
    const selection = () => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection);
    const at = await cityOnScreen();
    await page.touchscreen.tap(at.x, at.y);
    expect(await selection()).toMatchObject({ kind: 'unit' });
    await page.waitForTimeout(900);
    expect(await cityOnScreen()).toEqual(at);
    await page.screenshot({ path: info.outputPath('01-garrison-selected.png') });
    await page.touchscreen.tap(at.x, at.y);
    expect(await selection()).toEqual({ kind: 'city', id: 0 });
    await page.waitForTimeout(900);
    await page.screenshot({ path: info.outputPath('02-city-selected.png') });
  });
});
