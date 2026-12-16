// The phone shell's promotion tray and unit page (docs/design/phone-native/02-spec.md, section 7; issue 2053). A unit
// with a perk to choose shows the choice on its tray, never a dialog: two perk cards, one filled Choose, × to put it
// off, the unit left in view. The tray's More opens the unit page: its record, name and rules, nothing sideways.
import type { Page } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { test, expect } from './fixtures';
import type { GameWindow } from './tour/helpers';

const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
// The turn-203 save (e2e/lateRaceSave.ts): its Field Cannon has its first promotion waiting.
const save = () => gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-race-panel-t203.current.legatum.gz', import.meta.url)))).toString('utf8');
const state = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
  return { selection: s.selection, orders: s.orders[s.seat] ?? [], promotable: v.units.filter((u) => u.owner === v.me && u.promotion_choices).map((u) => u.id) };
});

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
  test.use({ viewport: size, hasTouch: true, isMobile: true, promotions: 'show' });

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
    const cards = tray.locator('.m-perk');
    expect(await cards.count()).toBeGreaterThanOrEqual(2);
    expect(await cards.count()).toBeLessThanOrEqual(3);
    for (let i = 0; i < await cards.count(); i++) {
      await expect(cards.nth(i).locator('b')).not.toBeEmpty();
      await expect(cards.nth(i).locator('span')).not.toBeEmpty();
      expect((await cards.nth(i).boundingBox())!.height).toBeGreaterThanOrEqual(44);
    }
    expect(await untracked(page, '[data-testid="promotion-tray"]')).toBe(true);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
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
    // Reselecting the unit this turn does not bring it back by itself; the Promote orb does.
    await page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); s.select(null); s.select({ kind: 'unit', id }); }, unit!);
    await expect(unitTray).toBeVisible();
    await expect(tray).toHaveCount(0);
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
    expect((await state(page)).orders.some((o) => o.type === 'PromoteUnit')).toBe(false);

    // Take it: Choose at one size, a second tap on the card at the other.
    if (size.width === 390) await tray.getByTestId('promo-choose').tap();
    else await first.tap();
    await expect.poll(async () => (await state(page)).orders.find((o) => o.type === 'PromoteUnit')).toMatchObject({ type: 'PromoteUnit', unit, perk });
    await expect(tray).toHaveCount(0);
    await expect(unitTray).toBeVisible();
    await expect(unitTray.locator('[data-advisor-action="promote"]')).toHaveCount(0);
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
    await expect(page.locator('.phone-sheet')).toHaveCount(0);
    await expect(sheet.locator('h2')).not.toBeEmpty();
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
    await page.locator('.m-dim').tap({ position: { x: 20, y: 120 } });
    await expect(sheet).toHaveCount(0);
    await expect(page.getByTestId('mobile-unit-tray')).toBeVisible();
  });
});
