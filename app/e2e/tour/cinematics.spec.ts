import { test, expect } from '../fixtures';
import { gameOverCoreSave } from '../../src/test/gameOverFixture';
import { loadFixture, type GameWindow } from './helpers';
import type { Locator } from '@playwright/test';

async function expectResultFits(card: Locator, viewport: { width: number; height: number }) {
  if (viewport.width <= 600) {
    for (const crest of await card.locator('.gr-crest .crest').all()) expect((await crest.boundingBox())!.width).toBeLessThanOrEqual(36);
  }
  for (const part of await card.locator('.gr-title, .gr-reason, .gr-row, [data-go-primary]').all()) {
    const box = (await part.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
    expect(await part.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
  }
}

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
      await expect(video).toHaveAttribute('src', /^https:\/\/cinematics\.playlegatum\.com\//);
      expect((await page.request.get('/')).headers()['content-security-policy']).toContain("media-src 'self' https://cinematics.playlegatum.com;");
      await expect.poll(() => video.evaluate((v: HTMLVideoElement) => v.currentTime)).toBeGreaterThan(0.1);
      await expect.poll(() => video.evaluate((v: HTMLVideoElement) => v.videoWidth)).toBeGreaterThan(0);
      const skip = film.getByRole('button', { name: /^Skip/ });
      await expect(skip).toBeFocused();
      const box = (await skip.boundingBox())!;
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
      if (viewport.width < viewport.height) {
        // Upright phone: the whole landscape frame shows edge to edge, letterboxed, with its title above.
        const frame = (await video.boundingBox())!;
        expect(frame.width).toBeCloseTo(viewport.width, 0);
        expect(frame.height).toBeCloseTo(viewport.width * 9 / 16, 0);
        expect(await video.evaluate((v) => getComputedStyle(v).objectFit)).toBe('contain');
        const caption = (await film.locator('.et-cine-title').boundingBox())!;
        expect(caption.y + caption.height).toBeLessThanOrEqual(frame.y);
        expect(box.y).toBeGreaterThanOrEqual(frame.y + frame.height);
      } else await expect(film.locator('.et-cine-title')).toBeHidden();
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
        await expectResultFits(card, viewport);
      }
      await page.screenshot({ path: info.outputPath(`${kind}-card.png`), animations: 'disabled' });
      if (kind === 'opening') {
        const title = (await card.locator('.et-title').boundingBox())!;
        expect(title.x).toBeGreaterThanOrEqual(0);
        expect(title.x + title.width).toBeLessThanOrEqual(viewport.width);
        expect(await card.locator('.et-title').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
      }
      await page.keyboard.press('Escape');
      await expect(card).toHaveCount(0);
    });
    test('team victory: both portraits and the shared result fit', async ({ page }, info) => {
      await page.emulateMedia({ reducedMotion: 'reduce' });
      await loadFixture(page, gameOverCoreSave('team-victory'), 164);
      const card = page.locator('dialog.gameover');
      await expect(card.locator('.gr-title')).toHaveText('Victory');
      await expect(card.locator('.gr-frame')).toHaveCount(2);
      await expectResultFits(card, viewport);
      await page.mouse.move(2, 2);
      await page.screenshot({ path: info.outputPath('team-victory-card.png'), animations: 'disabled' });
    });
    test('observer: neutral settled result fits without a personal film', async ({ page }, info) => {
      await page.emulateMedia({ reducedMotion: 'reduce' });
      await loadFixture(page, gameOverCoreSave('victory'), 164);
      await page.evaluate(() => {
        const store = (window as unknown as GameWindow).legatum;
        store.setState((s) => ({ observer: { ...s.observer, active: true } }));
      });
      const card = page.locator('dialog.gameover');
      await expect(card.locator('.gr-title')).toHaveText('India wins');
      await expect(card.locator('video')).toHaveCount(0);
      await expect(page.getByTestId('game-reveal')).toHaveAttribute('data-settled', 'true');
      await expectResultFits(card, viewport);
      await page.mouse.move(2, 2);
      await page.screenshot({ path: info.outputPath('observer-card.png'), animations: 'disabled' });
    });
  });
}
