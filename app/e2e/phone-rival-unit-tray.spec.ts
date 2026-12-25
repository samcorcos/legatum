// A rival's unit in the phone tray: a long name wraps instead of being cut, and the class is a tag whose slip holds the
// rule (docs/design/phone-native/02-spec.md, "Icon and number, tap to explain").
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import type { GameWindow } from './tour/helpers';

const save = gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-race-panel-t203.current.legatum.gz', import.meta.url)))).toString('utf8');

async function openSave(page: Page) {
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
}

for (const size of [{ width: 390, height: 664 }, { width: 320, height: 568 }]) test.describe(`${size.width}x${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true, deviceScaleFactor: 2 });
  test("a rival unit's name shows whole and its class explains itself", async ({ page }, info) => {
    test.setTimeout(150_000);
    await openSave(page);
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

  test('the × keeps its tap area beside four stats, and a long reason stays under its own order', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openSave(page);
    const tray = page.getByTestId('mobile-unit-tray');
    const become = (kind: string, stats: object) => page.evaluate(({ kind, stats }) => {
      const st = (window as unknown as GameWindow).legatum, s = st.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
      const own = v.units.find((u) => u.owner === v.me && u.military)!;
      Object.assign(own, { kind, name: null, promotion_choices: null, hp: 100, upgrade_to: undefined, upgrade_need: null, ...stats });
      v.research.known = v.research.known.filter((t) => t !== 'MechanisedWarfare');
      st.setState({ views, techOpen: false });
      st.getState().select({ kind: 'unit', id: own.id });
    }, { kind, stats });
    await become('RocketArtillery', { ranged: 88, range: 3, strength: 60 });
    await expect(tray.locator('.m-st')).toHaveCount(4);
    await page.screenshot({ path: info.outputPath(`four-stats-${size.width}.png`) });
    // How much of the ×'s 44 px square a tap reaches, down its middle.
    const reach = await tray.locator('.m-x').evaluate((x) => {
      const b = x.getBoundingClientRect(), cx = b.x + b.width / 2, cy = b.y + b.height / 2;
      return Array.from({ length: 44 }, (_, i) => document.elementFromPoint(cx, cy - 21.5 + i)).filter((el) => x.contains(el)).length;
    });
    expect(reach, 'the × answers over its whole height').toBeGreaterThanOrEqual(43);
    await become('Infantry', { ranged: 0, range: 0, strength: 60 });
    const reason = tray.locator('.m-orb small', { hasText: 'Needs Mechanised Warfare' });
    await expect(reason).toBeVisible();
    expect(await reason.evaluate((el) => getComputedStyle(el).color === getComputedStyle(el.parentElement!).color), 'a blocked order is muted, not red').toBe(true);
    await page.screenshot({ path: info.outputPath(`long-reason-${size.width}.png`) });
    for (const small of await tray.locator('.m-orb small').all()) expect(await small.evaluate((el) => el.scrollWidth - el.clientWidth), 'a reason fits its column').toBeLessThanOrEqual(0);
    const orbs = await tray.locator('.m-orb').evaluateAll((els) => els.map((el) => { const b = el.getBoundingClientRect(); return [b.left, b.right] as const; }));
    for (const [i, [left, right]] of orbs.entries()) {
      expect(right - left, 'each order keeps room for its 48 px circle').toBeGreaterThanOrEqual(48);
      if (i) expect(left, 'orders do not overlap').toBeGreaterThanOrEqual(orbs[i - 1]![1]);
    }
    // The unit page has no limit of five: six orders, two with long reasons, wrap instead of running past the edge.
    await tray.getByRole('button', { name: 'More' }).tap();
    const page6 = page.locator('.m-unit-orbs');
    await expect(page6).toBeVisible();
    await page6.evaluate((row) => {
      const labels = [['Move', ''], ['Explore', ''], ['Auto-fire', ''], ['Join', 'Lucerne'], ['Upgrade', 'Needs Military Engineering'], ['Siege', 'Not in your territory']];
      const one = row.querySelector('.m-orb')!;
      row.replaceChildren(...labels.map(([label, why]) => {
        const orb = one.cloneNode(false) as HTMLElement, small = document.createElement('small');
        orb.append(one.querySelector('u')!.cloneNode(true), label!); small.textContent = why!;
        if (why) orb.append(small);
        return orb;
      }));
    });
    const right = await page6.locator('.m-orb').evaluateAll((els) => Math.max(...els.map((el) => el.getBoundingClientRect().right)));
    expect(right, 'every order is on screen').toBeLessThanOrEqual(size.width - 8);
    expect(await page.locator('.m-unit-page .m-sheet-body').evaluate((el) => el.scrollWidth - el.clientWidth), 'the page never scrolls sideways').toBeLessThanOrEqual(0);
    await page.screenshot({ path: info.outputPath(`six-orders-${size.width}.png`) });
  });
});
