import { test as base, expect } from '@playwright/test';
import { createServer } from 'vite';
import { skipPeopleIntro } from './fixtures';
import { chooseCapitalProduction } from './opening';
import { dismissInterstitials, endPlanning } from './turnActions';
import { newestAutosave } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { polandFixture } from '../src/test/uniquePiecesFixture';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { setMapSeed } from './mapSeed';

const test = base.extend<{}, { devURL: string }>({
  devURL: [async ({}, use) => {
    const server = await createServer({ server: { host: '127.0.0.1', port: 0, strictPort: false } });
    await server.listen();
    try {
      const address = server.httpServer!.address();
      if (!address || typeof address === 'string') throw new Error('Vite did not bind');
      await use(`http://127.0.0.1:${address.port}`);
    } finally { await server.close(); }
  }, { scope: 'worker' }],
  baseURL: async ({ devURL }, use) => { await use(devURL); },
});

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`Poland can start, play and resume at ${size.width}x${size.height}`, async ({ page }) => {
    test.setTimeout(120_000);
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));
    await page.setViewportSize(size);
    await page.addInitScript(skipPeopleIntro);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    await page.getByRole('option', { name: 'Poland' }).click();
    await expect(stage).toContainText('Grain Trade');
    await expect(stage).toContainText('Winged Hussar');
    await expect(stage).toContainText('Cloth Hall');
    await expect(stage).toContainText('General Muster');
    for (const image of await stage.locator('img').all()) {
      await expect.poll(() => image.evaluate((el: HTMLImageElement) => el.complete && el.naturalWidth > 0)).toBe(true);
    }
    if (process.env.POLAND_SHOTS) await page.screenshot({ animations: 'disabled', path: `${process.env.POLAND_SHOTS}/poland-sheet-${size.width}.png` });
    await page.keyboard.press('Enter');
    await expect(stage).toBeHidden();
    await expect(page.getByRole('button', { name: /^Seat 1 faction:/ })).toContainText('Poland');
    await page.getByRole('button', { name: /^Start game/ }).click();
    await chooseCapitalProduction(page);
    for (let turn = 2; turn <= 4; turn++) {
      await dismissInterstitials(page);
      await endPlanning(page);
      await expect(page.getByTestId('turn-number')).toHaveText(String(turn));
    }
    const before = (await newestAutosave(page))!;
    expect(before).toMatchObject({ client: 'wasm', turn: 4 });
    expect(JSON.parse(before.game).players[0].faction).toBe('Poland');
    await page.reload();
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('4');
    await expect.poll(async () => (await newestAutosave(page))?.savedAt).not.toBe(before.savedAt);
    expect((await newestAutosave(page))!.game).toBe(before.game);
    await dismissInterstitials(page);
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText('5');
    expect(errors).toEqual([]);
    if (process.env.POLAND_SHOTS) await page.screenshot({ animations: 'disabled', path: `${process.env.POLAND_SHOTS}/poland-game-${size.width}.png` });
  });
}


