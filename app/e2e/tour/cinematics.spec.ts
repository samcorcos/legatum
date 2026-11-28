import { test, expect } from '../fixtures';
import { gameOverCoreSave } from '../../src/test/gameOverFixture';
import { loadFixture } from './helpers';

for (const viewport of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }, { width: 390, height: 844 }]) {
  test.describe(`cinematics ${viewport.width}x${viewport.height}`, () => {
    test.use({ viewport });
    for (const kind of ['opening', 'victory', 'defeat'] as const) test(`${kind}: real playback, skip, focus and settled card`, async ({ page }, info) => {
      test.setTimeout(90_000);
      if (kind === 'opening') {
        await page.addInitScript(() => localStorage.setItem('legatum.intro.v1', 'on'));
        await page.goto('/?client=wasm');
        await page.getByRole('button', { name: /^Single Player/ }).click();
        await page.getByRole('button', { name: /^Start game/ }).click();
      } else await loadFixture(page, gameOverCoreSave(kind === 'victory' ? 'victory' : 'rival-victory'), 164);
      const film = page.getByTestId(`${kind}-cinematic`);
      await expect(film).toBeVisible({ timeout: 60_000 });
      const video = film.locator('video');
      await expect.poll(() => video.evaluate((v: HTMLVideoElement) => v.currentTime)).toBeGreaterThan(0.1);
      await expect.poll(() => video.evaluate((v: HTMLVideoElement) => v.videoWidth)).toBeGreaterThan(0);
      const skip = film.getByRole('button', { name: /^Skip/ });
      await expect(skip).toBeFocused();
      const box = (await skip.boundingBox())!;
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
      await page.mouse.move(2, 2);
      await page.screenshot({ path: info.outputPath(`${kind}-film.png`) });
      await page.keyboard.press('Tab');
      await expect(skip).toBeFocused();
      await page.keyboard.press('Escape');
      await expect(film).toHaveCount(0);
      const card = kind === 'opening' ? page.getByTestId('people-intro') : page.locator('dialog.gameover');
      await expect(card).toBeVisible();
      await page.keyboard.press('Escape');
      await expect(card).toBeVisible();
      const primary = card.locator(kind === 'opening' ? '[data-primary-action]' : '[data-go-primary]');
      await expect(primary).toBeFocused();
      await page.waitForTimeout(650);
      if (kind !== 'opening') {
        await page.keyboard.press('Enter');
        await expect(page.getByTestId('game-reveal')).toHaveAttribute('data-settled', 'true');
      }
      await page.screenshot({ path: info.outputPath(`${kind}-card.png`), animations: 'disabled' });
      if (kind === 'opening') {
        const title = (await card.locator('.pi-title').boundingBox())!;
        expect(title.x).toBeGreaterThanOrEqual(0);
        expect(title.x + title.width).toBeLessThanOrEqual(viewport.width);
        expect(await card.locator('.pi-title').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
      }
      await page.keyboard.press('Escape');
      await expect(card).toHaveCount(0);
    });
  });
}
