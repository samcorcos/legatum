// The phone shell's promotion tray and unit page (docs/design/phone-native/02-spec.md, section 7; issue 2053). A unit
// with a perk to choose shows the choice on its tray, never a dialog: two perk cards, one filled Choose, × to put it
// off, the unit left in view. The tray's More opens the unit page: its record, name and rules, nothing sideways; the
// advisor teaches over it.
import type { Page } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { test, expect } from './fixtures';
import type { GameWindow } from './tour/helpers';

// The promotion tray's budget (02-spec.md, section 4): 192 px at most at 390, and it costs the clear map no more than the
// prototype's promotion costs over its unit tray (74% to 69% at 390, 70% to 59% at 320). This save's own chrome (an
// alarm, the reserve, a column of cities) already puts its unit tray right at the 65% and 57% floors.
const SIZES = [{ width: 390, height: 664, cost: 5 }, { width: 320, height: 568, cost: 11 }] as const;
// The turn-203 save (e2e/lateRaceSave.ts): its Field Cannon has its first promotion waiting.
const save = () => gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-race-panel-t203.current.legatum.gz', import.meta.url)))).toString('utf8');
const state = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
  return { selection: s.selection, orders: s.orders[s.seat] ?? [], promotable: v.units.filter((u) => u.owner === v.me && u.promotion_choices).map((u) => u.id) };
});

// advisorDiscovery.ts's DISCOVERY_IDS (importing it here pulls the app's assets into the test runner).
const DISCOVERY_IDS = ['cityAutomation', 'autoExplore', 'tileImprovements', 'productionQueue', 'heal', 'autoFire', 'modernize', 'airOperations', 'teamPing', 'siege', 'projects', 'mapYields', 'cities', 'diplomacy', 'deals', 'quickTrade', 'egyptGrow', 'pillage', 'promotion', 'renameVeteran', 'rivers', 'breachWalls', 'harrying', 'coalition', 'waypoints'];

