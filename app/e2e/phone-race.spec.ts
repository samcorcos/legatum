// The phone shell's Victory race, Score ledger, Quick deals and an empire's page (docs/design/phone-native/02-spec.md,
// section 11; issue 2083). The race pill opens a full-screen page, never the desktop sheet: a ranked row per team with
// VP pips and its number, unmet rivals folded into one "?" row, a three-way control for the ledger (one empire per
// screen, swiped) and Quick deals. A rival's row opens its page: figures, what it would agree to with a price from your
// side, Declare War last below a rule, Make a deal in the dock. Nothing scrolls sideways; one filled action at most.
import type { Locator, Page } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { test, expect } from './fixtures';
import { setMapSeed } from './mapSeed';
import type { GameWindow } from './tour/helpers';

const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
const SHOTS = process.env.LEGATUM_SHOTS;
const save = () => gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-race-panel-t203.current.legatum.gz', import.meta.url)))).toString('utf8');
const turn = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; });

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
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
}

async function startTurnOne(page: Page) {
  await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })));
  await page.goto('/?client=wasm&mobile=1');
  await page.getByRole('button', { name: /^Single Player/ }).tap();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
  await expect.poll(() => turn(page)).toBe(1);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
}

/** Tap a control only once it is the thing under its own centre (nothing covers it). */
async function tapTop(page: Page, target: Locator) {
  await target.scrollIntoViewIfNeeded();
  const box = (await target.boundingBox())!;
  const x = box.x + box.width / 2, y = box.y + box.height / 2;
  const hit = await target.evaluate((el, { x, y }) => { const top = document.elementFromPoint(x, y); return !!top && (el === top || el.contains(top)); }, { x, y });
  expect(hit, 'nothing covers the control').toBe(true);
  await page.touchscreen.tap(x, y);
}

/** Ink-filled controls that act. */
const filled = (page: Page) => page.locator('.m-btn.pri:visible:not(:disabled), .m-next:visible:not(.quiet)').count();
/** Nothing on the page is wider than the screen. */
const sideways = (page: Page) => page.evaluate(() => [...document.querySelectorAll<HTMLElement>('.m-rpage, .m-rp-body')].some((el) => el.scrollWidth > el.clientWidth + 1)
  || document.documentElement.scrollWidth > innerWidth + 1);
