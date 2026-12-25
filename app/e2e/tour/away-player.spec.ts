// Screen tour, an online game with another player away while a Hard AI plays for them: the seat list, the banner and
// the advisor. Staged in the store, render only. Run alone with `npx playwright test e2e/tour/away-player`.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { SIZES, loadFixture, shot, type GameWindow } from './helpers';

type Net = NonNullable<ReturnType<GameWindow['legatum']['getState']>['net']>;

/** Ben is away and a Hard AI plays for them. */
const stage = (page: Page, conn: 'open' | 'reconnecting' | 'closed' = 'open') => page.evaluate((conn) => {
  const store = (window as unknown as GameWindow).legatum, s = store.getState();
  const client = s.client!.kind === 'remote' ? s.client : Object.create(s.client!, { kind: { value: 'remote' } }) as typeof s.client;
  const view = s.views![s.seat], others = view.players.filter((p) => p.id !== view.me);
  const seats = [
    { seat: s.seat, player: view.me, name: 'Ana', connected: true, ready: false, orders: 0 },
    { seat: 1, player: others[0].id, name: 'Ben', faction: others[0].faction, connected: false, reserved: true, stand_in: true, ready: false, orders: 0 },
  ];
  store.setState({ client, error: null, net: { status: { is_local: false, seats: [] }, mySeat: s.seat, seats, conn, closedReason: null, credentialRejected: false } as unknown as Net });
}, conn);
const select = (page: Page, kind: 'unit' | 'city' | null) => page.evaluate((kind) => {
  const s = (window as unknown as GameWindow).legatum.getState(), view = s.views![s.seat];
  if (!kind) return s.select(null);
  s.select({ kind, id: (kind === 'unit' ? view.units : view.cities).find((x) => x.owner === view.me)!.id });
}, kind);

type Box = { x: number; y: number; width: number; height: number };
const apart = (a: Box, b: Box) => a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y;