/** The turn-203 save on the phone shell; `lesson` turns the advisor on with every other one-time lesson learned. */
async function openLate(page: Page, lesson?: string) {
  const hints = lesson ? { enabled: true, seen: ['welcome', 'report', 'howToWin', ...DISCOVERY_IDS.filter((id) => id !== lesson)] } : { enabled: false, seen: [] };
  await page.addInitScript(({ save, hints }) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify(hints));
  }, { save: save(), hints });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 90_000 });
  await expect(page.getByTestId('turn-number')).toHaveText('203', { timeout: 90_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  // A loaded game opens with its capital selected: put it away, as tapping the map does.
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
}

/** Whether the map, not chrome, is under the centre of this unit's tile once the camera has settled. */
async function unitInView(page: Page, id: number) {
  const at = () => page.evaluate((id) => {
    const w = window as unknown as GameWindow, s = w.legatum.getState(), v = s.views![s.seat];
    const p = w.legatumMap.toScreen(v.units.find((u) => u.id === id)!.pos), b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    const x = p.x + b.left, y = p.y + b.top;
    return { x, y, map: x > 0 && y > 0 && x < innerWidth && y < innerHeight && !!document.elementFromPoint(x, y)?.closest('[data-game-map]') };
  }, id);
  await expect.poll(async () => (await at()).map, { timeout: 5_000 }).toBe(true);
  return at();
}

/** Everything the shell floats over the map, measured as `mobile-shell.spec.ts` does: the share of the screen under none of it. */
const CHROME = '.m-fl, .m-extras .stat, .m-mini, [data-testid="advisor"], .minimap-button, .map-lenses, .m-tools > .ping-row, .map-touch-card';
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

/** Put the unit's tile centre `gap` px above the top of the bottom surface, as a player's pan would. */
const panAbove = (page: Page, id: number, top: number, gap: number) => page.evaluate(({ id, top, gap }) => {
  const w = window as unknown as GameWindow & { legatumMap: { camera: { x: number; y: number; zoom: number }; redraw(): void } };
  const s = w.legatum.getState(), v = s.views![s.seat];
  const p = w.legatumMap.toScreen(v.units.find((u) => u.id === id)!.pos), b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
  w.legatumMap.camera.y += (p.y - (top - gap - b.top)) / w.legatumMap.camera.zoom;
  w.legatumMap.redraw();
}, { id, top, gap });

/** Ink-filled controls that act: an enabled filled button or orb. */
const filled = (page: Page) => page.locator('.m-btn.pri:visible:not(:disabled), .m-orb.pri:visible:not(:disabled), .m-next:visible:not(.quiet)').count();

/** No tracked capitals and no "Tier" kicker anywhere inside. */
const untracked = (page: Page, selector: string) => page.evaluate((selector) => {
  const root = document.querySelector(selector)!;
  const bad = [root, ...root.querySelectorAll('*')].filter((el) => {
    const cs = getComputedStyle(el);
    return cs.textTransform === 'uppercase' || (parseFloat(cs.letterSpacing) || 0) > 0.5;
  });
  return bad.length === 0 && !/\bTier\b|VETERAN/.test(root.textContent ?? '');
}, selector);

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`Promotion tray at ${size.width}×${size.height}`, () => {
  // The fixture presses the old card's Later for tests about other things; this one is about the choice.
  test.use({ viewport: { width: size.width, height: size.height }, hasTouch: true, isMobile: true, promotions: 'show' });

  test('This turn lands on the tray; a card is picked in ink and Choose takes it; × puts it off; the unit stays in view', async ({ page }) => {
    test.setTimeout(150_000);
    await openLate(page);
    const [unit] = (await state(page)).promotable;
    expect(unit).toBeDefined();

    // The merged This turn row ("can be promoted") lands on the tray.
    await page.locator('.m-turn').tap();
    await page.getByTestId('this-turn-sheet').locator('.m-row', { hasText: 'can be promoted' }).first().tap();
    const tray = page.getByTestId('promotion-tray');
    await expect(tray).toBeVisible();
    expect((await state(page)).selection).toEqual({ kind: 'unit', id: unit });

    // A tray, not a dialog: no <dialog>, no modal card, and the rest of the screen still answers.
    await expect(page.locator('dialog[open]')).toHaveCount(0);
    await expect(page.getByTestId('promotion-modal')).toHaveCount(0);
    await expect(tray.locator('h2')).toHaveText(/^Promote \S/);
    const cards = tray.locator('.m-perk-pick');
    expect(await cards.count()).toBeGreaterThanOrEqual(2);
    expect(await cards.count()).toBeLessThanOrEqual(3);
    for (let i = 0; i < await cards.count(); i++) {
      await expect(cards.nth(i).locator('b')).not.toBeEmpty();
      await expect(cards.nth(i).locator('span')).not.toBeEmpty();
      expect((await cards.nth(i).boundingBox())!.height).toBeGreaterThanOrEqual(44);
    }
    expect(await untracked(page, '[data-testid="promotion-tray"]')).toBe(true);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    // Within budget: the title and the note are one line each, the tray at most 192 px, the map clear to the floor.
    for (const line of ['h2', '[data-testid="promo-tray-note"]']) expect(await tray.locator(line).evaluate((el) => el.scrollWidth <= el.clientWidth && el.getBoundingClientRect().height < 32), line).toBe(true);
    const restHeight = (await tray.boundingBox())!.height;
    if (size.width === 390) expect(restHeight).toBeLessThanOrEqual(192);
    await page.waitForTimeout(500);
    const promoClear = await clearMap(page);
    // The unit's own tile is not under the tray (the map glides it clear, as for any tray).
    await unitInView(page, unit!);
    // Nothing is filled until a card is picked; then Choose is the one filled button.
    expect(await filled(page)).toBe(0);

    // × puts the choice off for the turn: the unit's own tray comes back, its Promote orb leading.
    await tray.getByTestId('promo-tray-close').tap();
    await expect(tray).toHaveCount(0);
    const unitTray = page.getByTestId('mobile-unit-tray');
    await expect(unitTray).toBeVisible();
    expect((await state(page)).orders.some((o) => o.type === 'PromoteUnit')).toBe(false);
    await page.waitForTimeout(500);
    expect(promoClear, 'clear map with the promotion tray up, against the unit tray').toBeGreaterThanOrEqual(await clearMap(page) - size.cost);
    // Reselecting the unit this turn does not bring it back by itself; the Promote orb does.
    await page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); s.select(null); s.select({ kind: 'unit', id }); }, unit!);
    await expect(unitTray).toBeVisible();
    await expect(tray).toHaveCount(0);
    // With the unit just above the shorter unit tray, the taller promotion tray would cover it: the map reveals it again.
    await page.waitForTimeout(800);
    await panAbove(page, unit!, (await unitTray.boundingBox())!.y, 28);
    await page.waitForTimeout(300);
    await unitTray.locator('[data-advisor-action="promote"]').tap();
    await expect(tray).toBeVisible();
    await unitInView(page, unit!);

    // Tap a card: it is marked in ink, and Choose is the only filled control.
    const first = cards.first();
    const perk = (await first.getAttribute('data-testid'))!.replace('promo-choice-', '');
    await first.tap();
    await expect(first).toHaveAttribute('aria-pressed', 'true');
    await expect(cards.nth(1)).toHaveAttribute('aria-pressed', 'false');
    expect(await filled(page)).toBe(1);
    await expect(tray.getByTestId('promo-choose')).toBeEnabled();
    // Picking never grows the tray under the thumb: the picked card is as tall as the unpicked one was.
    expect((await tray.boundingBox())!.height).toBeLessThanOrEqual(restHeight + 1);
    // Picking never grows the tray under the thumb: the picked card is as tall as the unpicked one was.
    expect((await tray.boundingBox())!.height).toBeLessThanOrEqual(restHeight + 1);
    expect((await state(page)).orders.some((o) => o.type === 'PromoteUnit')).toBe(false);

    // Take it: Choose at one size, a second tap on the card at the other.
    if (size.width === 390) await tray.getByTestId('promo-choose').tap();
    else await first.tap();
    await expect.poll(async () => (await state(page)).orders.find((o) => o.type === 'PromoteUnit')).toMatchObject({ type: 'PromoteUnit', unit, perk });
    await expect(tray).toHaveCount(0);
    await expect(unitTray).toBeVisible();
    await expect(unitTray.locator('[data-advisor-action="promote"]')).toHaveCount(0);
  });

  test('Rename opens on the start of a long name, all of it selected', async ({ page }) => {
    test.setTimeout(150_000);
    await openLate(page);
    const [unit] = (await state(page)).promotable;
    await page.evaluate((id) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState();
      store.setState({ views: s.views!.map((v, i) => (i === s.seat ? { ...v, units: v.units.map((u) => (u.id === id ? { ...u, level: 3, name: 'Wardens of Constantinople', promotion_choices: null } : u)) } : v)) });
      store.getState().select({ kind: 'unit', id: id! }, true);
    }, unit);
    await page.getByTestId('mobile-unit-tray').locator('[data-advisor-action="more"]').tap();
    await page.getByTestId('unit-rename-btn').tap();
    const field = page.getByTestId('unit-rename-input');
    await expect(field).toBeFocused();
    expect(await field.evaluate((i: HTMLInputElement) => ({ left: i.scrollLeft, picked: i.value.slice(i.selectionStart!, i.selectionEnd!) }))).toEqual({ left: 0, picked: 'Wardens of Constantinople' });
  });

  test('More opens the unit page: record, name, rules; nothing sideways and every control a 44 px target', async ({ page }) => {
    test.setTimeout(150_000);
    await openLate(page);
    const [unit] = (await state(page)).promotable;
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), unit!);
    await page.getByTestId('promo-tray-close').tap();
    await page.getByTestId('mobile-unit-tray').locator('[data-advisor-action="more"]').tap();
    const sheet = page.getByTestId('unit-page');
    await expect(sheet).toBeVisible();
    await expect(sheet.locator('h2')).not.toBeEmpty();
    // Name unit never squeezes the name until a word breaks: each word stays on one line.
    expect(await sheet.locator('h2').evaluate((h2) => {
      const text = h2.firstChild!, lines = (from: number, to: number) => {
        const range = document.createRange();
        range.setStart(text, from); range.setEnd(text, to);
        return new Set([...range.getClientRects()].map((r) => Math.round(r.top))).size;
      };
      return [...text.textContent!.matchAll(/\S+/g)].filter((w) => lines(w.index, w.index + w[0].length) > 1).map((w) => w[0]);
    })).toEqual([]);
    // The class line wraps rather than cut, and its tap target keeps clear of Rename's.
    expect(await sheet.locator('.m-unit-head').evaluate((head) => {
      const line = head.querySelector('.m-unit-class')!, rename = head.querySelector('.m-rename-btn');
      return { whole: line.scrollWidth <= line.clientWidth, clear: !rename || rename.getBoundingClientRect().bottom <= line.getBoundingClientRect().top + 0.5 };
    })).toEqual({ whole: true, clear: true });
    // Stats are icon-and-number tiles, the record is words, the rules a paragraph; never "Not promoted".
    const tiles = sheet.locator('.m-tile');
    expect(await tiles.count()).toBeGreaterThanOrEqual(3);
    for (let i = 0; i < await tiles.count(); i++) await expect(tiles.nth(i).locator('.icon').first()).toBeVisible();
    await expect(sheet).not.toContainText('Not promoted');
    await expect(sheet.getByTestId('unit-rules')).not.toBeEmpty();
    expect(await untracked(page, '[data-testid="unit-page"]')).toBe(true);
    // Nothing scrolls sideways, and every control is at least 44 px tall.
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    expect(await sheet.evaluate((el) => [el, el.querySelector('.m-sheet-body')!].every((e) => e.scrollWidth <= e.clientWidth))).toBe(true);
    const controls = sheet.locator('.m-row, .m-tile, .m-orb, [data-testid="unit-disband"], [data-testid="unit-rename-btn"]');
    for (let i = 0; i < await controls.count(); i++) expect((await controls.nth(i).boundingBox())!.height, await controls.nth(i).innerText()).toBeGreaterThanOrEqual(44);
    // No order is the page's call to action: nothing on it is filled.
    expect(await filled(page)).toBe(0);

    // Disband arms on the first tap and asks for a second; the dim puts the page away.
    const disband = sheet.getByTestId('unit-disband');
    await disband.tap();
    await expect(disband).toHaveText('Tap again to disband');
    expect((await state(page)).orders.some((o) => o.type === 'DisbandUnit')).toBe(false);
    // Just above the page: the top row stands over the dim since #2150.
    await page.locator('.m-dim').tap({ position: { x: 20, y: (await sheet.boundingBox())!.y - 12 } });
    await expect(sheet).toHaveCount(0);
    await expect(page.getByTestId('mobile-unit-tray')).toBeVisible();
  });

  test('the advisor walks "Tap More, then Name unit." to a ring on the unit page, its line clear of the page', async ({ page }) => {
    test.setTimeout(150_000);
    await openLate(page, 'renameVeteran');
    // The save's one unit, made a level-3 veteran with no name and no perk waiting: the naming lesson's unit. Its city
    // under attack counts as looked at, so the advisor's answer to that alarm does not come first.
    const [unit] = (await state(page)).promotable;
    await page.evaluate((id) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = s.views![s.seat];
      store.setState({ siegeSeen: { [v.me]: { turn: v.turn, cities: v.cities.map((c) => c.id) } },
        views: s.views!.map((x, i) => (i === s.seat ? { ...x, units: x.units.map((y) => (y.id === id ? { ...y, level: 3, name: null, promotion_choices: null } : y)) } : x)) });
      s.select({ kind: 'unit', id }, true);
    }, unit!);
    const card = page.getByTestId('advisor'), ring = page.getByTestId('advisor-ring');
    /** Whether the ring sits on this control: its centre is inside the control's box. */
    const ringsOn = async (selector: string) => {
      const r = await ring.boundingBox(), b = await page.locator(selector).boundingBox();
      if (!r || !b) return false;
      const x = r.x + r.width / 2, y = r.y + r.height / 2;
      return x >= b.x && x <= b.x + b.width && y >= b.y && y <= b.y + b.height;
    };
    await expect(card).toHaveAttribute('data-advisor-id', 'renameVeteran', { timeout: 15_000 });
    // On the tray the name is behind More: the line says so and the ring is on More.
    await expect(card).toContainText('Tap More, then Name unit.');
    await expect.poll(() => ringsOn('[data-testid="mobile-unit-tray"] [data-advisor-action="more"]')).toBe(true);
    await page.getByTestId('mobile-unit-tray').locator('[data-advisor-action="more"]').tap();
    const sheet = page.getByTestId('unit-page');
    await expect(sheet).toBeVisible();
    // On the page the ring moves to Name unit, and the line stands clear above the page, uncovered.
    await expect(card).toBeVisible();
    await expect(card).toContainText('Tap Name unit.');
    await expect(card).not.toContainText('More');
    await expect.poll(() => ringsOn('[data-testid="unit-rename-btn"]')).toBe(true);
    await expect.poll(() => card.evaluate((el) => {
      const line = el.getBoundingClientRect(), page = document.querySelector('[data-testid="unit-page"]')!.getBoundingClientRect();
      const hit = document.elementFromPoint(line.left + line.width / 2, line.top + line.height / 2);
      return line.bottom <= page.top + 1 && line.top >= 0 && el.contains(hit);
    })).toBe(true);
    await sheet.getByTestId('unit-rename-btn').tap();
    await expect(sheet.getByTestId('unit-rename-input')).toBeVisible();
  });
});
