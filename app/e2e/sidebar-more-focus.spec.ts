// The "+N more empires" bar is stuck to the foot of the sidebar's scroll area. A row or button brought into view by
// the keyboard (Tab) or by `scrollIntoView` must stop above the bar, never half hidden under it (issue #901, item 4).
// Staged on a real turn-20 save at 1000x600, where the race list is longer than the column.
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import type { useGame } from '../src/store';
import type { PlayerView } from '../src/types';
import { test, expect } from './fixtures';

type GameWindow = Window & { legatum: typeof useGame };
const save = () => gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-alliance-loop-t20.current.legatum.gz', import.meta.url)))).toString('utf8');
const SHOTS = process.env.SIDEBAR_MORE_SHOTS;

test('a control scrolled into view in the sidebar stops above the "+N more empires" bar at 1000x600', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 600 });
  await page.addInitScript((save) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, save());
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('20', { timeout: 90_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  // A runaway leader on 5 VP: its row gets the coalition strip, which pushes the rows after it down to the bar.
  await page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    const v: PlayerView = structuredClone(s.views![s.seat]);
    const others = v.standings.map((x) => x.team).filter((t) => t !== v.team);
    v.standings = v.standings.map((x) => ({ ...x, target: 10, vp: x.team === others[0] ? 5 : 2 }));
    v.diplomacy.met = [...new Set([...(v.diplomacy.met ?? []), ...others])];
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
  });
  const scroll = page.locator('.right-sidebar .sidebar-scroll');
  const more = page.getByTestId('sidebar-more');
  await expect(page.getByTestId('coalition-strip')).toBeVisible();
  await expect(more).toBeVisible();

  const controls = scroll.locator('.rv-row, [data-testid="coalition-strip"] button');
  const count = await controls.count();
  expect(count).toBeGreaterThan(3);
  let stoppedAtBar = 0;
  for (const reveal of ['focus', 'scrollIntoView'] as const) {
    for (let i = 0; i < count; i++) {
      const control = controls.nth(i);
      await scroll.evaluate((el) => { el.scrollTop = 0; });
      await expect(more).toBeVisible();
      await control.evaluate((el: HTMLElement, how) => (how === 'focus' ? el.focus() : el.scrollIntoView({ block: 'nearest' })), reveal);
      const at = await control.evaluate((el) => {
        const b = el.getBoundingClientRect();
        const bar = document.querySelector('[data-testid="sidebar-more"]')?.getBoundingClientRect();
        const area = document.querySelector('.right-sidebar .sidebar-scroll')!;
        return { bottom: b.bottom, barTop: bar ? bar.top : null, scrolled: area.scrollTop > 0 };
      });
      if (at.barTop === null) continue; // every empire is in view: there is no bar to hide under
      expect(at.bottom, `${reveal}: "${(await control.textContent())?.slice(0, 24)}" stops above the bar`).toBeLessThanOrEqual(at.barTop + 1);
      if (at.scrolled) {
        stoppedAtBar++;
        if (SHOTS && stoppedAtBar === 1) await page.screenshot({ path: `${SHOTS}/1000x600-row-above-bar.png` });
      }
    }
  }
  // The check means something only if some control had to be scrolled up from under the bar.
  expect(stoppedAtBar).toBeGreaterThan(0);
});
