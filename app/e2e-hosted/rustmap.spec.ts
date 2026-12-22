// The Rust map (crates/render in WebAssembly) behind ?rustmap=1, on the hosted build under its real security headers.
//   scripts/build-wasm.sh && scripts/build-rustmap.sh && scripts/build-web.sh --skip-wasm
//   cd app && npm run e2e:hosted -- rustmap
// Without the package (scripts/build-rustmap.sh) only the first test applies. That the flag costs nobody else a download
// is checked in e2e/turn-flow.spec.ts. WebGPU needs a real graphics card (LEGATUM_WEBGPU=1 also runs the map on it, on a Mac).
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { clearOverlays } from './clearOverlays';
import type { useGame } from '../src/store';

type Stats = { backend: string; frames: number; settled: boolean };
type MapWindow = Window & {
  legatum: typeof useGame;
  legatumRustMap?: { camera: { x: number; y: number; zoom: number }; redraw(): void; stats: Stats };
};

const save = readFileSync(new URL('../../crates/wasm/tests/fixtures/saves/p892-sea-rect-t141.current.legatum', import.meta.url), 'utf8');
const assets = new URL('../dist/assets/', import.meta.url);
const built = existsSync(assets) && readdirSync(assets).some((f) => /^legatum_rustmap_bg-.*\.wasm$/.test(f));

const webgpu = process.env.LEGATUM_WEBGPU === '1';
test.use({ viewport: { width: 1000, height: 600 }, ...(webgpu ? { launchOptions: { args: ['--enable-gpu', '--use-angle=metal', '--enable-unsafe-webgpu'] } } : {}) });

async function open(page: Page, query: string) {
  const errors: string[] = [];
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  page.on('pageerror', (e) => errors.push(e.message));
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.addInitScript((game) => {
    localStorage.setItem('legatum.autosave.v1', game);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, save);
  await page.goto(`/?client=wasm${query}`);
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.map-wrap canvas').first()).toBeVisible({ timeout: 60_000 });
  return errors;
}

const settled = (page: Page) => page.waitForFunction(() => (window as unknown as MapWindow).legatumRustMap?.stats.settled, null, { timeout: 120_000 });
const stats = (page: Page) => page.evaluate(() => { const { backend, frames } = (window as unknown as MapWindow).legatumRustMap!.stats; return { backend, frames }; });
const camera = (page: Page) => page.evaluate(() => ({ ...(window as unknown as MapWindow).legatumRustMap!.camera }));

/** How many different colours the map shows on a grid of points: a blank canvas has one. */
async function colours(page: Page): Promise<number> {
  const shot = (await page.screenshot()).toString('base64');
  return page.evaluate(async (b64) => {
    const img = new Image();
    img.src = `data:image/png;base64,${b64}`;
    await img.decode();
    const c = document.createElement('canvas');
    [c.width, c.height] = [img.width, img.height];
    const g = c.getContext('2d')!;
    g.drawImage(img, 0, 0);
    const seen = new Set<string>();
    for (let y = 10; y < img.height; y += 20) for (let x = 10; x < img.width; x += 20) seen.add(g.getImageData(x, y, 1, 1).data.join());
    return seen.size;
  }, shot);
}

test('a map that cannot start gives way to the ordinary one', async ({ page }) => {
  await page.route(/legatum_rustmap_bg-.*\.wasm$/, (route) => route.abort());
  await open(page, '&rustmap=1');
  await expect(page.locator('canvas[data-game-map]')).toBeVisible({ timeout: 60_000 });
  await expect(page.locator('[data-rust-map]')).toHaveCount(0);
});

for (const [query, backend] of [['webgl2', 'webgl2'], ...(webgpu ? [['1', 'webgpu']] : [])]) {
  test(`draws the game, pans, zooms and follows a new view with ${backend}`, async ({ page }) => {
    test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
    const errors = await open(page, `&rustmap=${query}`);
    await settled(page);
    expect((await stats(page)).backend).toBe(backend);
    // Leave only the map on screen.
    await clearOverlays(page);
    await page.addStyleTag({ content: '.game > *:not(.map-wrap) { visibility: hidden !important; }' });
    // A pan by the pointer: the land under it moves with it.
    const before = await camera(page);
    await page.mouse.move(500, 300);
    await page.mouse.down();
    await page.mouse.move(420, 260, { steps: 4 });
    await page.mouse.up();
    const panned = await camera(page);
    expect(panned.x - before.x).toBeCloseTo(80 / before.zoom, 3);
    expect(panned.y - before.y).toBeCloseTo(40 / before.zoom, 3);
    await page.mouse.wheel(0, -200);
    await expect.poll(async () => (await camera(page)).zoom).toBeGreaterThan(before.zoom);
    await settled(page);
    // A new view of the same game is drawn without starting again.
    const { frames } = await stats(page);
    await page.evaluate(() => {
      const game = (window as unknown as MapWindow).legatum;
      const { views, seat } = game.getState();
      game.setState({ views: views!.map((v, i) => (i === seat ? { ...v, units: [] } : v)) });
    });
    await expect.poll(async () => (await stats(page)).frames).toBeGreaterThan(frames);
    expect(await colours(page)).toBeGreaterThan(100);
    expect(errors).toEqual([]);
  });
}

test('a lost graphics context gives way to the ordinary map', async ({ page, browser }) => {
  test.skip(!built, 'scripts/build-rustmap.sh has not made the package');
  await open(page, '&rustmap=webgl2');
  await settled(page);
  // The graphics process dies, as when a driver restarts. The reply may never come.
  void (await browser.newBrowserCDPSession()).send('Browser.crashGpuProcess').catch(() => {});
  await expect(page.locator('canvas[data-game-map]')).toBeVisible({ timeout: 60_000 });
  await expect(page.locator('[data-rust-map]')).toHaveCount(0);
});
