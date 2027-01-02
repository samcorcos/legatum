// Opens a saved game in the Empire view, for its tours. They need a site built with LEGATUM_WEB_MAP=1, Chromium and a graphics card.
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { openSave, readSaveFile } from '../autosave';
import { hasLinuxHardwareGpu, LINUX_HARDWARE_GPU_ARGS, mergeChromiumArgs } from '../chromiumGpu';
import { clearOverlays } from '../../e2e-hosted/clearOverlays';
import type { PlayerView } from '../../src/types';
import type { GameWindow } from './helpers';

type MapWindow = GameWindow & { legatumMap: { camera: { zoom: number; table?: { empire?: number } } } };

/** What Chromium needs to draw the 3D map. */
export const MAP_ARGS = mergeChromiumArgs(['--enable-unsafe-webgpu', '--ignore-gpu-blocklist'], hasLinuxHardwareGpu() ? LINUX_HARDWARE_GPU_ARGS : []);

/** Skips a spec where the 3D map can't run. */
export function needsTheMap() {
  const engine = process.env.LEGATUM_E2E_BROWSER ?? 'chromium';
  test.skip(engine === 'firefox' || engine === 'webkit', 'the 3D run needs Chromium');
  test.skip(!existsSync(fileURLToPath(new URL('../../dist/map-gpu', import.meta.url))), 'the site was built without the 3D map');
}

export const share = (page: Page) => page.evaluate(() => (window as unknown as MapWindow).legatumMap.camera.table?.empire ?? 0);
export const zoom = (page: Page) => page.evaluate(() => (window as unknown as MapWindow).legatumMap.camera.zoom);

/** Opens a save on the 3D map, close in, with the Empire view switched on. `text`: the save's own text, when a test has changed it. `hints`: with the advisor's tips on. */
export async function openMap(page: Page, save: string, turn: number, text = readSaveFile(`${save}.current.legatum.gz`), hints?: boolean) {
  await page.addInitScript(() => localStorage.setItem('legatum.map-view.v1', '3d'));
  await openSave(page, text, { waitTurn: turn, timeout: 90_000, url: '/?client=wasm', ...(hints ? { hints } : {}) });
  test.skip(!await page.evaluate(async () => !!await (navigator as unknown as { gpu?: { requestAdapter(): Promise<unknown> } }).gpu?.requestAdapter()), 'no graphics card');
  await clearOverlays(page);
  await toEmpire(page);
}

/** Into the Empire view, once the 3D map is up. */
export async function toEmpire(page: Page) {
  await expect(page.locator('canvas.map-canvas')).toHaveAttribute('data-map-mode', '3d', { timeout: 60_000 });
}
/** Before the Industrial Age the view is locked: this begins it. */
export const beginIndustrialAge = (page: Page) => changeView(page, (v) => { v.world_age = Math.max(v.world_age, 5); });

export async function openEmpire(page: Page, save: string, turn: number) {
  await openMap(page, save, turn);
  await showEmpire(page);
}
/** From the close map to the Empire view, by its button. */
export async function showEmpire(page: Page) {
  await beginIndustrialAge(page);
  await page.getByRole('button', { name: 'Empire', exact: true }).click();
  await expect.poll(() => share(page), { timeout: 20_000 }).toBe(1);
}

/** Edits the view on screen. `edit` runs in the page, so it can use nothing from outside itself. */
export const changeView = (page: Page, edit: (v: PlayerView) => void) => page.evaluate((code) => {
  const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = structuredClone(s.views![s.seat]);
  (new Function('v', `(${code})(v)`))(v);
  store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
}, edit.toString());
