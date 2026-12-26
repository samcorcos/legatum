import { test, expect } from './fixtures';
import { seedGame } from './autosave';
import type { Hex } from '../src/types';
import { coreFixture } from '../src/test/coreFixture';
import { keshigFixture } from '../src/test/keshigFixture';
import { MELEE_VS_MOUNTED_LABEL } from '../src/combat';

type MapWindow = Window & { legatumMap: { camera: { zoom: number }; redraw(): void; toScreen(h: Hex): { x: number; y: number } } };

test('the Mongol faction sheet reflects the horse discount and no Medieval Siege restriction', async ({ page }) => {
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
  const stage = page.locator('dialog[data-testid="faction-stage"][open]');
  await page.getByRole('option', { name: 'Mongols' }).click();
  const sheet = stage.getByTestId('faction-sheet');
  await expect(sheet).not.toContainText('buy no Siege before the Medieval era');
  await expect(sheet).not.toContainText('capture a city with a Workshop');
  await expect(sheet).toContainText('Horse-mounted units cost 33% less Production and Gold.');
  await expect(sheet).toContainText('You never build or upgrade Walls');
  await expect(sheet.locator('.pc').first()).toContainText('109');
});

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`Keshig forecast shows the charge card with the shot option and explains out-of-range targets at ${size.width}x${size.height}`, async ({ page }) => {
    test.setTimeout(120_000);
    const fx = keshigFixture();
    await seedGame(page, coreFixture(fx.fixture), { turn: 60, names: ['Temujin', 'Pericles'] });
    await page.setViewportSize(size);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('60');
    await expect(page.locator('.loading-screen')).toHaveCount(0);
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await page.evaluate((id) => (window as unknown as { legatum: { getState(): { select(s: unknown): void } } }).legatum.getState().select({ kind: 'unit', id }), fx.keshig);
    const hoverOn = async (h: Hex, wanted: string) => {
      await page.evaluate((c) => { const w = window as unknown as MapWindow; w.legatumMap.camera.zoom = 1.0; (window as unknown as { legatum: { getState(): { jumpTo(h: Hex): void } } }).legatum.getState().jumpTo(c); w.legatumMap.redraw(); }, fx.centre);
      const b = await page.locator('[data-game-map]').boundingBox();
      await expect.poll(() => page.evaluate((c) => {
        const m = (window as unknown as MapWindow).legatumMap;
        const r = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        const q = m.toScreen(c);
        return Math.hypot(q.x - r.width / 2, q.y - r.height / 2) < 6;
      }, fx.centre), { timeout: 8000 }).toBe(true).catch(() => undefined);
      await expect.poll(async () => {
        const p = await page.evaluate((hex) => (window as unknown as MapWindow).legatumMap.toScreen(hex), h);
        await page.mouse.move(b!.x + p.x + 3, b!.y + p.y + 3);
        await page.mouse.move(b!.x + p.x, b!.y + p.y, { steps: 3 });
        return page.locator(wanted).isVisible();
      }, { intervals: [400, 800, 1000, 2000] }).toBe(true);
    };
    await hoverOn(fx.spearmanAt, '[data-testid="forecast-shot-alt"]');
    const card = page.locator('.forecast').filter({ has: page.getByTestId('forecast-shot-alt') });
    await expect(card.locator('.forecast-kind')).toContainText('Right-click');
    await expect(page.getByTestId('forecast-shot-alt')).toContainText('R, then click');
    await expect(card.locator('.forecast-sides')).toBeVisible();
    await expect(card.locator('.forecast-bd')).toContainText(`${MELEE_VS_MOUNTED_LABEL}`);
    const box = (await card.boundingBox())!;
    expect(box.y, 'inside the window, top').toBeGreaterThanOrEqual(0);
    expect(box.y + box.height, 'inside the window, bottom').toBeLessThanOrEqual(size.height + 0.5);
    expect(await card.evaluate((el) => el.scrollHeight - el.clientHeight), 'the card is not cut off').toBeLessThanOrEqual(1);
    await hoverOn(fx.archerAt, '[data-testid="forecast-shot-why"]');
    await expect(page.getByTestId('forecast-shot-why')).toContainText('No shot from here');
    await expect(page.getByTestId('forecast-shot-why')).toContainText('Right-click to charge it');
    await page.mouse.move(size.width - 2, size.height - 2);
    await expect(page.locator('.unit-panel').getByRole('button', { name: /Ranged Attack/ })).toBeVisible();
    await expect(page.locator('.unit-panel').getByRole('button', { name: /Move or attack/ })).toBeVisible();
  });
}
