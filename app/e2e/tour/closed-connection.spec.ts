// Screen tour, an online game whose connection is over (nothing retries): the banner says why, with
// Rejoin and Leave, beside the reconnecting banner it replaces. Staged in the store, render only.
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

for (const size of SIZES) test.describe(`closed connection ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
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
  });

  test('offers to reconnect to a host that is not answering', async ({ page }) => {
    await loadFixture(page, coreFixture(improvementCity({ improved: true })), 12);
    await stage(page, 'open', null, 'The host isn’t answering, so your turn can’t end yet.');
    const notice = page.locator('.game-error-toast'), button = notice.getByRole('button', { name: 'Reconnect' });
    await button.click({ trial: true }); // Nothing covers it.
    const [box, words] = await Promise.all([button, notice.locator('.toast-message')].map(async (part) => (await part.boundingBox())!));
    expect(box!.x).toBeGreaterThanOrEqual(words!.x + words!.width);
    expect(box!.height).toBeLessThan(48); // One line.
    await shot(page, size as (typeof SIZES)[number], 'c04-host-silent');
  });

  test('a tile\'s hover card stays off the banner and its buttons', async ({ page }) => {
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

  test('each banner button holds its words', async ({ page }) => {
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
    }
    // A host whose seat was refused is neither online nor reconnecting, wherever the connection is named.
    await stage(page, 'reconnecting', null, null, true);
    await expect(page.locator('.net, .d-net')).toHaveText('Seat lost');
    await shot(page, size as (typeof SIZES)[number], 'c08-rejected-bar');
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
  test.describe('with a promotion ready', () => {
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
    const card = page.getByTestId('air-wing');
    const filled = card.locator('button.primary');
    await stage(page, 'reconnecting', null, null);
    await expect(filled).toHaveCount(1);
    await shot(page, size as (typeof SIZES)[number], 'c17-reconnecting-aircraft');
    await stage(page, 'closed', MSG_TOO_MANY_WINDOWS, null);
    await expect(filled).toHaveCount(0);
    await expect(card.getByRole('button', { name: /^Heal/ })).toBeVisible();
    await shot(page, size as (typeof SIZES)[number], 'c18-closed-aircraft');
  });
  // A desktop window has two turn buttons: today's, and the opt-in desktop frame's (src/desktop/flag.ts).
  for (const desk of [false, true]) test(`ready, the turn button names the connection, not who it waits for${desk ? ', desktop frame' : ''}`, async ({ page }) => {
    if (desk) await page.addInitScript(() => localStorage.setItem('legatum.desk-shell', '1'));
    await loadFixture(page, coreFixture(improvementCity({ improved: true })), 12);
    const block = page.locator(desk ? '.d-turn' : '.turn-action-dock .cta');
    const ready = () => page.evaluate(() => (window as unknown as GameWindow).legatum.setState((s) => ({
      selection: null, ready: s.ready.map((r, i) => i === s.seat || r),
      net: { ...s.net!, turnSecondsLeft: 75, seats: [{ seat: 1, player: -1, name: 'Ben', connected: true, ready: false, orders: 0 }] as unknown as NonNullable<typeof s.net>['seats'] },
    })));
    // Not ready, with decisions left: the next one can still be opened while the app reconnects, but Ready can't be given.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await stage(page, 'reconnecting', null, null);
    await expect(block).toBeEnabled();
    const anyway = page.locator(desk ? '.d-anyway' : '.ready-anyway');
    await expect(anyway).toBeDisabled();
    await expect(anyway.locator('.kbd')).toHaveCount(0);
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
    await expect(anyway).toHaveCount(0);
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
