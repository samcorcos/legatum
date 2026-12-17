// The phone-native shell (?mobile=1, docs/design/phone-native/02-spec.md): the map owns the screen, and a new player
// can follow the advisor through turn 1 on it. The 390 px column is the gate (clear map 70% on the turn, 65% with a
// unit selected); 320 px may fall at most 8 points below it.
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { setMapSeed } from './mapSeed';
import type { GameWindow } from './tour/helpers';

const SIZES = [{ width: 390, height: 664, idle: 70, unit: 65 }, { width: 320, height: 568, idle: 62, unit: 57 }] as const;
/** Everything the shell floats over the map: its own pieces (a faction's readout, the map tools, and the tray's miniature, which stands proud of it, included), the advisor's line and the map's Lens. */
const CHROME = '.m-fl, .m-mini, [data-testid="advisor"], .map-lenses, .map-touch-card';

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

const turn = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; });
async function startTurnOne(page: Page) {
  await page.goto('/?client=wasm&mobile=1');
  await page.getByRole('button', { name: /^(Single Player|New game)/ }).tap();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
  await expect.poll(() => turn(page)).toBe(1);
}

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`phone shell at ${size.width}×${size.height}`, () => {
  test.use({ viewport: { width: size.width, height: size.height }, hasTouch: true, isMobile: true });

  test('the map keeps its share of the screen on the turn and with a unit selected', async ({ page }) => {
    test.setTimeout(120_000);
    await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: true, seen: ['welcome'] })));
    await startTurnOne(page);
    const select = (scout: boolean) => page.evaluate((scout) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = s.views![s.seat];
      store.setState({ selection: scout ? { kind: 'unit', id: v.units.find((u) => u.owner === v.me && u.kind === 'Scout')!.id } : null });
    }, scout);
    await select(false);
    await expect(page.locator('.m-next')).toBeVisible();
    await expect.poll(() => clearMap(page), { message: 'clear map on the turn' }).toBeGreaterThanOrEqual(size.idle);
    await select(true);
    const tray = page.getByTestId('mobile-unit-tray');
    await expect(tray).toBeVisible();
    // The tray slides in: measure where it comes to rest.
    await expect.poll(async () => { const a = await tray.boundingBox(); await page.waitForTimeout(120); const b = await tray.boundingBox(); return !!a && !!b && a.y === b.y; }).toBe(true);
    await expect.poll(() => clearMap(page), { message: 'clear map with a unit selected' }).toBeGreaterThanOrEqual(size.unit);
  });

  test('a city alarm sits beside the faction readout, never over it', async ({ page }) => {
    test.setTimeout(120_000);
    await startTurnOne(page);
    // Mark the capital as attacked last turn on a copy of the view, as the engine would report it, and make the
    // seat Egypt with its Royal Tomb under way (the rail's one faction readout).
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), views = structuredClone(s.views!);
      const v = views[s.seat]!;
      v.cities.find((c) => c.owner === v.me)!.detail!.attacked_last_turn = true;
      v.players.find((p) => p.id === v.me)!.faction = 'Egypt';
      v.actions = { ...(v.actions ?? {}), tomb: { working: true, turns: 6, target: 15 } } as typeof v.actions;
      store.setState({ views });
    });
    const alarm = page.getByTestId('mobile-alarm'), reserve = page.locator('.m-extras .m-readout');
    await expect(alarm).toBeVisible();
    await expect(reserve).toBeVisible();
    const a = (await alarm.boundingBox())!, r = (await reserve.boundingBox())!;
    expect(a.x >= r.x + r.width || a.x + a.width <= r.x || a.y >= r.y + r.height || a.y + a.height <= r.y, `alarm ${JSON.stringify(a)} clear of reserve ${JSON.stringify(r)}`).toBe(true);
    expect(a.x + a.width, 'the alarm stays on screen').toBeLessThanOrEqual(page.viewportSize()!.width);
    // A tap on either reaches it.
    for (const [el, box] of [[alarm, a], [reserve, r]] as const)
      expect(await el.evaluate((e, [x, y]) => e.contains(document.elementFromPoint(x!, y!)), [box.x + box.width / 2, box.y + box.height / 2])).toBe(true);
  });

  test('following the advisor ends turn 1', async ({ page }) => {
    test.setTimeout(150_000);
    await startTurnOne(page);
    const card = page.getByTestId('advisor'), ring = page.getByTestId('advisor-ring');
    await expect(card).toBeVisible();
    const vp = page.viewportSize()!;
    let last = '', repeats = 0;
    for (let step = 0; step < 40 && (await turn(page)) === 1; step++) {
      // The map's tile card is the bottom surface while it is up (the advisor's line steps back): confirm on it.
      const confirm = page.locator('.map-touch-card').getByRole('button', { name: /^Confirm/ });
      if (await confirm.count()) { await confirm.tap(); await page.waitForTimeout(700); continue; }
      await expect(card).toBeVisible();
      const text = await card.innerText();
      // A step that names something highlighted or marked has its ring (a card further along a sideways row is scrolled in first).
      if (/highlighted|marked/.test(text)) await expect(ring, `the ring shows for: ${text}`).toBeVisible();
      const box = await ring.count() ? await ring.boundingBox() : null;
      // The advisor's line (not its card inside Research or a placement) stands clear above a sheet or the turn plaque once a sheet has slid in (a unit's tray carries the line in its own foot).
      await expect.poll(() => card.evaluate((el) => {
        if (el.matches('.welcome, .in-dialog, .in-placement')) return true;
        const line = el.getBoundingClientRect();
        // A tray (a unit's or a city's) carries the line inside its own foot, the padding kept for it.
        return [...document.querySelectorAll('.m-shell > .phone-sheet, .m-next, .m-city-host > :not(.m-dim), .m-tray')].filter((e) => e.getBoundingClientRect().height).every((e) => {
          const r = e.getBoundingClientRect();
          return line.bottom <= r.top + 1 || (e.matches('.m-tray') && line.top >= r.bottom - parseFloat(getComputedStyle(e).paddingBottom) - 1 && line.bottom <= r.bottom + 1);
        });
      }), { message: `the advisor's line is not covered: ${text}` }).toBe(true);
      const key = `${text}|${box ? `${Math.round(box.x + box.width / 2)},${Math.round(box.y + box.height / 2)}` : ''}`;
      repeats = key === last ? repeats + 1 : 0;
      last = key;
      if (box && repeats < 2) {
        const x = box.x + box.width / 2, y = box.y + box.height / 2;
        expect(x > 0 && y > 0 && x < vp.width && y < vp.height, `the ring is on screen: ${text}`).toBe(true);
        await page.touchscreen.tap(x, y);
      } else {
        // A lesson with nothing to tap, or one a tap does not finish, is closed with its own button, as a player would.
        const button = card.getByRole('button').first();
        expect(await button.count(), `a step with no ring has a button: ${text}`).toBeGreaterThan(0);
        const b = (await button.boundingBox())!;
        expect(await button.evaluate((el, [x, y]) => el.contains(document.elementFromPoint(x!, y!)), [b.x + b.width / 2, b.y + b.height / 2]),
          `the card's button is uncovered: ${text}`).toBe(true);
        await button.tap();
      }
      await page.waitForTimeout(700);
    }
    await expect.poll(() => turn(page), { timeout: 30_000 }).toBe(2);
  });
});
