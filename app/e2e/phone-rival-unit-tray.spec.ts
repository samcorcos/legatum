// A rival's unit in the phone tray: a long name wraps instead of being cut, and the class is a tag whose slip holds the
// rule (docs/design/phone-native/02-spec.md, "Icon and number, tap to explain").
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { test, expect } from './fixtures';
import type { GameWindow } from './tour/helpers';

const save = gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-race-panel-t203.current.legatum.gz', import.meta.url)))).toString('utf8');

for (const size of [{ width: 390, height: 664 }, { width: 320, height: 568 }]) test.describe(`${size.width}x${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true, deviceScaleFactor: 2 });
  test("a rival unit's name shows whole and its class explains itself", async ({ page }, info) => {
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
    for (const [kind, name] of [['AutonomousArmour', 'Autonomous Armour'], ['Artillery', 'Artillery'], ['Spearman', 'Spearman']] as const) {
      await page.evaluate((kind) => {
        const st = (window as unknown as GameWindow).legatum, s = st.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
        const own = v.units.find((u) => u.owner === v.me && u.military)!, foe = v.players.find((p) => p.team !== v.team)!;
        v.units = [...v.units.filter((u) => u.id !== 99_999), { ...own, id: 99_999, owner: foe.id, kind, name: null, promotion_choices: null }] as typeof v.units;
        st.setState({ views, techOpen: false });
        st.getState().select({ kind: 'unit', id: 99_999 });
      }, kind);
      const title = tray.getByRole('heading');
      await expect(title).toHaveText(name);
      expect(await title.evaluate((el) => el.scrollWidth - el.clientWidth), 'the name is not cut').toBeLessThanOrEqual(0);
      await page.screenshot({ path: info.outputPath(`${kind}-${size.width}.png`) });
      await tray.locator('.m-line .tip-trigger').tap();
      await expect(slip).toHaveCount(1);
      await expect(slip).toContainText(kind === 'Spearman' ? 'Beats mounted' : 'No class bonuses for or against it.');
      const s = (await slip.boundingBox())!, t = (await tray.boundingBox())!;
      await page.screenshot({ path: info.outputPath(`${kind}-slip-${size.width}.png`) });
      expect(s.y + s.height, 'the slip ends above the tray').toBeLessThanOrEqual(t.y);
      await slip.getByRole('button', { name: 'Close breakdown' }).tap();
      await expect(slip).toHaveCount(0);
    }
  });
});
