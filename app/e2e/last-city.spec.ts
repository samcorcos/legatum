// Every city of yours is occupied (#4448): with the advisor on, nothing covers the city the map opens on, and the turn
// button leads there only while an order could still save you. Real engine, on a save laid over with a lost war.
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import { openGame, readSaveFile } from './autosave';
import { test, expect } from './fixtures';
import { withFront, type Front } from './limitedWarSave';
import { SIZES } from './tour/helpers';

const SHOTS = process.env.LEGATUM_SHOTS;
const INDIA = 2, SPARTA = 7;
/** Sparta holds every Indian city. `units`: whether India still has the army it had. */
function fallen(units: boolean): string {
  const game = (JSON.parse(readSaveFile('sidebar-mid-t119.current.legatum.gz')) as { game: string }).game;
  const cities = Object.values((JSON.parse(game) as { cities: Record<string, { id: number; owner: number }> }).cities);
  const lost = cities.filter((c) => c.owner === INDIA).map((c) => c.id);
  const edit: Front['edit'] = (s) => { if (!units) for (const [id, u] of Object.entries(s.units)) if (u.owner === INDIA) delete s.units[id]; };
  return withFront(game, { me: INDIA, enemy: SPARTA, lost, edit });
}
type Store = { legatum: typeof useGame };
const state = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as Store).legatum.getState(), v = s.views![s.seat]!;
  return { focus: s.focus?.hex, selection: s.selection, cities: v.cities.filter((c) => c.occupied_from === v.me).map((c) => ({ id: c.id, pos: c.pos })), units: v.units.filter((u) => u.owner === v.me).map((u) => u.pos) };
});

for (const { name, width, height } of SIZES) for (const units of [false, true]) test(`every city occupied, ${units ? 'with an army' : 'no units left'} (${name})`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await openGame(page, fallen(units), { turn: 119, hints: true });
  const at = await state(page);
  expect(units ? at.units : at.cities.map((c) => c.pos)).toContainEqual(at.focus);
  await expect(page.getByTestId('last-city-alert')).toBeInViewport({ ratio: 1 });
  // A rival about to win brings the advisor forward at any other time.
  await page.evaluate((sparta) => {
    const store = (window as unknown as Store).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]!), team = v.players[sparta]!.team;
    v.standings = v.standings.map((x) => (x.team === team ? { ...x, vp: 9, fought: true } : x));
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
  }, SPARTA);
  // The War weariness lesson is due in this position: long enough for its card to have come up.
  await page.waitForTimeout(2500);
  await expect(page.getByTestId('advisor')).toHaveCount(0);
  await expect(page.locator('.command-bar')).toHaveCount(0);
  // He may wait where he can be asked, but never over a city the player has to win back.
  expect(await page.evaluate((cities) => {
    const him = document.querySelector('.advisor-figure')?.getBoundingClientRect(), map = (window as unknown as { legatumMap: { toScreen(h: unknown): { x: number; y: number } } }).legatumMap;
    return !!him && cities.some((pos) => { const p = map.toScreen(pos); return p.x > him.left && p.x < him.right && p.y > him.top && p.y < him.bottom; });
  }, at.cities.map((c) => c.pos))).toBe(false);
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/last-city-${units ? 'army' : 'none'}-${name}.png` });
  const main = page.locator('.cta');
  await expect(page.getByRole('button', { name: /^Ready anyway|^End turn anyway/ })).toBeEnabled();
  // The Spartans can impose Peace this turn, so without an army nothing helps and the button stays as it was.
  if (!units) return expect(main).toContainText('Choose research');
  await expect(main).toContainText('All your cities are occupied');
  await main.click();
  expect(at.cities.map((c) => c.id)).toContain(((await state(page)).selection as { id: number }).id);
  await expect(main).not.toContainText('occupied');
  if (SHOTS) { await page.waitForTimeout(1000); await page.screenshot({ path: `${SHOTS}/last-city-open-${name}.png` }); }
});
