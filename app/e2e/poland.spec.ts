import { test as base, expect } from '@playwright/test';
import { createServer } from 'vite';
import { skipPeopleIntro } from './fixtures';
import { chooseCapitalProduction } from './opening';
import { dismissInterstitials, endPlanning } from './turnActions';
import { newestAutosave } from './autosave';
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
    if (process.env.POLAND_SHOTS) await page.screenshot({ path: `${process.env.POLAND_SHOTS}/poland-sheet-${size.width}.png` });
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
    if (process.env.POLAND_SHOTS) await page.screenshot({ path: `${process.env.POLAND_SHOTS}/poland-game-${size.width}.png` });
  });
}
