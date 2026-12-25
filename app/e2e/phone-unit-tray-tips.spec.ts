// The phone unit tray's stats explain themselves on a tap (docs/design/phone-native/02-spec.md, "Slip"): the slip is
// at most 280 px wide and never covers the tray's orders, and a bonus move is drawn in gilt. A city's long breakdowns
// scroll between the top row and the tray, with the × in reach, and a tip outside a tray leaves the turn button clear.
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { test, expect } from './fixtures';
import type { GameWindow } from './tour/helpers';

const save = gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-race-panel-t203.current.legatum.gz', import.meta.url)))).toString('utf8');

for (const size of [{ width: 390, height: 664 }, { width: 320, height: 568 }]) test.describe(`${size.width}x${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true, deviceScaleFactor: 2 });
  test('a tapped stat explains itself above the tray, clear of the orders', async ({ page }, info) => {
    test.setTimeout(150_000);
    await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
    await page.addInitScript((save) => {
      if (!location.protocol.startsWith('http')) return;
      localStorage.setItem('legatum.autosave.v1', save);
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    }, save);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Continue/ }).tap();
    await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; }), { timeout: 90_000 }).toBeGreaterThan(1);
    await expect(page.locator('.loading-screen')).toHaveCount(0);
    const tray = page.getByTestId('mobile-unit-tray'), slip = page.locator('.tip-bubble:visible');
    // One of the player's units that can shoot (every stat shows), standing on a road in the view.
    await page.evaluate(() => {
      const st = (window as unknown as GameWindow).legatum, s = st.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
      const unit = v.units.find((u) => u.owner === v.me && u.military && u.ranged > 0 && u.max_moves <= 3)!;
      unit.promotion_choices = null; // a waiting promotion opens its own tray
      const col = unit.pos.q + ((unit.pos.r - (unit.pos.r & 1)) >> 1);
      v.tiles[unit.pos.r * v.width + col]!.road = 1;
      st.setState({ views, techOpen: false });
      st.getState().select({ kind: 'unit', id: unit.id });
    });
    await expect(tray).toBeVisible();
    expect(await tray.locator('.move-pips i.bonus').count(), 'the road adds gilt pips').toBeGreaterThan(0);
    const stats = tray.locator('.m-st');
    for (let i = 0; i < await stats.count(); i++) {
      await stats.nth(i).tap();
      await expect(slip).toHaveCount(1);
      const s = (await slip.boundingBox())!, t = (await tray.boundingBox())!;
      if (i === 1) await page.screenshot({ path: info.outputPath(`moves-tip-${size.width}.png`) });
      expect(s.width).toBeLessThanOrEqual(280);
      expect(s.y).toBeGreaterThanOrEqual(0);
      expect(s.y + s.height, 'the slip ends above the tray').toBeLessThanOrEqual(t.y);
      await slip.getByRole('button', { name: 'Close breakdown' }).tap();
      await expect(slip).toHaveCount(0);
    }
    // A city's yields have the longest breakdowns: they scroll between the top row and the city's tray.
    await page.evaluate(() => {
      const st = (window as unknown as GameWindow).legatum, s = st.getState(), v = s.views![s.seat]!;
      st.getState().select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id });
    });
    const city = page.getByTestId('city-tray'), yields = city.locator('.m-cstat');
    await expect(city).toBeVisible();
    expect(await yields.count(), 'the city tray shows its yields').toBeGreaterThan(3);
    let scrolled = 0;
    for (let i = 0; i < await yields.count(); i++) {
      await yields.nth(i).tap();
      await expect(slip).toHaveCount(1);
      const s = (await slip.boundingBox())!, t = (await city.boundingBox())!, row = (await page.locator('.m-top').boundingBox())!;
      if (i === 0) await page.screenshot({ path: info.outputPath(`city-tip-${size.width}.png`) });
      const grow = await yields.nth(i).getByTestId('city-stat-grow').count() > 0;
      if (grow) await page.screenshot({ path: info.outputPath(`grow-tip-${size.width}.png`) });
      await expect(slip.getByText('it claims one of the nearest unowned tiles'), 'only the growth slip says how the next tile is picked').toHaveCount(grow ? 1 : 0);
      expect(s.y, 'the slip starts under the top row').toBeGreaterThanOrEqual(row.y + row.height);
      expect(s.y + s.height, 'the slip ends above the city tray').toBeLessThanOrEqual(t.y);
      // Scrolled to its end, the last line shows whole and the × has not moved.
      const close = slip.getByRole('button', { name: 'Close breakdown' }), before = (await close.boundingBox())!;
      if (await slip.evaluate((el) => { el.scrollTop = el.scrollHeight; return el.scrollTop > 0; })) {
        scrolled++;
        const last = (await slip.locator('.bd > :last-child').boundingBox())!;
        expect(last.y + last.height, 'the last line can be reached').toBeLessThanOrEqual(s.y + s.height);
        if (i === 0) await page.screenshot({ path: info.outputPath(`city-tip-end-${size.width}.png`) });
      }
      expect((await close.boundingBox())!.y, 'the × stays put').toBeCloseTo(before.y, 0);
      await slip.getByRole('button', { name: 'Close breakdown' }).tap();
      await expect(slip).toHaveCount(0);
    }
    if (size.width === 320) expect(scrolled, 'a breakdown was long enough to scroll').toBeGreaterThan(0);
    // The city page's yields: the slip stays under the top row there too.
    await page.getByTestId('city-tray-page').tap();
    const big = page.getByTestId('city-page-yields').locator('.m-cstat');
    await expect(big.first()).toBeVisible();
    for (let i = 0; i < await big.count(); i++) {
      await big.nth(i).tap();
      await expect(slip).toHaveCount(1);
      const s = (await slip.boundingBox())!, own = (await big.nth(i).boundingBox())!, row = (await page.locator('.m-top').boundingBox())!;
      if (i === 0) await page.screenshot({ path: info.outputPath(`city-page-tip-${size.width}.png`) });
      expect(s.y, 'the slip starts under the top row').toBeGreaterThanOrEqual(row.y + row.height);
      expect(s.y >= own.y + own.height || s.y + s.height <= own.y, 'the slip leaves its own figure clear').toBe(true);
      await slip.getByRole('button', { name: 'Close breakdown' }).tap();
    }
    await page.getByTestId('city-page-close').tap();
    // A supply coin's slip still opens under the coin while the tray is up, never over the top row.
    const coin = (await page.locator('.m-coin').first().boundingBox())!;
    await page.locator('.m-coin').first().tap();
    await expect(slip).toHaveCount(1);
    expect((await slip.boundingBox())!.y, 'the slip opens under its coin').toBeGreaterThanOrEqual(coin.y + coin.height);
    const under = (await slip.boundingBox())!;
    expect(under.y + under.height, 'the slip ends above the open tray').toBeLessThanOrEqual((await city.boundingBox())!.y);
    await slip.getByRole('button', { name: 'Close breakdown' }).tap();
    // A build's own tray is taller: every coin's slip still fits between the top row and it, clear of its coin.
    await city.locator('.m-bcard').first().tap();
    const build = page.getByTestId('build-detail'), coins = page.locator('.m-coin');
    await expect(build).toBeVisible();
    const coal = page.getByTestId('supply-Coal');
    await expect(coal, 'the Coal coin is up').toBeVisible();
    for (let i = 0; i < await coins.count(); i++) {
      await coins.nth(i).tap();
      await expect(slip).toHaveCount(1);
      await page.screenshot({ path: info.outputPath(`build-coin-${i}-${size.width}.png`) });
      const s = (await slip.boundingBox())!, own = (await coins.nth(i).boundingBox())!;
      expect(s.y + s.height, `coin ${i}: the slip ends above the build tray`).toBeLessThanOrEqual((await build.boundingBox())!.y);
      expect(s.y >= own.y + own.height || s.y + s.height <= own.y || s.x + s.width <= own.x || s.x >= own.x + own.width, `coin ${i}: the slip leaves its coin clear`).toBe(true);
      await slip.getByRole('button', { name: 'Close breakdown' }).tap();
    }
    // The Coal slip shows the spare before any scroll, even with six users above the fold's worth, and its last line can be reached.
    await page.evaluate(() => {
      const st = (window as unknown as GameWindow).legatum, s = st.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
      const mine = v.cities.filter((c) => c.owner === v.me), supply = v.supply!.find((x) => x.resource === 'Coal')!;
      supply.used = { total: 6, parts: Array.from({ length: 6 }, (_, i) => [`Factory in ${mine[i % mine.length]!.name}`, 1]) };
      st.setState({ views });
    });
    await coal.tap();
    await expect(slip).toHaveCount(1);
    const coalSlip = (await slip.boundingBox())!, spare = (await slip.locator('.bd-total').first().boundingBox())!;
    expect(spare.y + spare.height, 'the Spare line shows without a scroll').toBeLessThanOrEqual(coalSlip.y + coalSlip.height);
    // The rows sit close, but the link keeps its whole 44 px of height: its box alone would not show a row lying over it.
    const live = await slip.locator('.supply-show-map').first().evaluate((el) => {
      el.scrollIntoView({ block: 'center' }); // the spare comes first, so a short slip can start with the link half in view
      const r = el.getBoundingClientRect(), x = r.left + r.width / 2;
      return Array.from({ length: Math.floor(r.height) }, (_, i) => document.elementFromPoint(x, r.top + i + 0.5)).filter((hit) => hit === el).length;
    });
    expect(live, 'the link takes taps over its full height').toBeGreaterThanOrEqual(43);
    await slip.evaluate((el) => { el.scrollTop = el.scrollHeight; });
    const lastRow = (await slip.locator('.bd > :last-child').last().boundingBox())!;
    expect(lastRow.y + lastRow.height, 'the last line can be reached').toBeLessThanOrEqual(coalSlip.y + coalSlip.height);
    await page.screenshot({ path: info.outputPath(`coal-end-${size.width}.png`) });
    await slip.getByRole('button', { name: 'Close breakdown' }).tap();
    // With nothing selected, the treasury's slip ends above the turn button.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    const turn = page.locator('.m-turn');
    await expect(turn).toBeVisible();
    await page.locator('.m-treasury').tap();
    await expect(slip).toHaveCount(1);
    await page.screenshot({ path: info.outputPath(`treasury-tip-${size.width}.png`) });
    const gold = (await slip.boundingBox())!;
    expect(gold.y + gold.height, 'the slip ends above the turn button').toBeLessThanOrEqual((await turn.boundingBox())!.y);
    // Opened again after a scroll, it starts at its top.
    await slip.evaluate((el) => { el.scrollTop = el.scrollHeight; });
    await slip.getByRole('button', { name: 'Close breakdown' }).tap();
    await page.locator('.m-treasury').tap();
    await expect(slip).toHaveCount(1);
    expect(await slip.evaluate((el) => el.scrollTop), 'a slip opens at its top').toBe(0);
    await slip.getByRole('button', { name: 'Close breakdown' }).tap();
    // Over the open This turn sheet it leaves the sheet's button clear.
    await turn.tap();
    const foot = page.locator('.m-sheet-foot');
    await expect(foot).toBeVisible();
    await page.locator('.m-treasury').tap();
    await expect(slip).toHaveCount(1);
    await page.screenshot({ path: info.outputPath(`sheet-treasury-${size.width}.png`) });
    // The sheet slides in for 200 ms, and the slip is placed again where it stops.
    await expect.poll(async () => {
      const over = (await slip.boundingBox())!;
      return (await foot.boundingBox())!.y - over.y - over.height;
    }, "the slip ends above the sheet's button").toBeGreaterThanOrEqual(0);
  });
});
