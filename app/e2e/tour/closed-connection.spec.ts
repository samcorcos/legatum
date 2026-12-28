// Screen tour, an online game whose connection is over (nothing retries): the banner says why, with
// Rejoin and Leave, beside the reconnecting banner it replaces. On phones, every banner also stands clear of an open
// sheet and of a full page's controls. Staged in the store, render only.
// Run alone with `npx playwright test e2e/tour/closed-connection`.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { refreshVision, spawnUnit } from '../../src/test/fixtureEngine';
import { improvementCity } from '../../src/test/improvementsFixture';
import { MSG_TOO_MANY_WINDOWS, type ConnState } from '../../src/remote';
import { SIZES, loadFixture, shot, type GameWindow } from './helpers';

const stage = (page: Page, conn: ConnState, closedReason: string | null, error: string | null, rejected = false) => page.evaluate(({ conn, closedReason, error, rejected }) => {
  const store = (window as unknown as GameWindow).legatum, s = store.getState();
  const client = s.client!.kind === 'remote' ? s.client : Object.create(s.client!, { kind: { value: 'remote' } }) as typeof s.client;
  store.setState({ client, error, net: { status: { is_local: rejected, seats: [] } as unknown as NonNullable<typeof s.net>['status'], mySeat: s.seat, seats: [], conn, closedReason, credentialRejected: rejected } });
}, { conn, closedReason, error, rejected });

