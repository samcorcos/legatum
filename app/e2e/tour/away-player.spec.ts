// Screen tour, an online game with another player away while a Hard AI plays for them: the seat list, the banner and
// the advisor. Staged in the store, render only. Run alone with `npx playwright test e2e/tour/away-player`.
import type { Locator, Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { diplomacyState } from '../../src/test/diplomacyFixture';
import { contextFromViews, formatEvents } from '../../src/format';
import { momentsForTurn } from '../../src/celebrate/moments';
import type { Event } from '../../src/types';
import { MSG_TOO_MANY_WINDOWS } from '../../src/remote';
import { SIZES, loadFixture, shot, showMoment, type GameWindow } from './helpers';

type Net = NonNullable<ReturnType<GameWindow['legatum']['getState']>['net']>;

/** Ben is away and a Hard AI plays for them. A closed connection gives its longest reason. */
const stage = (page: Page, conn: 'open' | 'reconnecting' | 'closed' = 'open', { name = 'Ben', host = false, here = false, pausedBy = null as string | null } = {}) => page.evaluate(({ conn, name, host, here, pausedBy, closedReason }) => {
  const store = (window as unknown as GameWindow).legatum, s = store.getState();
  const client = s.client!.kind === 'remote' ? s.client : Object.create(s.client!, { kind: { value: 'remote' } }) as typeof s.client;
  const view = s.views![s.seat], others = view.players.filter((p) => p.id !== view.me);
  const seats = [
    { seat: s.seat, player: view.me, name: 'Ana', connected: true, ready: false, orders: 0 },
    { seat: 1, player: others[0].id, name, faction: others[0].faction, connected: here, reserved: true, stand_in: !here, ready: false, orders: 0 },
  ];
  store.setState({ client, error: null, net: { status: { is_local: host, seats: [] }, mySeat: s.seat, seats, conn, closedReason, pausedBy, credentialRejected: false } as unknown as Net });
}, { conn, name, host, here, pausedBy, closedReason: conn === 'closed' ? MSG_TOO_MANY_WINDOWS : null });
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

  for (const desk of [false, true]) test(`the host: Open seat is outlined like Remove, and a long name ends in an ellipsis${desk ? ', desktop frame' : ''}`, async ({ page }) => {
    if (desk) await page.addInitScript(() => localStorage.setItem('legatum.desk-shell', '1'));
    await loadFixture(page, coreFixture(improvementCity({ improved: true })), 12);
    await select(page, null);
    const more = page.locator('details.sidebar-turn-more').first(), row = page.getByTestId('online-seat-1');
    for (const here of [false, true]) {
      await stage(page, 'open', { name: 'Bartholomew of the Northern Hills', host: true, here });
      if (desk) { if (!here) await page.getByTestId('desk-this-turn').click(); }
      else if (!(await more.evaluate((d) => (d as HTMLDetailsElement).open))) await more.locator(':scope > summary').click();
      const button = row.getByRole('button', { name: here ? /^Remove/ : 'Open seat' });
      await button.scrollIntoViewIfNeeded();
      await shot(page, size, `a07-host-${here ? 'remove' : 'open-seat'}${desk ? '-desk' : ''}`);
      expect(await button.evaluate((el) => getComputedStyle(el).borderTopColor)).not.toBe('rgba(0, 0, 0, 0)');
      const name = row.locator('.seat-name');
      expect(await name.evaluate((el) => el.scrollWidth > el.clientWidth), 'the name is too long for its line').toBe(true);
      expect(await name.evaluate((el) => { const c = getComputedStyle(el); return [c.textOverflow, c.overflowX, c.display]; })).toEqual(['ellipsis', 'hidden', 'block']);
      // Either one asks in the row, whole and inside it.
      await button.click();
      const ask = row.getByRole('alertdialog');
      await expect(ask).toBeInViewport({ ratio: 1 });
      await shot(page, size, `a08-host-${here ? 'remove' : 'open-seat'}-ask${desk ? '-desk' : ''}`);
      const [a, r] = [(await ask.boundingBox())!, (await row.boundingBox())!];
      expect(a.x + a.width, 'the question stays inside its row').toBeLessThanOrEqual(r.x + r.width);
      const [keep, go] = [(await ask.getByRole('button').first().boundingBox())!, (await ask.getByRole('button').last().boundingBox())!];
      expect(Math.abs(keep.y - go.y), 'the two answers share a line').toBeLessThan(1);
      // Esc answers the question and nothing else: the focus goes back to its button, and the desktop frame's list stays open.
      await page.keyboard.press('Escape');
      await expect(ask).toHaveCount(0);
      await expect(button).toBeFocused();
      if (desk) await expect(page.getByTestId('desk-rail')).toBeVisible();
    }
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
const WINDOWS = [{ name: '700x600', width: 700, height: 600 }, { name: '900x600', width: 900, height: 600 }, ...SIZES];
for (const size of WINDOWS) test(`the banner stands clear of the panels ${size.name}`, async ({ page }) => {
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

for (const size of WINDOWS) test(`the turn report and a story card start below the banner ${size.name}`, async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize(size);
  const state = diplomacyState(12, { met: true });
  state.setup.deals = true;
  await loadFixture(page, coreFixture(state), 12);
  const view = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]!; });
  const events = [{ type: 'ProposalAccepted', proposal: { id: 3, from: 0, to: 1, proposer: 0, kind: 'Alliance', created_turn: 10, respond_by: 11, relation_version: 0 }, effective_turn: 12 }, { type: 'TreatyActivated', relation: { ...view.diplomacy!.relations[0], state: 'Alliance', effective_turn: 12, guarantee_until: 22 } }] as unknown as Event[];
  const report = { turn: 11, hash: '', events: [events], moments: [momentsForTurn(events, view.me, null, view)], alarms: [[]], lines: [formatEvents(events, contextFromViews(view, view))] };
  await page.evaluate((report) => (window as unknown as GameWindow).legatum.getState().set({ report, alarmSeen: [], reportOpen: false } as never), report);
  await showMoment(page, 'Alliance with');
  const box = async (part: string) => (await page.locator(part).first().boundingBox())!;
  const clear = async (name: string, parts: string[]) => {
    await shot(page, size as (typeof SIZES)[number], `a06-${name}`);
    const boxes = await Promise.all(parts.map(box));
    boxes.forEach((a, i) => boxes.slice(i + 1).forEach((b, j) => expect.soft(apart(a, b), `${name}: ${parts[i]} ${JSON.stringify(a)} ${parts[i + 1 + j]} ${JSON.stringify(b)}`).toBe(true)));
  };
  for (const conn of ['open', 'closed'] as const) for (const kind of [null, 'unit'] as const) {
    await select(page, kind);
    await stage(page, conn);
    await clear(`${conn}-card-${kind ?? 'none'}`, ['.conn-banner', '.moment-card', ...(kind ? ['.unit-panel'] : [])]);
    // The panel has room to be read, or waits for the card to close: never an empty strip.
    if (kind) {
      const panel = page.locator('.unit-panel');
      expect.soft((await box('.unit-panel')).height > 110 || await panel.evaluate((el) => getComputedStyle(el).visibility) === 'hidden', `${conn}: no empty strip of a panel`).toBe(true);
    }
  }
  await select(page, null);
  await page.evaluate((report) => (window as unknown as GameWindow).legatum.getState().set({ report: { ...report, moments: [[]] }, reportOpen: true } as never), report);
  await expect(page.locator('.report')).toBeVisible();
  for (const conn of ['open', 'closed'] as const) {
    await stage(page, conn);
    await clear(`${conn}-report`, ['.conn-banner', '.report']);
  }
});

// The longest a player's name can be, with no space to break at and very wide letters (#3457).
const LONG = 'W'.repeat(24);
const BANNER_SIZES = [{ name: '320x568', width: 320, height: 568 }, ...WINDOWS];
for (const size of BANNER_SIZES) test(`a long name stays inside the paused and away banners ${size.name}`, async ({ page }) => {
  await loadFixture(page, coreFixture(improvementCity({ improved: true })), 12);
  await page.setViewportSize(size);
  const phone = size.width < 700;
  await select(page, phone ? null : 'city');
  for (const pausedBy of [LONG, null]) {
    // The phone shell says who is away on its supply rail, not in a banner.
    if (phone && !pausedBy) {
      await stage(page, 'open', { name: LONG });
      const chip = (await page.getByTestId('away-plaque').boundingBox())!;
      expect.soft(chip.x + chip.width, 'the away chip ends on screen').toBeLessThanOrEqual(size.width);
      continue;
    }
    await stage(page, 'open', { name: LONG, pausedBy });
    const banner = page.locator('.conn-banner');
    await expect(banner).toContainText(LONG);
    await shot(page, size as (typeof SIZES)[number], `a09-long-name-${pausedBy ? 'paused' : 'away'}`);
    const out = await banner.evaluate((el) => {
      const range = document.createRange();
      range.selectNodeContents(el.querySelector('.closed-why')!);
      const b = el.getBoundingClientRect();
      return { past: Math.max(...[...range.getClientRects()].map((r) => r.right)) - b.right, left: b.left, right: innerWidth - b.right };
    });
    expect.soft(out.past, 'the words stay inside the banner').toBeLessThanOrEqual(0);
    expect.soft(Math.min(out.left, out.right), 'and the banner inside the window').toBeGreaterThanOrEqual(0);
  }
});

// A button can fit while its text spills out. Only the name on the plaque may be ellipsized.
async function wordsFit(part: Locator) {
  const edges = await part.evaluate((el) => {
    const box = el.getBoundingClientRect(), range = document.createRange();
    range.selectNodeContents(el.classList.contains('m-away') ? el.lastChild! : el);
    const words = range.getBoundingClientRect();
    return Math.min(box.left, innerWidth - box.right, words.left - box.left, box.right - words.right);
  });
  expect.soft(edges, part.toString()).toBeGreaterThanOrEqual(-1);
}

for (const size of [{ width: 320, height: 568 }, { width: 390, height: 844 }]) test(`a long name fits This turn and the Tomb rail at ${size.width}`, async ({ page }) => {
  await loadFixture(page, coreFixture(diplomacyState(12, { strangers: true })), 12);
  await page.setViewportSize(size);
  await select(page, null);
  await stage(page, 'open', { name: LONG, host: true });
  const plaque = page.getByTestId('away-plaque');
  await expect(plaque).toHaveText(`${LONG} away`);
  await page.evaluate(() => document.fonts.ready);
  await wordsFit(plaque);
  await page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
    v.players.find((p) => p.id === v.me)!.faction = 'Egypt';
    v.actions = { ...v.actions, tomb: { working: true, turns: 14, target: 15 } } as typeof v.actions;
    store.setState({ views });
  });
  const tomb = page.locator('.m-extras .m-tomb');
  await expect(tomb).toHaveText('14/15');
  await wordsFit(tomb);
  await wordsFit(plaque);
  await plaque.click();
  const row = page.getByTestId('online-seat-1');
  await expect(row.locator('b')).toHaveText(LONG);
  await expect(row.locator('.m-seat-status')).toHaveText('Away · AI plays');
  await wordsFit(row.locator('.m-row-text'));
  await row.getByRole('button', { name: `Open ${LONG}'s seat` }).click();
  await expect(row.locator('small')).toContainText(LONG);
  await wordsFit(row.locator('.m-row-text'));
  await page.getByTestId('phone-end-anyway').click();
  const why = page.getByTestId('end-turn-why');
  await expect(why).toContainText(`${LONG}'s empire`);
  await wordsFit(why);
  await page.keyboard.press('Escape');

  // A second away player replaces the name with a count. The paused banner sits above both controls.
  await page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum, net = store.getState().net!;
    store.setState({ net: { ...net, pausedBy: 'Ana', seats: [...net.seats, { ...net.seats[1]!, seat: 2, player: 2, name: 'Bo' }] } });
  });
  await expect(plaque).toHaveText('2 players away');
  await expect(page.getByTestId('paused-banner')).toBeVisible();
  await wordsFit(plaque);
  await wordsFit(tomb);
  await plaque.click({ trial: true });
  await tomb.click({ trial: true });
});

test('the narrow advisor leaves the paused game banner clear', async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 600 });
  await loadFixture(page, coreFixture(improvementCity({ improved: true })), 12, true);
  await stage(page, 'open', { pausedBy: 'Ben' });
  await select(page, 'city');
  const card = page.getByTestId('advisor'), banner = page.getByTestId('paused-banner');
  await expect(card).toBeVisible();
  await expect(banner).toBeVisible();
  await expect.poll(async () => apart((await card.boundingBox())!, (await banner.boundingBox())!)).toBe(true);
});
