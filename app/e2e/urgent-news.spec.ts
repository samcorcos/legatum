import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Event, PlayerView, TurnResult } from '../src/types';
import { openSaveFile } from './autosave';
import { test, expect } from './fixtures';
import { endPlanning } from './turnActions';

// The turn report stays closed (#4132). What needs the player and has no card of its own is named in This Turn, beside
// the same turn's routine news and story cards. The news joins a real turn's own events on a late save.
type GameWindow = Window & { legatum: typeof useGame };
const shots = process.env.URGENT_SHOTS;

async function shot(page: Page, name: string) {
  if (!shots) return;
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${shots}/${name}.png`, animations: 'disabled' });
}

async function openWithNews(page: Page, width: number, height: number, kinds: ('settler' | 'failed' | 'raid' | 'blocked' | 'peace')[]) {
  await page.setViewportSize({ width, height });
  await openSaveFile(page, 'p892-race-panel-t203.current.legatum.gz');
  await page.evaluate((wanted) => {
    // The era notice leaves after 7 seconds (`ERA_NOTICE_MS`), less than a busy machine takes to measure it: it stays here.
    const later = window.setTimeout.bind(window);
    window.setTimeout = ((run: TimerHandler, ms?: number, ...args: unknown[]) => (ms === 7000 ? 0 : later(run, ms, ...args))) as typeof window.setTimeout;
    const s = (window as unknown as GameWindow).legatum.getState(), view = s.views![s.seat]!, client = s.client!;
    const me = view.me, city = view.cities.find((c) => c.owner === me)!, unit = view.units.find((u) => u.owner === me)!;
    const met = view.players.filter((p) => p.team !== view.team && p.alive && view.diplomacy.met?.includes(p.team));
    const enemy = met.find((p) => view.diplomacy.relations.some((r) => r.state === 'War' && [r.a, r.b].includes(view.team) && [r.a, r.b].includes(p.team)))!;
    const news: Record<string, Event> = {
      settler: { type: 'SettlerCaptured', unit: 9_999, from: me, to: enemy.id, at: city.pos },
      failed: { type: 'OrderFailed', player: me, reason: `${city.name} can no longer produce Settler: Settler needs population 2 (currently 1); its 38 Production stays banked` },
      peace: { type: 'WarWearied', a: view.team, b: enemy.team, tired: enemy.team, ends_turn: view.turn + 2 },
      raid: { type: 'BarbarianRaidLaunched', camp: 1, city: city.id, owner: me, direction: 'north' },
      blocked: { type: 'MoveBlocked', unit: unit.id, owner: me, at: unit.pos, toward: city.pos, reason: 'confirmed route is blocked' },
    };
    const events: Event[] = [
      { type: 'RuinExplored', unit: unit.id, owner: me, at: unit.pos, reward: { kind: 'Gold', amount: 40, balance: 80, affordable: null } },
      { type: 'EraEntered', player: enemy.id, era: 5, first: false },
      ...wanted.map((k) => news[k]),
    ];
    const withNews = (result: TurnResult): TurnResult => {
      const mine = result.events_by_player?.[me];
      return { ...result, events: [...result.events, ...events], ...(mine && { events_by_player: { ...result.events_by_player, [me]: [...mine, ...events] } }) };
    };
    // The engine makes a unit whose confirmed route is blocked ask for orders.
    const stopUnit = (views: PlayerView[]) => { if (wanted.includes('blocked')) for (const v of views) for (const u of v.units) if (u.id === unit.id) u.needs_orders = true; };
    const real = client.endTurnAsync!.bind(client);
    // The turn's report is worked out in a `prepare` step, before the reply lands: both must see the added news.
    client.endTurnAsync = async (orders, options) => {
      const out = await real(orders, options && { ...options, prepare: options.prepare?.map((step) => (result, views) => { stopUnit(views); step(withNews(result), views); }) });
      stopUnit(out.views);
      return { ...out, result: withNews(out.result) };
    };
  }, kinds);
}

/** The turn's story: the finished technology's card first, then the rest, each put away as a player would. */
async function putCardsAway(page: Page) {
  const cards = page.locator('.moment-card');
  await expect(cards.first()).toBeVisible();
  await expect(report(page)).toHaveCount(0);
  await expect(async () => {
    if (await cards.count()) await page.keyboard.press('Escape');
    await expect(cards).toHaveCount(0, { timeout: 1_000 });
  }).toPass({ timeout: 30_000 });
}

async function expectNoticeClearOfLeaders(page: Page) {
  const notice = (await page.getByTestId('era-notice').boundingBox())!, leaders = (await page.getByRole('group', { name: 'Leader ribbon' }).boundingBox())!;
  const apart = notice.x + notice.width <= leaders.x || notice.y >= leaders.y + leaders.height;
  expect(apart, `notice ${JSON.stringify(notice)}, leaders ${JSON.stringify(leaders)}`).toBe(true);
}

const report = (page: Page) => page.getByRole('complementary', { name: 'Turn report' });

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`${width}x${height}: a captured Settler and a failed order are named, and each opens its own line`, async ({ page }) => {
    await openWithNews(page, width, height, ['failed', 'raid', 'settler']);
    await endPlanning(page);
    const news = page.getByTestId('urgent-news').first();
    await expect(news.locator('.urgent-label')).toHaveText('Settler captured', { timeout: 30_000 });
    await expect(page.locator('.moment-card').first()).toBeVisible();
    await expect(page.getByTestId('era-notice'), 'the notice waits for the card').toHaveCount(0);
    await shot(page, `${width}-cards`);
    await putCardsAway(page);
    await expect(report(page)).toHaveCount(0);
    await expect(news).toBeInViewport({ ratio: 1 });
    expect(await news.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
    // The rival's era notice follows the cards and never covers the leaders' faces, with a unit open or without.
    await expectNoticeClearOfLeaders(page);
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
      s.select({ kind: 'unit', id: v.units.find((u) => u.owner === v.me)!.id });
    });
    await expect(page.locator('.unit-panel')).toBeVisible();
    await expectNoticeClearOfLeaders(page);
    await shot(page, `${width}-unit`);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await expect(page.locator('.unit-panel')).toHaveCount(0);
    await shot(page, `${width}-closed`);
    await news.locator('.urgent-first').click();
    await expect(report(page).locator('.rline.asked')).toContainText('captured your Settler');
    await expect(report(page).locator('.rline.asked .rline-text')).toBeInViewport({ ratio: 1 });
    await shot(page, `${width}-settler`);
    // Its category hidden, See why brings the line back into view, not only onto the page.
    await report(page).locator('.chip[data-category="combat"]').click();
    await expect(report(page).locator('.rline.asked')).toHaveCount(0);
    await news.locator('.urgent-first').click();
    await expect(report(page).locator('.rline.asked .rline-text')).toBeInViewport({ ratio: 1 });
    await page.keyboard.press('l');
    await expect(report(page)).toHaveCount(0);
    await news.locator('.urgent-more').click();
    await expect(report(page).locator('.rline.asked .rline-text')).toBeInViewport();
    await expect(report(page).locator('.rline.urgent')).toHaveCount(3);
    await expect(report(page)).toContainText('can no longer build Settler: it needs 2 population');
    await shot(page, `${width}-more`);
  });

  test(`${width}x${height}: a War about to end is named first, and the report stays closed`, async ({ page }) => {
    await openWithNews(page, width, height, ['settler', 'peace']);
    await endPlanning(page);
    const news = page.getByTestId('urgent-news').first();
    await expect(news.locator('.urgent-label')).toHaveText(/^War with .+ ends on turn \d+$/, { timeout: 30_000 });
    await putCardsAway(page);
    await expect(report(page)).toHaveCount(0);
    await expect(news).toBeInViewport({ ratio: 1 });
    expect(await news.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
    await shot(page, `${width}-peace`);
    await news.locator('.urgent-first').click();
    await expect(report(page).locator('.rline.asked .rline-text')).toContainText('tired of War');
  });

  test(`${width}x${height}: a blocked confirmed route is named with its reason`, async ({ page }) => {
    await openWithNews(page, width, height, ['blocked']);
    await endPlanning(page);
    const news = page.getByTestId('urgent-news').first();
    await expect(news.locator('.urgent-label')).toHaveText(/ stopped moving$/, { timeout: 30_000 });
    await putCardsAway(page);
    await news.locator('.urgent-first').click();
    await expect(report(page).locator('.rline.asked')).toContainText('needs orders: the route you gave it is blocked');
    await expect(report(page).locator('.rline.asked .rline-text')).toBeInViewport({ ratio: 1 });
    await shot(page, `${width}-blocked`);
  });

  test(`desktop frame ${width}x${height}: the named news and the rest of it each open their own line`, async ({ page }) => {
    await page.addInitScript(() => { if (location.protocol.startsWith('http')) localStorage.setItem('legatum.desk-shell', '1'); });
    await openWithNews(page, width, height, ['raid', 'failed']);
    await page.keyboard.press('Shift+Enter');
    await page.locator('dialog').getByRole('button', { name: 'End turn anyway' }).click();
    const chip = page.getByTestId('desk-urgent-news'), more = page.getByTestId('desk-urgent-more');
    await expect(chip).toContainText('Barbarians will raid', { timeout: 30_000 });
    await expect(chip).toContainText('See why');
    await putCardsAway(page);
    await expect(chip).toBeInViewport({ ratio: 1 });
    await expect(more).toHaveText('1 more in report');
    expect(await page.locator('.d-chips').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
    await shot(page, `desk-${width}-two`);
    await more.click();
    await expect(report(page).locator('.rline.asked')).toContainText('can no longer build Settler');
    await page.keyboard.press('l');
    await expect(report(page)).toHaveCount(0);
    await chip.click();
    await expect(report(page).locator('.rline.asked')).toContainText('Barbarians from a camp to the north are set to raid');
    await expect(report(page).locator('.rline.asked .rline-text')).toBeInViewport({ ratio: 1 });
  });

  test(`desktop frame ${width}x${height}: a chip in the console names it`, async ({ page }) => {
    await page.addInitScript(() => { if (location.protocol.startsWith('http')) localStorage.setItem('legatum.desk-shell', '1'); });
    await openWithNews(page, width, height, ['failed', 'settler']);
    await page.keyboard.press('Shift+Enter');
    await page.locator('dialog').getByRole('button', { name: 'End turn anyway' }).click();
    const chip = page.getByTestId('desk-urgent-news');
    await expect(chip).toContainText('Settler captured', { timeout: 30_000 });
    await putCardsAway(page);
    await expect(chip).toBeInViewport({ ratio: 1 });
    await expect(report(page)).toHaveCount(0);
    await shot(page, `desk-${width}`);
    await chip.click();
    await expect(report(page).locator('.rline.asked')).toContainText('captured your Settler');
    await shot(page, `desk-${width}-report`);
  });
}
