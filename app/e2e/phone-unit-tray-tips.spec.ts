// The phone unit tray's stats explain themselves on a tap (docs/design/phone-native/02-spec.md, "Slip"): the slip is
// at most 280 px wide and never covers the tray's orders, and a bonus move is drawn in gilt. A city's long breakdowns
// scroll between the top row and the tray.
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
    for (let i = 0; i < await yields.count(); i++) {
      await yields.nth(i).tap();
      await expect(slip).toHaveCount(1);
      const s = (await slip.boundingBox())!, t = (await city.boundingBox())!, row = (await page.locator('.m-top').boundingBox())!;
      if (i === 0) await page.screenshot({ path: info.outputPath(`city-tip-${size.width}.png`) });
      expect(s.y, 'the slip starts under the top row').toBeGreaterThanOrEqual(row.y + row.height);
      expect(s.y + s.height, 'the slip ends above the city tray').toBeLessThanOrEqual(t.y);
      await slip.getByRole('button', { name: 'Close breakdown' }).tap();
      await expect(slip).toHaveCount(0);
    }
    // A supply coin's slip still opens under the coin while the tray is up, never over the top row.
    const coin = (await page.locator('.m-coin').first().boundingBox())!;
    await page.locator('.m-coin').first().tap();
    await expect(slip).toHaveCount(1);
    expect((await slip.boundingBox())!.y, 'the slip opens under its coin').toBeGreaterThanOrEqual(coin.y + coin.height);
  });
});
