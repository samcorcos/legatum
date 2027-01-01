// The Empire view's side panel (issue 4798): its Overview early and late, with one player and two, and where Return goes from it.
// Needs a site built with LEGATUM_WEB_MAP=1, Chromium and a graphics card; skipped otherwise. `EmpirePanel.test.tsx` runs everywhere.
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { openSaveFile } from '../autosave';
import { clearOverlays } from '../../e2e-hosted/clearOverlays';
import type { PlayerView } from '../../src/types';
import { hasLinuxHardwareGpu, LINUX_HARDWARE_GPU_ARGS, mergeChromiumArgs } from '../chromiumGpu';
import { shot, SIZES, type GameWindow } from './helpers';

const engine = process.env.LEGATUM_E2E_BROWSER ?? 'chromium';
test.skip(engine === 'firefox' || engine === 'webkit', 'the 3D run needs Chromium');
test.skip(!existsSync(fileURLToPath(new URL('../../dist/map-gpu', import.meta.url))), 'the site was built without the 3D map');
test.use({ channel: 'chromium', launchOptions: { args: mergeChromiumArgs(['--enable-unsafe-webgpu', '--ignore-gpu-blocklist'], hasLinuxHardwareGpu() ? LINUX_HARDWARE_GPU_ARGS : []) } });

type MapWindow = GameWindow & { legatumMap: { camera: { zoom: number; table?: { empire?: number } } } };
const share = (page: Page) => page.evaluate(() => (window as unknown as MapWindow).legatumMap.camera.table?.empire ?? 0);

async function open(page: Page, save: string, turn: number) {
  await page.addInitScript(() => localStorage.setItem('legatum.map-view.v1', '3d'));
  await openSaveFile(page, `${save}.current.legatum.gz`, { waitTurn: turn, timeout: 90_000, url: '/?client=wasm&empirezoom=1' });
  test.skip(!await page.evaluate(async () => !!await (navigator as unknown as { gpu?: { requestAdapter(): Promise<unknown> } }).gpu?.requestAdapter()), 'no graphics card');
  await clearOverlays(page);
  await expect(page.locator('canvas.map-canvas')).toHaveAttribute('data-map-mode', '3d', { timeout: 60_000 });
  await empire(page);
}

async function empire(page: Page) {
  await page.getByRole('button', { name: 'Empire', exact: true }).click();
  await expect.poll(() => share(page), { timeout: 20_000 }).toBe(1);
}

/** Gold and every material are in the panel's window before any scrolling. */
async function fits(page: Page) {
  const over = await page.locator('.ep-body').evaluate((body) => {
    const foot = body.getBoundingClientRect().bottom;
    return { scrolled: body.scrollTop, sideways: body.scrollWidth - body.clientWidth,
      below: ['.ep-gold', '.ep-materials'].filter((s) => (body.querySelector(s)?.getBoundingClientRect().bottom ?? 0) > foot + 1) };
  });
  expect(over).toEqual({ scrolled: 0, sideways: 0, below: [] });
}

const change = (page: Page, edit: (v: PlayerView) => void) => page.evaluate((code) => {
  const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]);
  (new Function('v', `(${code})(v)`))(v);
  store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
}, edit.toString());

for (const size of SIZES) test.describe(`the Empire view ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(180_000);

  test('an early turn, and Return goes to the next decision', async ({ page }) => {
    await open(page, 'p892-alliance-loop-t20', 20);
    await expect(page.locator('.turn-details')).toHaveCount(0);
    await fits(page);
    await shot(page, size, 'early');
    // Return takes a unit's decision to the close map, and leaves a city's here.
    for (let i = 0; i < 4; i++) {
      await page.keyboard.press('Enter');
      const kind = await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection?.kind);
      if (!kind) break;
      if (kind === 'city') { expect(await share(page)).toBe(1); continue; }
      await expect.poll(() => share(page), { timeout: 20_000 }).toBe(0);
      await shot(page, size, 'return-to-a-unit');
      // The next decision never brings the far map back by itself.
      await page.keyboard.press('Enter');
      await page.waitForTimeout(1500);
      expect(await share(page)).toBe(0);
      break;
    }
  });

  test('a late turn with a city under attack', async ({ page }) => {
    await open(page, 'p892-race-panel-t203', 203);
    await fits(page);
    await shot(page, size, 'late');
  });

  test('nine materials on an ordinary turn, an open city and two players', async ({ page }) => {
    await open(page, 'sidebar-mid-t117', 117);
    await change(page, (v) => {
      const like = v.stockpiles![0]!;
      v.stockpiles = (['Iron', 'Niter', 'Coal', 'Oil', 'Silicon', 'Steel', 'Munitions', 'Machines', 'Microchips'] as const)
        .map((kind, i) => ({ ...like, kind, revealed: true, held: i * 155, set_aside: 0, set_aside_by: [], income: { total: i % 4, parts: [] }, coming: [i % 4, 2 * (i % 4)], deposits: [] }));
    });
    await expect(page.locator('.ep-materials tbody tr')).toHaveCount(9);
    await fits(page);
    await shot(page, size, 'nine-materials');
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), id = s.views![s.seat]!.cities.find((c) => c.owner === s.views![s.seat]!.me)!.id;
      s.openDecision({ kind: 'city', id, label: '' });
    });
    await expect(page.locator('.city-panel')).toBeVisible();
    expect(await share(page)).toBe(1);
    await shot(page, size, 'open-city');
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = s.views![s.seat]!;
      s.select(null);
      const other = v.players.find((p) => p.id !== v.me)!, own = v.players.find((p) => p.id === v.me)!;
      const seat = (n: number, name: string, p: typeof own, ready: boolean) => ({ seat: n, name, player: p.id, faction: p.faction, connected: true, ready, orders: 3 });
      store.setState({
        client: Object.assign(Object.create(s.client), { kind: 'remote' }), humans: [s.seat],
        net: { status: { is_local: true, phase: 'playing', seats: [] }, mySeat: s.seat, conn: 'open', turnSecondsLeft: 95, seats: [seat(s.seat, 'Ada', own, false), seat(s.seat + 1, 'Bartholomew', other, true)] },
      } as never);
    });
    await page.locator('.empire-panel .sidebar-turn-more > summary').click();
    await shot(page, size, 'two-players');
  });
});