type MapWindow = Window & { legatum: typeof useGame; legatumMap: { camera: { zoom: number }; redraw(): void; toScreen(h: Hex): { x: number; y: number } } };
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`Poland’s city, muster and charge surfaces at ${size.width}x${size.height}`, async ({ page }) => {
    test.setTimeout(120_000);
    await page.setViewportSize(size);
    const setup = polandFixture();
    await page.addInitScript(({ game }) => {
      localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 40, names: ['Poland', 'Athens'], savedAt: new Date().toISOString(), game }));
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    }, { game: coreFixture(setup.fixture) });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('40');
    await page.evaluate((id) => {
      const w = window as unknown as MapWindow;
      const s = w.legatum.getState(); s.set({ techOpen: false }); s.select({ kind: 'city', id });
    }, setup.city);
    const city = page.locator('.city-panel');
    await expect(city).toContainText('Cloth Hall');
    const clothHall = city.locator('.production-choice[data-item="b:Market"]');
    await clothHall.scrollIntoViewIfNeeded();
    await expect(clothHall).toContainText('+5');
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    if (process.env.POLAND_SHOTS) await page.screenshot({ animations: 'disabled', path: `${process.env.POLAND_SHOTS}/poland-city-${size.width}.png` });
    const gold = city.locator('.cp-yield').filter({ has: page.locator('.cp-yield-l', { hasText: /^Gold$/ }) });
    await gold.click();
    await expect(page.locator('.tip-bubble:visible')).toContainText('Grain trade');
    if (process.env.POLAND_SHOTS) await page.screenshot({ animations: 'disabled', path: `${process.env.POLAND_SHOTS}/poland-grain-${size.width}.png` });
    await page.keyboard.press('Escape');
    await page.evaluate(({ at, id }) => {
      const w = window as unknown as MapWindow;
      w.legatum.getState().select({ kind: 'unit', id }); w.legatum.getState().jumpTo(at);
      w.legatumMap.camera.zoom = 1.3; w.legatumMap.redraw();
    }, { at: setup.centre, id: setup.hussar });
    await expect(page.locator('.unit-panel')).toContainText('Winged Hussar');
    const goal = page.locator('.sidebar-goal > summary');
    await goal.click();
    await expect(page.locator('.sidebar-goal')).toContainText('mounted');
    if (process.env.POLAND_SHOTS) await page.screenshot({ animations: 'disabled', path: `${process.env.POLAND_SHOTS}/poland-muster-${size.width}.png` });
    const b = (await page.locator('[data-game-map]').boundingBox())!;
    await expect.poll(async () => {
      const p = await page.evaluate((h) => (window as unknown as MapWindow).legatumMap.toScreen(h), setup.enemyAt);
      await page.mouse.move(b.x + p.x + 3, b.y + p.y + 3);
      await page.mouse.move(b.x + p.x, b.y + p.y, { steps: 3 });
      return page.locator('.forecast').isVisible();
    }).toBe(true);
    await expect(page.locator('.forecast')).toContainText('Winged Hussar charge');
    const box = (await page.locator('.forecast').boundingBox())!;
    expect(box.y + box.height).toBeLessThanOrEqual(size.height + 1);
    if (process.env.POLAND_SHOTS) await page.screenshot({ animations: 'disabled', path: `${process.env.POLAND_SHOTS}/poland-charge-${size.width}.png` });
  });
}

test('Polish Hussar remains readable on grass, desert and forest at normal and far zoom', async ({ browser, baseURL }) => {
  test.setTimeout(120_000);
  for (const terrain of ['Grassland', 'Desert', 'Forest'] as const) {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    const setup = polandFixture();
    setup.fixture.terrain = setup.fixture.terrain.map((t) => t === 'Plains' ? terrain : t);
    await page.addInitScript((game) => {
      localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 40, names: ['Poland', 'Athens'], savedAt: new Date().toISOString(), game }));
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    }, coreFixture(setup.fixture));
    await page.goto(`${baseURL}/?client=wasm`);
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('40');
    await page.evaluate(({ at, id }) => {
      const w = window as unknown as MapWindow;
      const s = w.legatum.getState(); s.set({ techOpen: false }); s.select({ kind: 'unit', id }); s.jumpTo(at);
    }, { at: setup.centre, id: setup.hussar });
    await expect(page.locator('.unit-panel')).toContainText('Winged Hussar');
    await page.waitForLoadState('networkidle');
    for (const [label, zoom] of [['normal', 1.2], ['far', 0.7]] as const) {
      await page.evaluate(async (zoom) => {
        const w = window as unknown as MapWindow;
        w.legatumMap.camera.zoom = zoom; w.legatumMap.redraw();
        await new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
      }, zoom);
      if (process.env.POLAND_SHOTS) await page.screenshot({ animations: 'disabled', path: `${process.env.POLAND_SHOTS}/poland-map-${terrain.toLowerCase()}-${label}.png` });
    }
    await page.close();
  }
});
