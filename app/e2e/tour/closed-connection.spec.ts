// Screen tour, an online game whose connection is over (nothing retries): the banner says why, with
// Rejoin and Leave, beside the reconnecting banner it replaces. Staged in the store, render only.
// Run alone with `npx playwright test e2e/tour/closed-connection`.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { MSG_TOO_MANY_WINDOWS, type ConnState } from '../../src/remote';
import { SIZES, loadFixture, shot, type GameWindow } from './helpers';

const stage = (page: Page, conn: ConnState, closedReason: string | null, error: string | null) => page.evaluate(({ conn, closedReason, error }) => {
  const store = (window as unknown as GameWindow).legatum, s = store.getState();
  const client = s.client!.kind === 'remote' ? s.client : Object.create(s.client!, { kind: { value: 'remote' } }) as typeof s.client;
  store.setState({ client, error, net: { status: { is_local: false, seats: [] } as unknown as NonNullable<typeof s.net>['status'], mySeat: s.seat, seats: [], conn, closedReason } });
}, { conn, closedReason, error });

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
});