for (const size of SIZES) test.describe(`away player ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  for (const desk of [false, true]) test(`the seat's words stand clear of its badge${desk ? ', desktop frame' : ''}`, async ({ page }) => {
    if (desk) await page.addInitScript(() => localStorage.setItem('legatum.desk-shell', '1'));
    await loadFixture(page, coreFixture(improvementCity({ improved: true })), 12);
    await select(page, null);
    await stage(page);
    if (desk) await page.getByTestId('desk-this-turn').click();
    else {
      const more = page.locator('details.sidebar-turn-more').first();
      if (!(await more.evaluate((d) => (d as HTMLDetailsElement).open))) await more.locator(':scope > summary').click();
    }
    const row = page.getByTestId('online-seat-1');
    await row.scrollIntoViewIfNeeded();
    await shot(page, size, `a01-seats${desk ? '-desk' : ''}`);
    const badge = (await row.locator('.seat-ready').boundingBox())!;
    for (const part of ['.seat-name', '.seat-meta']) {
      // The words themselves: a box can be narrower than the text that runs out of it.
      const words = await row.locator(part).evaluate((el) => {
        const range = document.createRange();
        range.selectNodeContents(el);
        const r = range.getBoundingClientRect();
        return { x: r.x, y: r.y, width: r.width, height: r.height };
      });
      expect(apart(words, badge), `${part} stands clear of the badge`).toBe(true);
    }
    // Your own row while reconnecting has the longest words beside a badge: still one line.
    await stage(page, 'reconnecting');
    const mine = page.locator('.seats .seat.on .seat-meta');
    await expect(mine).toContainText('reconnecting');
    await shot(page, size, `a05-own-seat${desk ? '-desk' : ''}`);
    expect((await mine.boundingBox())!.height, 'your line does not wrap').toBeLessThan(22);
  });

  test('desktop frame: the banner is centred on the open map, beside an open panel', async ({ page }) => {
    test.setTimeout(120_000);
    await page.addInitScript(() => localStorage.setItem('legatum.desk-shell', '1'));
    await loadFixture(page, coreFixture(improvementCity({ improved: true })), 12);
    for (const conn of ['open', 'reconnecting'] as const) for (const kind of [null, 'unit', 'city', 'rail'] as const) {
      const rail = kind === 'rail';
      await select(page, rail ? null : kind);
      await stage(page, conn);
      // Choosing something closes the rail's list, so the two never show together.
      if (rail) await page.getByTestId('desk-this-turn').click();
      const name = `${conn === 'open' ? 'away' : conn}-${kind ?? 'none'}`;
      await shot(page, size, `a02-${name}`);
      const box = (await page.locator('.conn-banner').boundingBox())!;
      const panel = kind && !rail && await page.locator('.left-dock > :not(.selection-close)').boundingBox();
      const list = rail && await page.getByTestId('desk-rail').boundingBox();
      const left = panel ? panel.x + panel.width : 0, right = list ? list.x : size.width;
      expect.soft(box.x, `${name}: clear of the panel`).toBeGreaterThanOrEqual(left);
      expect.soft(box.x + box.width, `${name}: clear of the list`).toBeLessThanOrEqual(right);
      expect.soft(Math.abs(box.x + box.width / 2 - (left + right) / 2), `${name}: centred`).toBeLessThan(24);
      if (rail) await page.keyboard.press('Escape');
    }
  });

  for (const desk of [false, true]) test(`the advisor's card stands clear of the banner${desk ? ', desktop frame' : ''}`, async ({ page }) => {
    if (desk) await page.addInitScript(() => localStorage.setItem('legatum.desk-shell', '1'));
    await loadFixture(page, coreFixture(improvementCity({ improved: true })), 12, true);
    await stage(page);
    const card = page.getByTestId('advisor');
    await expect(card).toBeVisible();
    for (const kind of [null, 'unit', 'city'] as const) {
      await select(page, kind);
      await page.waitForTimeout(500);
      await shot(page, size, `a03-advisor-${kind ?? 'none'}${desk ? '-desk' : ''}`);
      if (!await card.isVisible()) continue;
      const [a, b] = [(await card.boundingBox())!, (await page.getByTestId('away-banner').boundingBox())!];
      expect.soft(apart(a, b), `${kind}: card ${JSON.stringify(a)} banner ${JSON.stringify(b)}`).toBe(true);
      // With map free on either side, a card pushed off its usual place by the banner covers none of your units.
      const units = await page.evaluate(() => {
        const w = window as unknown as GameWindow, s = w.legatum.getState(), view = s.views![s.seat];
        return view.units.filter((u) => u.owner === view.me).map((u) => w.legatumMap.toScreen(u.pos));
      });
      if (size.width >= 1440) for (const u of units) expect.soft(apart(a, { x: u.x - 12, y: u.y - 12, width: 24, height: 24 }), `${kind}: card ${JSON.stringify(a)} unit ${JSON.stringify(u)}`).toBe(true);
    }
  });
});

// The ordinary layout, down to the narrowest desktop window: every connection banner stands on the open map.
for (const size of [{ name: '700x600', width: 700, height: 600 }, { name: '900x600', width: 900, height: 600 }, ...SIZES]) test(`the banner stands clear of the panels ${size.name}`, async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize(size);
  await loadFixture(page, coreFixture(improvementCity({ improved: true })), 12);
  for (const conn of ['open', 'reconnecting', 'closed'] as const) for (const kind of [null, 'unit', 'city'] as const) {
    await select(page, kind);
    await stage(page, conn);
    const name = `${conn === 'open' ? 'away' : conn}-${kind ?? 'none'}`;
    await shot(page, size as (typeof SIZES)[number], `a04-${name}`);
    const banner = (await page.locator('.conn-banner').boundingBox())!;
    expect.soft(banner.x, `${name}: on screen`).toBeGreaterThanOrEqual(0);
    for (const part of ['.right-sidebar', ...(kind ? [`.${kind}-panel`] : [])]) {
      const panel = (await page.locator(part).first().boundingBox())!;
      expect.soft(apart(banner, panel), `${name}: banner ${JSON.stringify(banner)} ${part} ${JSON.stringify(panel)}`).toBe(true);
    }
  }
});
