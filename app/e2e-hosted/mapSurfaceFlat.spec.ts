// A player on the 2D map pays nothing for 3D (issue 4794). CI's `map-3d` job runs every spec named mapSurface*.
import { existsSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { expect, type Page } from '@playwright/test';
import { hasLinuxHardwareGpu, LINUX_HARDWARE_GPU_ARGS, mergeChromiumArgs } from '../e2e/chromiumGpu';
import { E2E_RELAY, flatMap, skipPeopleIntro, testWithFailingRequests } from '../e2e/fixtures';
import { setMapSeed } from '../e2e/mapSeed';
import { endPlanning } from '../e2e/turnActions';
import { clearOverlays } from './clearOverlays';
import { takeTurns } from './firstFrameTurn';
// @ts-expect-error plain .mjs helper without types
import { startStaticServer } from './serve.mjs';

const assets = new URL('../dist/assets/', import.meta.url);
const modules = existsSync(assets) ? readdirSync(assets).filter((f) => /^legatum_map-.*\.js$/.test(f)) : [];
const mac = process.platform === 'darwin';
const gpu = process.env.LEGATUM_SOFTWARE !== '1' && (mac || hasLinuxHardwareGpu() || process.env.LEGATUM_WEBGPU === '1');

const test = testWithFailingRequests.extend<{}, { site: string }>({
  site: [async ({}, use) => {
    const server = await startStaticServer(0, fileURLToPath(new URL('../dist', import.meta.url)));
    await use(server.url);
    await server.close();
  }, { scope: 'worker' }],
  baseURL: async ({ site }, use) => { await use(site); },
  launchOptions: async ({ launchOptions }, use) => {
    await use({ ...launchOptions, args: mergeChromiumArgs(launchOptions.args, mac ? ['--use-angle=metal', '--ignore-gpu-blocklist'] : LINUX_HARDWARE_GPU_ARGS) });
  },
});

const turn = (page: Page) => page.getByTestId('turn-number');

async function choose(page: Page, name: '2D' | '3D') {
  await page.getByRole('button', { name: 'Menu', exact: true }).click();
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('group', { name: 'Map view' }).getByRole('button', { name, exact: true }).click();
}

async function nextTurn(page: Page, next: number) {
  await clearOverlays(page);
  await endPlanning(page);
  await expect(turn(page)).toHaveText(String(next), { timeout: 60_000 });
  await clearOverlays(page);
}

test('2D downloads nothing for 3D, on a fresh visit and after leaving 3D', async ({ page, baseURL, browserName }) => {
  test.skip(process.env.LEGATUM_WEB_MAP !== '1', 'Requires a build with 3D');
  test.skip(!gpu, 'Needs a real GPU');
  test.skip(browserName !== 'chromium', 'Requires Chromium');
  const origin = new URL(baseURL!).origin, asked: string[] = [];
  const files = () => asked.filter((path) => path.startsWith('/map-gpu/') && !path.endsWith('/manifest.json'));
  const solid = page.locator('canvas[data-map-surface="3d"]'), flat = page.locator('canvas.map-canvas');
  page.on('request', (request) => {
    const { pathname } = new URL(request.url());
    if (/\/(mapSurface|legatum_map|map-gpu\/)/.test(pathname)) asked.push(pathname);
  });
  const view = (name: '2D' | '3D') => page.getByRole('group', { name: 'Map view' }).getByRole('button', { name, exact: true });
  await page.route('**/*', (route) => [origin, E2E_RELAY].includes(new URL(route.request().url()).origin) ? route.continue() : route.abort('internetdisconnected'));
  // While held, a pack's list waits, so the page can't yet ask for the files it names.
  let held: Promise<void> | undefined, lists = 0;
  await page.route('**/map-gpu/**/manifest.json', async (route) => {
    lists++;
    await held;
    await route.continue().catch(() => {}); // The page gave this one up.
  });
  // A folder that also holds an older build's module could leave this page without its turns.
  expect(modules).toHaveLength(1);
  await takeTurns(page, new URL(`/assets/${modules[0]}`, baseURL));
  await page.addInitScript(skipPeopleIntro);
  await page.addInitScript(flatMap);

  await page.goto('/?client=wasm');
  // Without this the player would get 2D whatever they chose, and the test would show nothing.
  expect(await page.evaluate(() => 'gpu' in navigator)).toBe(true);
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(turn(page)).toHaveText('1', { timeout: 60_000 });
  await nextTurn(page, 2);
  expect(asked).toEqual([]);

  // The same list does see 3D arrive, models included.
  await choose(page, '3D');
  await expect(solid).toHaveCount(1, { timeout: 45_000 });
  for (const part of ['/assets/mapSurface', '/assets/legatum_map-', '/assets/legatum_map_bg-']) expect(asked.some((path) => path.startsWith(part)), part).toBe(true);
  expect(files().length).toBeGreaterThan(0);
  await view('2D').click();
  await expect(solid).toHaveCount(0);
  await expect(flat).toHaveAttribute('data-map-mode', '2d');
  asked.length = 0;
  await nextTurn(page, 3);
  expect(asked).toEqual([]);

  // Leaving while the models load: their lists were asked for, and the files they name must never be.
  let release = () => {};
  held = new Promise((resolve) => { release = resolve; });
  lists = 0;
  await choose(page, '3D');
  await expect.poll(() => lists, { timeout: 45_000 }).toBeGreaterThan(0);
  await view('2D').click();
  await expect(flat).toHaveAttribute('data-map-status', 'off');
  expect(files(), 'left before any model file').toEqual([]);
  asked.length = 0;
  release();
  // Longer than the first two waits before a missing model is asked for again (`AGAIN_MS` in mapSurface.ts: 2 s, 8 s).
  await page.waitForTimeout(12_000);
  expect(asked).toEqual([]);
});