for (const size of [...SIZES, { name: '390x664', width: 390, height: 664 }, { name: '320x568', width: 320, height: 568 }, { name: '667x375', width: 667, height: 375 }]) test.describe(`closed connection ${size.name}`, () => {
  const phone = size.width < 700;
  test.use({ viewport: { width: size.width, height: size.height }, hasTouch: phone, isMobile: phone });
  test('says the game is disconnected, with Rejoin and Leave', async ({ page }) => {
    test.setTimeout(120_000);
    const s = improvementCity({ improved: true });
    await loadFixture(page, coreFixture(s), 12);
    await stage(page, 'reconnecting', null, null);
    await expect(page.locator('.conn-banner')).toContainText('Reconnecting');
    await shot(page, size as (typeof SIZES)[number], 'c01-reconnecting');
    await stage(page, 'closed', MSG_TOO_MANY_WINDOWS, null);
    const banner = page.getByTestId('closed-banner');
    await expect(banner).toContainText('You are disconnected from the game.');
    await expect(banner).toContainText('Close any extra windows');
    await shot(page, size as (typeof SIZES)[number], 'c02-closed');
    // A later notice takes neither the reason nor the buttons.
    await stage(page, 'closed', MSG_TOO_MANY_WINDOWS, 'No route to that tile.');
    await expect(banner).toContainText('Close any extra windows');
    for (const name of ['Rejoin', 'Leave']) {
      const button = banner.getByRole('button', { name });
      const box = (await button.boundingBox())!;
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width).toBeLessThanOrEqual(size.width);
      // Nothing covers it.
      expect(await button.evaluate((el, [x, y]) => el.contains(document.elementFromPoint(x, y)), [box.x + box.width / 2, box.y + box.height / 2])).toBe(true);
    }
    // The two choices share a row.
    const [rejoin, leave] = await Promise.all(['Rejoin', 'Leave'].map((name) => banner.getByRole('button', { name }).boundingBox()));
    expect(Math.abs(rejoin!.y - leave!.y)).toBeLessThan(8);
    await shot(page, size as (typeof SIZES)[number], 'c03-closed-with-notice');
    if (!phone) return;
    // The turn report is one of the tall sheets: the banner stands clear above it, so its heading and close button stay in reach.
    for (const [conn, reason] of [['closed', MSG_TOO_MANY_WINDOWS], ['reconnecting', null]] as const) {
      await stage(page, conn, reason, null);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.setState((s) => ({
        report: { turn: 11, hash: '', events: s.views!.map(() => []), lines: s.views!.map(() => Array.from({ length: 30 }, (_, i) => (
          { category: 'discoveries' as const, text: `Your Scout explored an ancient ruin (${i + 1})`, details: [], at: null, players: [s.seat], weight: 1 as const, tone: 'good' as const }))) },
        reportOpen: true,
      })));
      const sheet = page.locator('.m-sheet');
      await expect(sheet).toBeVisible();
      await shot(page, size as (typeof SIZES)[number], `c04-${conn}-with-report`);
      const [bar, open] = [(await page.locator('.conn-banner').boundingBox())!, (await sheet.boundingBox())!];
      expect(bar.y + bar.height, `${conn} banner ends above the sheet`).toBeLessThanOrEqual(open.y);
      // The report itself keeps room to read, a phone on its side included.
      const lines = (await sheet.locator('.m-sheet-body').boundingBox())!;
      expect(lines.height).toBeGreaterThanOrEqual(100);
    }
  });

  if (!phone) test('a tile\'s hover card stays off the banner and its buttons', async ({ page }) => {
    await loadFixture(page, coreFixture(improvementCity({ improved: true })), 12);
    await stage(page, 'closed', MSG_TOO_MANY_WINDOWS, null);
    const card = page.locator('.tilecard');
    const over: string[] = [];
    let seen = 0;
    // Tiles below the banner and on both sides of it, first with the unit's card open, then without.
    for (const open of [true, false]) for (const dy of [30, 110]) for (const side of ['left', 'middle', 'right']) {
      if (!open) await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ selection: null }));
      // The banner moves to the middle of the map once the unit's card closes.
      const banner = (await page.getByTestId('closed-banner').boundingBox())!;
      const x = side === 'left' ? banner.x - (open ? -40 : 60) : side === 'middle' ? banner.x + banner.width / 2 : banner.x + banner.width + 50;
      const y = banner.y + banner.height + dy;
      await page.mouse.move(5, size.height - 5);
      await page.mouse.move(x - 3, y);
      await page.mouse.move(x, y);
      // The card waits 650 ms on a still pointer (`MapCards.tsx`).
      await page.waitForTimeout(800);
      if (!(await card.isVisible())) continue;
      const b = (await card.boundingBox())!;
      seen++;
      if (b.x < banner.x + banner.width && b.x + b.width > banner.x && b.y < banner.y + banner.height && b.y + b.height > banner.y) {
        over.push(`pointer at ${Math.round(x)}, ${Math.round(y)}, unit card ${open ? 'open' : 'closed'}`);
      }
      if (seen === 1) await shot(page, size as (typeof SIZES)[number], 'c06-tile-card-beside-banner');
    }
    expect(seen).toBeGreaterThan(1);
    expect(over).toEqual([]);
  });

  test('each banner button holds its words, and a phone page starts below the banner', async ({ page }) => {
    test.setTimeout(120_000);
    await loadFixture(page, coreFixture(improvementCity({ improved: true })), 12);
    const banner = page.locator('.conn-banner');
    for (const [name, conn, reason, rejected] of [
      ['reconnecting', 'reconnecting', null, false], ['taken', 'taken', null, false], ['rejected', 'reconnecting', null, true], ['closed', 'closed', MSG_TOO_MANY_WINDOWS, false],
    ] as const) {
      await stage(page, conn, reason, null, rejected);
      await shot(page, size as (typeof SIZES)[number], `c05-${name}`);
      for (const button of await banner.getByRole('button').all()) {
        expect(await button.evaluate((el) => {
          const words = document.createRange(), box = el.getBoundingClientRect();
          words.selectNodeContents(el);
          const text = words.getBoundingClientRect();
          return text.left >= box.left && text.right <= box.right && text.top >= box.top && text.bottom <= box.bottom;
        }), `${name}: "${await button.textContent()}" fits its button`).toBe(true);
      }
      if (name === 'reconnecting') {
        const [spinner, words] = await Promise.all(['.spinner', '.closed-why'].map(async (part) => (await banner.locator(part).boundingBox())!));
        expect(words.x, 'the spinner stands beside the words').toBeGreaterThan(spinner.x + spinner.width - 1);
      }
      if (!phone) continue;
      for (const [open, header, first] of [['vpExpanded', '.m-vr-nav', '.m-vr-body'], ['techOpen', '.m-rp-nav', '.m-rp-eras']] as const) {
        await page.evaluate((key) => (window as unknown as GameWindow).legatum.setState({ [key]: true }), open);
        await expect(page.locator(first)).toBeVisible();
        // Research names technologies in buttons, which the text guard reads as "Needs , ,": no shot of it.
        if (open === 'vpExpanded') await shot(page, size as (typeof SIZES)[number], `c06-${name}-race`);
        const [nav, bar, body] = await Promise.all([page.locator(header), banner, page.locator(first)].map(async (l) => (await l.boundingBox())!));
        expect(bar.y, `${name} banner starts below the header (${open})`).toBeGreaterThanOrEqual(nav.y + nav.height);
        expect(bar.y + bar.height, `${name} banner ends above the page (${open})`).toBeLessThanOrEqual(body.y);
        const list = (await page.locator(open === 'techOpen' ? '.m-rp-body' : '.m-vr-body').boundingBox())!;
        expect(list.height, `the page keeps room to read (${name}, ${open})`).toBeGreaterThanOrEqual(100);
        await page.evaluate((key) => (window as unknown as GameWindow).legatum.setState({ [key]: false }), open);
        await expect(page.locator(first)).toBeHidden();
      }
      // The empire page and the war plate have no header row: their body starts below the banner too.
      for (const open of ['empire', 'war'] as const) {
        await page.evaluate((open) => (window as unknown as GameWindow).legatum.setState((s) => {
          const view = s.views![s.seat], team = view.standings.find((t) => t.team !== view.team)!.team;
          return open === 'empire' ? { diplomacyOpen: true, diplomacyTeam: team } : { diplomacyTakeover: { mode: 'war' as const, team } };
        }), open);
        const contents = page.locator('.m-ep-body');
        await expect(contents).toBeVisible();
        await shot(page, size as (typeof SIZES)[number], `c07-${name}-${open}`);
        const [bar, below, title] = await Promise.all([banner, contents, contents.locator('h1')].map(async (l) => (await l.boundingBox())!));
        if (open === 'empire') {
          const back = (await page.getByTestId('empire-back').boundingBox())!;
          expect(bar.y, `${name} banner clears the back button`).toBeGreaterThanOrEqual(back.y + back.height);
        }
        expect(bar.y + bar.height, `${name} banner ends above the page (${open})`).toBeLessThanOrEqual(below.y);
        expect(title.y + title.height, `the title shows without scrolling (${name}, ${open})`).toBeLessThanOrEqual(below.y + below.height);
        await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ diplomacyOpen: false, diplomacyTeam: null, diplomacyTakeover: null }));
        await expect(contents).toBeHidden();
      }
    }
    // A host whose seat was refused is neither online nor reconnecting, wherever the connection is named.
    await stage(page, 'reconnecting', null, null, true);
    if (phone) {
      await page.getByRole('button', { name: /^Menu/ }).click();
      await expect(page.getByTestId('menu-kept')).toHaveText('Seat lost · you host it: keep the game open');
      await shot(page, size as (typeof SIZES)[number], 'c08-rejected-menu');
      await page.getByRole('button', { name: 'Close menu' }).click();
    } else {
      await expect(page.locator('.net, .d-net')).toHaveText('Seat lost');
      await shot(page, size as (typeof SIZES)[number], 'c08-rejected-bar');
    }
    await stage(page, 'closed', MSG_TOO_MANY_WINDOWS, null);
    if (!phone) return;
    // Settings is a modal dialog, which covers the banner: it leaves no empty space for it.
    await page.getByRole('button', { name: /^Menu/ }).click();
    await page.getByTestId('menu-settings').click();
    const settings = page.getByTestId('settings-page');
    const [nav, body] = await Promise.all(['.m-nav', '.m-page-body'].map(async (part) => (await settings.locator(part).boundingBox())!));
    expect(Math.abs(body.y - nav.y - nav.height)).toBeLessThan(2);
  });
  test('once the connection is over, nothing blinks or looks armed, and the End turn question gives way to the banner', async ({ page }) => {
    test.setTimeout(120_000);
    await loadFixture(page, coreFixture(improvementCity({ improved: true })), 12);
    const timed = (left: number | null) => page.evaluate((left) => {
      const store = (window as unknown as GameWindow).legatum;
      // With your own seat in the list, for its row.
      store.setState((s) => ({ net: { ...s.net!, turnSecondsLeft: left, seats: [{ seat: s.seat, player: s.views![s.seat].me, name: 'Ana', connected: true, ready: false, orders: 0 }] as unknown as NonNullable<typeof s.net>['seats'] } }));
    }, left);
    await stage(page, 'open', null, null);
    if (phone) {
      await timed(75);
      // A selected unit's tray hides the turn button.
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
      await page.locator('.m-turn').click();
      const end = page.getByTestId('phone-end-anyway');
      const close = page.getByRole('button', { name: 'Close This turn' });
      const closeX = (await close.boundingBox())!.x;
      await end.click();
      await expect(end).toHaveClass(/armed/);
      for (const conn of ['reconnecting', 'taken'] as const) {
        await stage(page, conn, null, null);
        await timed(75);
        await expect(end).toBeDisabled();
        await expect(end).not.toHaveClass(/armed/);
        const head = page.locator('.m-sheet .m-sh');
        await expect(head.getByRole('timer')).toContainText('Timer unavailable');
        await shot(page, size as (typeof SIZES)[number], `c09-${conn}-this-turn`);
        expect(Math.abs((await close.boundingBox())!.x - closeX), 'the close button keeps its place').toBeLessThan(1);
        const [bar, open] = await Promise.all([page.locator('.conn-banner'), page.locator('.m-sheet')].map(async (l) => (await l.boundingBox())!));
        expect(bar.y + bar.height, `${conn} banner ends above This turn`).toBeLessThanOrEqual(open.y);
        await expect(page.locator('.m-seat.me')).toHaveCount(1);
        await expect(page.locator('.m-seat.me .m-seat-status')).toHaveCount(conn === 'taken' ? 0 : 1);
      }
      return;
    }
    const dot = page.locator('.net .conn-dot');
    const question = page.locator('dialog.end-turn-confirmation');
    const ask = () => page.evaluate(() => (window as unknown as GameWindow).legatum.setState((s) => ({ endTurnConfirmation: { seat: s.seat, view: s.views![s.seat]!, orders: s.orders[s.seat]! } })));
    await ask();
    await expect(question).toBeVisible();
    await stage(page, 'reconnecting', null, null);
    await expect(question).toBeVisible();
    if (await dot.count()) expect(await dot.evaluate((el) => getComputedStyle(el).animationName)).toBe('blink');
    await shot(page, size as (typeof SIZES)[number], 'c09-reconnecting-question');
    await stage(page, 'taken', null, null);
    await expect(question).toHaveCount(0);
    if (await dot.count()) expect(await dot.evaluate((el) => getComputedStyle(el).animationName)).toBe('none');
    await page.getByRole('button', { name: 'Rejoin here' }).click({ trial: true });
    await shot(page, size as (typeof SIZES)[number], 'c10-taken-question-gone');
    // The banner holds the one filled button: an ordinary unit's card has none, and your seat has no badge.
    const card = page.locator('.unit-panel');
    await stage(page, 'reconnecting', null, null);
    await timed(null);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.setState((s) => ({ selection: { kind: 'unit' as const, id: s.views![s.seat].units.find((u) => u.owner === s.views![s.seat].me && u.military)!.id } })));
    await expect(card).toBeVisible();
    await expect(page.locator('.seat-ready')).toHaveCount(1);
    await shot(page, size as (typeof SIZES)[number], 'c11-reconnecting-unit');
    await stage(page, 'taken', null, null);
    await timed(null);
    await expect(card.locator('button.primary')).toHaveCount(0);
    await expect(page.locator('.seat-ready')).toHaveCount(0);
    await shot(page, size as (typeof SIZES)[number], 'c12-taken-unit');
  });
  if (!phone) test.describe('with a promotion ready', () => {
    test.use({ promotions: 'show' });
    test('the promotion popup closes once the connection is over, and no card asks for orders', async ({ page }) => {
      const s = improvementCity({ improved: true });
      const veteran = spawnUnit(s, 0, 'Spearman', { q: s.cities[0].pos.q + 1, r: s.cities[0].pos.r }, false);
      veteran.xp = 16;
      refreshVision(s);
      await loadFixture(page, coreFixture(s), 12);
      const modal = page.getByTestId('promotion-modal'), rejoin = page.getByTestId('closed-banner').getByRole('button', { name: 'Rejoin' });
      await stage(page, 'reconnecting', null, null);
      await expect(modal).toBeVisible();
      await stage(page, 'closed', MSG_TOO_MANY_WINDOWS, null);
      await expect(modal).toHaveCount(0);
      // Nothing covers Rejoin.
      const box = (await rejoin.boundingBox())!;
      expect(await rejoin.evaluate((el, [x, y]) => el.contains(document.elementFromPoint(x, y)), [box.x + box.width / 2, box.y + box.height / 2])).toBe(true);
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), veteran.id);
      const card = page.locator('.unit-panel');
      await expect(card.getByTestId('veteran-promotion-picker')).toBeVisible();
      await expect(card).not.toContainText(/needs orders/i);
      await shot(page, size as (typeof SIZES)[number], 'c19-closed-veteran');
      await stage(page, 'open', null, null);
      await expect(modal).toBeVisible();
    });
  });
  test('once the connection is over, no aircraft order is filled either', async ({ page }) => {
    const own = improvementCity({ improved: true });
    const city = own.cities[0].id;
    // The save holds u64 bitsets that JSON.parse would round, so the hangar is added as text.
    const aircraft = JSON.stringify([{ id: 900, kind: 'Bomber', city, hp: 40 }]);
    await loadFixture(page, coreFixture(own).replace(/"next_unit_id":\d+/, '"next_unit_id":910').replace(/^\{/, `{"aircraft":${aircraft},`), 12);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select({ kind: 'air', id: 900 }, true));
    const card = page.getByTestId(phone ? 'air-tray' : 'air-wing');
    const filled = card.locator(phone ? '.m-orb.pri' : 'button.primary');
    await stage(page, 'reconnecting', null, null);
    await expect(filled).toHaveCount(1);
    await shot(page, size as (typeof SIZES)[number], 'c17-reconnecting-aircraft');
    await stage(page, 'closed', MSG_TOO_MANY_WINDOWS, null);
    await expect(filled).toHaveCount(0);
    await expect(card.getByRole('button', { name: /^Heal/ })).toBeVisible();
    await shot(page, size as (typeof SIZES)[number], 'c18-closed-aircraft');
  });
  // A desktop window has two turn buttons: today's, and the opt-in desktop frame's (src/desktop/flag.ts).
  for (const desk of phone ? [false] : [false, true]) test(`ready, the turn button names the connection, not who it waits for${desk ? ', desktop frame' : ''}`, async ({ page }) => {
    if (desk) await page.addInitScript(() => localStorage.setItem('legatum.desk-shell', '1'));
    await loadFixture(page, coreFixture(improvementCity({ improved: true })), 12);
    const block = page.locator(desk ? '.d-turn' : phone ? '.m-next' : '.turn-action-dock .cta');
    const ready = () => page.evaluate(() => (window as unknown as GameWindow).legatum.setState((s) => ({
      selection: null, ready: s.ready.map((r, i) => i === s.seat || r),
      net: { ...s.net!, turnSecondsLeft: 75, seats: [{ seat: 1, player: -1, name: 'Ben', connected: true, ready: false, orders: 0 }] as unknown as NonNullable<typeof s.net>['seats'] },
    })));
    // Not ready, with decisions left: the next one can still be opened while the app reconnects, but Ready can't be given.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await stage(page, 'reconnecting', null, null);
    await expect(block).toBeEnabled();
    const anyway = page.locator(desk ? '.d-anyway' : '.ready-anyway');
    if (!phone) {
      await expect(anyway).toBeDisabled();
      await expect(anyway.locator('.kbd')).toHaveCount(0);
    }
    await shot(page, size as (typeof SIZES)[number], `c14-planning-reconnecting${desk ? '-desk' : ''}`);
    if (desk) {
      // The rail's list starts with the turn timer: the banner stands clear of it.
      await page.evaluate(() => (window as unknown as GameWindow).legatum.setState((s) => ({ net: { ...s.net!, turnSecondsLeft: 75 } })));
      await page.getByTestId('desk-this-turn').click();
      const clearOfRail = async (name: string) => {
        const [bar, rail] = await Promise.all([page.locator('.conn-banner'), page.getByTestId('desk-rail')].map(async (l) => (await l.boundingBox())!));
        expect(bar.x, `${name} banner is on screen`).toBeGreaterThanOrEqual(0);
        expect(bar.x + bar.width, `${name} banner ends beside the rail`).toBeLessThanOrEqual(rail.x);
        await shot(page, size as (typeof SIZES)[number], `c15-rail-${name}-desk`);
      };
      await clearOfRail('reconnecting');
      await stage(page, 'closed', MSG_TOO_MANY_WINDOWS, null);
      await clearOfRail('closed');
      // Another player away, with an AI playing for them: the longest of that banner's lines.
      await stage(page, 'open', null, null);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.setState((s) => {
        const view = s.views![s.seat], other = view.players.find((p) => p.id !== view.me)!;
        return { net: { ...s.net!, seats: [{ seat: 1, player: other.id, name: 'Ben', faction: other.faction, connected: false, reserved: true, stand_in: true, ready: false, orders: 0 }] as unknown as NonNullable<typeof s.net>['seats'] } };
      }));
      await expect(page.getByTestId('away-banner')).toBeVisible();
      await clearOfRail('away');
      await page.keyboard.press('Escape');
    }
    // Over, the button is off and says so, and nothing else is offered: the banner has the way on.
    await stage(page, 'closed', MSG_TOO_MANY_WINDOWS, null);
    await expect(block).toBeDisabled();
    await expect(block).toContainText('Disconnected');
    if (!phone) await expect(anyway).toHaveCount(0);
    await shot(page, size as (typeof SIZES)[number], `c16-planning-closed${desk ? '-desk' : ''}`);
    for (const [conn, word] of [['open', 'Waiting for'], ['reconnecting', 'Reconnecting'], ['taken', 'Seat taken'], ['closed', 'Disconnected']] as const) {
      await stage(page, conn, null, null);
      await ready();
      await expect(block).toContainText(word);
      if (conn === 'open') await expect(block).toBeEnabled();
      else {
        await expect(block).toBeDisabled();
        await expect(block).not.toContainText('Waiting for');
      }
      await shot(page, size as (typeof SIZES)[number], `c13-ready-${conn}${desk ? '-desk' : ''}`);
    }
  });
});