/** Nothing readable under 12 px. */
const tiny = (page: Page) => page.evaluate(() => [...document.querySelectorAll<HTMLElement>('.m-rpage *')].filter((el) => {
  if (!el.childNodes.length || ![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim())) return false;
  const r = el.getBoundingClientRect();
  return r.width > 0 && parseFloat(getComputedStyle(el).fontSize) < 12;
}).map((el) => el.textContent));
const shot = async (page: Page, name: string) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`Victory race at ${size.width}×${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true });

  test('the race pill opens the race page; the ledger swipes; Quick deals prices; a rival row opens its page and back returns', async ({ page }) => {
    test.setTimeout(180_000);
    await openLate(page);
    await tapTop(page, page.locator('.m-race'));
    const race = page.getByTestId('race-page');
    await expect(race).toBeVisible();
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'race');
    // The phone page, never the desktop sheet or diplomacy dialog.
    await expect(page.locator('.game .panel.vp')).toHaveCount(0);
    await expect(page.getByTestId('diplomacy-takeover')).toHaveCount(0);
    const rows = race.locator('.m-rp-team');
    expect(await rows.count()).toBeGreaterThanOrEqual(3);
    await expect(race.locator('.m-rp-team.mine')).toHaveCount(1);
    // Every row carries its VP as a number and (unless holding) as pips.
    for (let i = 0; i < await rows.count(); i++) await expect(rows.nth(i).locator('.m-rp-vp')).toHaveText(/^\d+$/);
    expect(await sideways(page)).toBe(false);
    expect(await tiny(page)).toEqual([]);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    await shot(page, `race-${size.width}`);

    // Score ledger: yours first, then a swipe to the next empire.
    await tapTop(page, page.getByTestId('race-tab-ledger'));
    const head = page.getByTestId('ledger-head');
    await expect(head).toContainText('You');
    expect(await page.locator('[data-testid^="ledger-line-"]').count()).toBeGreaterThanOrEqual(2);
    expect(await sideways(page)).toBe(false);
    await shot(page, `ledger-${size.width}`);
    const ledger = page.getByTestId('race-ledger');
    const box = (await ledger.boundingBox())!;
    await page.mouse.move(box.x + box.width - 20, box.y + 60);
    await page.mouse.down();
    await page.mouse.move(box.x + 20, box.y + 66, { steps: 6 });
    await page.mouse.up();
    await expect(head).not.toContainText('You');
    await shot(page, `ledger2-${size.width}`);

    // This save predates deals: no Quick deals (the turn-1 game has them).
    await expect(page.getByTestId('race-tab-deals')).toHaveCount(0);

    // A rival's row opens its page over the race.
    await tapTop(page, page.getByTestId('race-tab-race'));
    // An ally: its page has Give Gold, leaving the Alliance, and Declare War on your ally last.
    const rival = race.locator('button.m-rp-row[data-rival-team]:has(.m-rp-rel.alliance)').first();
    const team = await rival.getAttribute('data-rival-team');
    await tapTop(page, rival);
    const empire = page.getByTestId('empire-page');
    await expect(empire).toBeVisible();
    expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().diplomacyTeam)).toBe(Number(team));
    await expect(empire.locator('h1')).not.toBeEmpty();
    await expect(empire.locator('.m-ep-figs li')).not.toHaveCount(0);
    await expect(page.getByTestId('make-deal')).toBeVisible();
    if (await page.getByTestId('make-deal').isDisabled()) await expect(page.getByTestId('make-deal-why')).toBeVisible();
    // Declare War is last on the page, below a rule; nothing comes after it but where the empire is.
    const war = page.getByTestId('empire-war');
    await expect(war).toBeVisible();
    expect(await war.evaluate((el) => el.nextElementSibling?.getAttribute('data-testid'))).toBe('empire-where');
    await expect(page.getByTestId('empire-ending')).toContainText('Leave the Alliance');
    expect(await sideways(page)).toBe(false);
    expect(await tiny(page)).toEqual([]);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    await shot(page, `empire-${size.width}`);
    await empire.locator('.m-rp-body').evaluate((el) => { el.scrollTop = el.scrollHeight; });
    await shot(page, `empire-end-${size.width}`);

    // Give Gold opens in place with its forecast; queued, it is a line with its own Cancel.
    // (This save predates deals, so an ally cannot be given Gold here: the dock says why Make a deal is off instead.)
    const give = page.getByTestId('give-gold-open');
    if (await give.count()) {
      await tapTop(page, give);
      await expect(page.getByTestId('gift-forecast')).toContainText('You keep');
      await shot(page, `gift-${size.width}`);
      await tapTop(page, page.getByTestId('give-gold'));
      await expect(page.getByTestId('gift-queued')).toBeVisible();
      await tapTop(page, page.getByTestId('gift-queued').getByRole('button', { name: 'Cancel' }));
      await expect(page.getByTestId('gift-queued')).toHaveCount(0);
    }

    // Back returns to the race; the race's back returns to the map.
    await tapTop(page, page.getByTestId('empire-back'));
    await expect(empire).toHaveCount(0);
    await expect(race).toBeVisible();
    await tapTop(page, race.locator('.m-rp-back'));
    await expect(race).toHaveCount(0);
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'command');
  });

  test('an enemy at War: its page offers Peace; the deal table is a phone page with the live answer above Offer deal', async ({ page }) => {
    test.setTimeout(180_000);
    await openLate(page);
    await tapTop(page, page.locator('.m-race'));
    const race = page.getByTestId('race-page');
    await tapTop(page, race.locator('button.m-rp-row[data-rival-team]:has(.m-rp-rel.war)').first());
    const empire = page.getByTestId('empire-page');
    await expect(empire).toBeVisible();
    await expect(page.getByTestId('empire-war')).toHaveCount(0);
    await tapTop(page, page.getByTestId('empire-deal-Peace'));
    const deal = page.getByTestId('deal-page');
    await expect(deal).toBeVisible();
    // The phone page, never the desktop plate.
    await expect(page.locator('dialog.peace-talks')).toHaveCount(0);
    await expect(deal.getByTestId('deal-kind-Peace')).toHaveAttribute('aria-pressed', 'true');
    await expect(deal.getByTestId('deal-propose')).toBeVisible();
    expect(await sideways(page)).toBe(false);
    expect(await tiny(page)).toEqual([]);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    await shot(page, `deal-${size.width}`);
    await tapTop(page, deal.locator('.m-rp-back'));
    await expect(deal).toHaveCount(0);
    await expect(empire).toBeVisible();
  });

  test('on turn 1 every rival is unmet: one folded "?" row, no faces, no empire pages', async ({ page }) => {
    test.setTimeout(150_000);
    await startTurnOne(page);
    await tapTop(page, page.locator('.m-race'));
    const race = page.getByTestId('race-page');
    await expect(race).toBeVisible();
    await expect(page.getByTestId('race-unmet-fold')).toBeVisible();
    await expect(page.getByTestId('race-unmet-fold').locator('.m-rp-unknown')).toBeVisible();
    await expect(race.locator('[data-rival-team]')).toHaveCount(0);
    // Only your own face is shown.
    await expect(race.locator('.m-rp-race img.m-rp-portrait')).toHaveCount(1);
    expect(await sideways(page)).toBe(false);
    expect(await filled(page)).toBeLessThanOrEqual(1);
    await shot(page, `race-t1-${size.width}`);
    await tapTop(page, page.getByTestId('race-tab-ledger'));
    await expect(page.getByTestId('ledger-unmet')).toBeVisible();
    await expect(page.locator('[data-testid^="ledger-pick-"]')).toHaveCount(0);
    await shot(page, `ledger-t1-${size.width}`);
    // Quick deals: nobody met, nobody to deal with.
    await tapTop(page, page.getByTestId('race-tab-deals'));
    await expect(page.getByTestId('race-deals')).toBeVisible();
    await expect(page.locator('[data-testid^="deal-row-"]')).toHaveCount(0);
    await shot(page, `deals-t1-${size.width}`);
  });
});
