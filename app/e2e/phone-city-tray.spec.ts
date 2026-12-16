// The phone shell's city tray, build detail and city page (docs/design/phone-native/02-spec.md, section 8; issue 2060).
// Your city's tray leaves at least half the map clear at 390 px: its name and yields, what it makes, and a sideways strip
// of build cards. A card opens the build's detail, where Build is the one filled button and + Queue stays quiet. The
// quiet City link opens the city page: 52 px rows in the sheet's language, nothing sideways, no tracked capitals.
import type { Page } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { test, expect } from './fixtures';
import { setMapSeed } from './mapSeed';
import type { GameWindow } from './tour/helpers';

// The 390 px column is the gate (half the map clear with a city's tray up); 320 px may fall at most 8 points below it.
const SIZES = [{ width: 390, height: 664, clear: 50 }, { width: 320, height: 568, clear: 42 }] as const;
const save = () => gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-race-panel-t203.current.legatum.gz', import.meta.url)))).toString('utf8');

/** The shell's chrome over the map (as mobile-shell.spec.ts measures it). */
const CHROME = '.m-fl, .m-extras .stat, .m-mini, [data-testid="advisor"], .minimap-button, .map-lenses, .m-tools > .ping-row, .map-touch-card';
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

/** Nothing inside scrolls sideways or runs past the screen's edge (the tray's card strip is the one sideways list). */
const sideways = (page: Page, selector: string) => page.evaluate((selector) => {
  const root = document.querySelector(selector)!;
  return [root, ...root.querySelectorAll<HTMLElement>('*')].filter((el) => {
    if (el.closest('.m-bcards')) return false;
    const cs = getComputedStyle(el), r = el.getBoundingClientRect();
    return (/(auto|scroll)/.test(cs.overflowX) && el.scrollWidth > el.clientWidth + 1) || (r.width > 0 && (r.right > innerWidth + 1 || r.left < -1));
  }).map((el) => el.className || el.tagName).concat(document.documentElement.scrollWidth > innerWidth ? ['document'] : []);
}, selector);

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

async function startTurnOne(page: Page) {
  await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })));
  await page.goto('/?client=wasm&mobile=1');
  await page.getByRole('button', { name: /^Single Player/ }).tap();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 60_000 });
}

async function openLate(page: Page) {
  await page.addInitScript((save) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, save());
  await page.goto('/?client=wasm&mobile=1');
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
    await expect(tray).not.toContainText('Waiting in queue');
    await expect(tray.getByTestId('city-stat-food')).toBeVisible();
    await expect(tray.getByTestId('city-stat-production')).toBeVisible();
    // A tray, not a dialog; the map keeps at least half the screen.
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    await expect.poll(() => clearMap(page), { message: 'clear map with the city tray up' }).toBeGreaterThanOrEqual(size.clear);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    expect(await untracked(page, '[data-testid="city-tray"]')).toEqual([]);
    expect(await sideways(page, '[data-testid="city-tray"]')).toEqual([]);
    const tb = (await tray.boundingBox())!;
    expect(tb.height, 'the tray stays short').toBeLessThanOrEqual(240);

    // The first ready card opens the build's detail: Build is the one filled button.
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
    // Build moves on to the next decision (on turn 1, Research): put it away and come back to the city.
    const research = page.locator('dialog.tech-modal[open]');
    await page.waitForTimeout(600);
    if (await research.count()) { await research.locator('button[aria-label="Close research"], .tree-done').first().tap(); await expect(research).toHaveCount(0); }
    await selectCity(page);
    await expect(page.getByTestId('city-now')).toContainText(name);
    await expect(page.getByTestId('city-tray-title')).not.toHaveText(/^Choose/);

    // + Queue adds behind it, and the tray's queue row names it.
    const second = tray.locator('[data-advisor-build]:not([data-unavailable]):not(.blocked):not([aria-current])').first();
    await second.tap();
    const queued = (await detail.locator('h2').innerText()).trim();
    await detail.getByTestId('build-queue').tap();
    await expect.poll(async () => (await cityState(page, id)).queue.length).toBe(2);
    await expect(detail.getByTestId('build-queue')).toHaveText(/^Queued/);
    await detail.getByTestId('build-detail-back').tap();
    await expect(page.getByTestId('city-queue-row')).toContainText(queued);
    await expect(tray).not.toContainText('Waiting in queue');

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
    await expect.poll(() => clearMap(page), { message: 'clear map with a grown city\'s tray up' }).toBeGreaterThanOrEqual(size.clear - 4);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    expect(await untracked(page, '[data-testid="city-tray"]')).toEqual([]);
    await expect(tray).not.toContainText('Waiting in queue');

    await page.getByTestId('city-tray-page').tap();
    const sheet = page.getByTestId('city-page');
    await expect(sheet).toBeVisible();
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    expect(await untracked(page, '[data-testid="city-page"]')).toEqual([]);
    expect(await sideways(page, '[data-testid="city-page"]')).toEqual([]);
    // No boxed tables: rows, not grids of cells.
    await expect(sheet.locator('table')).toHaveCount(0);
    // Every row and row button is a 44 px target or taller.
    const short = await sheet.locator('.m-row, .m-qx').evaluateAll((els) => els.filter((e) => (e as HTMLElement).getBoundingClientRect().height > 0 && (e as HTMLElement).getBoundingClientRect().height < 44).map((e) => e.textContent?.slice(0, 30)));
    expect(short).toEqual([]);
    await expect(sheet.getByTestId('city-defence')).toBeVisible();
    await expect(sheet.getByTestId('city-buildings')).toBeVisible();

    // Automate is a switch row.
    const automate = sheet.locator('[data-advisor-target="automate"]');
    const before = (await automate.getAttribute('aria-pressed')) === 'true';
    await automate.tap();
    await expect(automate).toHaveAttribute('aria-pressed', String(!before));
    expect((await cityState(page, id)).automation ?? null).toBe(before ? null : 'Economy');
    await automate.tap();
    await expect(automate).toHaveAttribute('aria-pressed', String(before));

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
});
