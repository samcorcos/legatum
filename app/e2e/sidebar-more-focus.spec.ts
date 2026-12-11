// With the Rivals drawer open on a real turn-20 save, a control revealed by focus or `scrollIntoView`
// must fit inside the drawer and stay clear of the "+N more empires" indicator (issue #901, item 4).
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import type { useGame } from '../src/store';
import type { PlayerView } from '../src/types';
import { test, expect } from './fixtures';
import { openRivals } from './rivalsDrawer';

type GameWindow = Window & { legatum: typeof useGame };
const save = () => gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-alliance-loop-t20.current.legatum.gz', import.meta.url)))).toString('utf8');
const SHOTS = process.env.SIDEBAR_MORE_SHOTS;

test('focus and scrollIntoView reveal whole Rivals drawer controls at 1000x600', async ({ page }) => {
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
  await openRivals(page);
  const drawer = page.getByTestId('leader-ribbon-popover');
  const more = page.getByTestId('sidebar-more');
  await expect(drawer.locator('.rv-row')).toHaveCount(8);
  await expect(drawer.getByTestId('coalition-strip').getByRole('button').first()).toBeVisible();
  await expect(more).toBeVisible();
  await expect(more).toHaveText(/^\+\d+ more empires?$/);

  const controls = await drawer.locator('button.rv-row, [data-testid="coalition-strip"] button').all();
  for (const reveal of ['focus', 'scrollIntoView'] as const) {
    let revealedBelowFold = 0;
    for (const control of controls) {
      const at = await control.evaluate((el: HTMLElement, how) => {
        const scroller = el.closest<HTMLElement>('[data-testid="leader-ribbon-popover"]')!;
        scroller.scrollTop = 0;
        const viewportTop = () => scroller.getBoundingClientRect().top + scroller.clientTop;
        const startedBelow = el.getBoundingClientRect().bottom > viewportTop() + scroller.clientHeight + 1;
        if (how === 'focus') el.focus();
        else el.scrollIntoView({ block: 'nearest' });
        const row = el.getBoundingClientRect();
        const top = viewportTop();
        const bar = scroller.parentElement?.querySelector('[data-testid="sidebar-more"]')?.getBoundingClientRect();
        return { rowTop: row.top, rowBottom: row.bottom, top, bottom: top + scroller.clientHeight,
          barTop: bar?.top, startedBelow, scrollTop: scroller.scrollTop };
      }, reveal);
      const label = `${reveal} on "${(await control.textContent())?.trim().slice(0, 24)}"`;
      if (reveal === 'focus') await expect(control).toBeFocused();
      expect(at.rowTop, label).toBeGreaterThanOrEqual(at.top - 1);
      expect(at.rowBottom, label).toBeLessThanOrEqual(Math.min(at.bottom, at.barTop ?? at.bottom) + 1);
      if (at.startedBelow) {
        expect(at.scrollTop, label).toBeGreaterThan(0);
        revealedBelowFold++;
        if (SHOTS && reveal === 'focus' && revealedBelowFold === 1) {
          await page.screenshot({ path: `${SHOTS}/1000x600-row-above-bar.png` });
        }
      }
    }
    expect(revealedBelowFold, `${reveal} reaches controls below the visible drawer`).toBeGreaterThan(0);
  }
});
