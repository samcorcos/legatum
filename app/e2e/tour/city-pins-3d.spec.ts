// City pins on the 3D table, the default where there is a graphics card: a pin's head stands over the tile behind it, and a
// click there still means the pin. Needs a site built with LEGATUM_WEB_MAP=1, Chromium and a graphics card; skipped otherwise.
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { test, expect } from '../fixtures';
import { wallsFixture } from '../../src/test/wallsFixture';
import { coreFixture } from '../../src/test/coreFixture';
import type { Hex } from '../../src/types';
import { hexPoint, loadFixture, parkMouse, shot, SIZES, type GameWindow } from './helpers';

// Known before a browser starts, so no other engine is asked for a Chromium channel.
const engine = process.env.LEGATUM_E2E_BROWSER ?? 'chromium';
test.skip(engine === 'firefox' || engine === 'webkit', 'the 3D run needs Chromium');
test.skip(!existsSync(fileURLToPath(new URL('../../dist/map-gpu', import.meta.url))), 'the site was built without the 3D map');
test.use({ channel: 'chromium', launchOptions: { args: ['--enable-unsafe-webgpu', '--ignore-gpu-blocklist'] } });

interface PinMap { hexAt(x: number, y: number): Hex; cityPins: { hex: Hex; rect: { x: number; y: number; w: number; h: number } }[]; camera: { zoom: number }; redraw(): void }

for (const size of SIZES) test.describe(`city pins on the 3D table ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test('a click on a pin takes it off, however the table leans', async ({ page }) => {
    test.setTimeout(120_000);
    await page.addInitScript(() => localStorage.setItem('legatum.map-view.v1', '3d'));
    const { fixture } = wallsFixture();
    await loadFixture(page, coreFixture(fixture), fixture.turn);
    test.skip(!await page.evaluate(async () => !!await (navigator as unknown as { gpu?: { requestAdapter(): Promise<unknown> } }).gpu?.requestAdapter()), 'no graphics card');
    const canvas = page.locator('canvas.map-canvas');
    await expect(canvas).toHaveAttribute('data-map-mode', '3d', { timeout: 60_000 });
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await page.getByTestId('pins-button').click();
    await page.locator('.settle-recommendations [data-settle-rank="1"]').click();
    const card = page.locator('.map-touch-card[data-settlement="true"]');
    await expect(card).toBeVisible();
    const hex = await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().focus!.hex);
    await card.getByRole('button', { name: /close/i }).first().click();
    const stored = () => page.evaluate(() => Object.values(JSON.parse(localStorage.getItem('legatum.city-pins.v1') ?? '{}') as Record<string, Hex[]>)[0] ?? []);
    const pins = () => page.evaluate(() => (window as unknown as { legatumMap: PinMap }).legatumMap.cityPins);
    let crossed = 0;
    for (const [lean, zooms] of [['normal', [1]], ['low', [1, 0.3]]] as const) {
      if (lean === 'low') for (let i = 0; i < 3; i++) await page.getByRole('button', { name: 'View from the side' }).click();
      for (const zoom of zooms) for (const occupied of [false, true]) {
        await page.evaluate(({ hex, zoom, occupied }) => {
          const w = window as unknown as GameWindow & { legatumMap: PinMap }, s = w.legatum.getState(), v = structuredClone(s.views![0]);
          const unit = v.units.find((u) => u.owner === v.me)!, home = v.cities.find((c) => c.owner === v.me)!.pos;
          unit.pos = occupied ? hex : home;
          w.legatum.setState({ views: [v, ...s.views!.slice(1)] });
          w.legatumMap.camera.zoom = zoom;
          w.legatumMap.redraw();
        }, { hex, zoom, occupied });
        await page.waitForTimeout(900);
        const at = await hexPoint(page, hex);
        await page.mouse.click(at.x, at.y);
        await expect.poll(stored).toEqual([hex]);
        await expect.poll(async () => (await pins()).length).toBe(1);
        await parkMouse(page);
        await shot(page, size, `3d-${lean}-${zoom}-${occupied ? 'unit' : 'open'}`);
        const [{ rect }] = await pins(), map = (await canvas.boundingBox())!;
        const head = { x: rect.x + rect.w / 2, y: rect.y + 3 };
        // With pinning off the same point means the ground there.
        await page.keyboard.press('n');
        const under = await page.evaluate(({ x, y }) => (window as unknown as { legatumMap: PinMap }).legatumMap.hexAt(x, y), head);
        await page.keyboard.press('n');
        if (under.q !== hex.q || under.r !== hex.r) crossed++;
        await page.mouse.click(map.x + head.x, map.y + head.y);
        await expect.poll(stored).toEqual([]);
      }
    }
    expect(crossed).toBeGreaterThan(0);
  });
});
