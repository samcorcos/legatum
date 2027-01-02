// Films in the real app, played from the films host: a first unit's scene and the captions on the others (#3773).
import type { Locator, Page } from '@playwright/test';
import { hasLinuxHardwareGpu, LINUX_HARDWARE_GPU_ARGS } from './chromiumGpu';
import { expect, test } from './devServer';

test.use({
  launchOptions: {
    executablePath: process.env.LEGATUM_CHROMIUM,
    ...(hasLinuxHardwareGpu() ? { args: [...LINUX_HARDWARE_GPU_ARGS] } : {}),
  },
});
const inject = (page: Page, options: Record<string, unknown>) => page.evaluate(async (o) => {
  const path = '/e2e/cinematicFixture.ts';
  await (await import(/* @vite-ignore */ path)).inject({ muted: true, ...o });
}, options);

// In landscape, film controls float over moving frames. Unit scenes redefine --ink to a light color.
async function expectFilmFocus(button: Locator) {
  await expect(button).toBeFocused();
  await expect(button).toHaveCSS('outline-color', 'rgb(243, 234, 214)');
  await expect(button).toHaveCSS('outline-style', 'solid');
  await expect(button).toHaveCSS('outline-offset', '2px');
  await expect(button).toHaveCSS('box-shadow', 'rgb(43, 36, 25) 0px 0px 0px 6px');
}

async function expectFilmHover(button: Locator, color: string, background: string) {
  await button.hover();
  // Let any hover transition (.btn is 0.12 s, .et-cine.held .et-skip is 0.5 s) finish before reading styles.
  await button.evaluate(async (el) => {
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    await Promise.allSettled(el.getAnimations().map((a) => a.finished));
  });
  await expect(button).toHaveCSS('color', color);
  await expect(button).toHaveCSS('background-color', background);
}

// A first unit's film and card are one scene (#3773): the longest words, a wide picture and a short film at every shape.
for (const viewport of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }, { width: 768, height: 1024 }, { width: 844, height: 390 }]) {
  test.describe(`unit scene ${viewport.width}x${viewport.height}`, () => {
    test.use({ viewport });
    test('plays, stops on a clear frame with every word on screen, and one press ends it', async ({ page }, info) => {
      test.setTimeout(120_000);
      await page.goto('/?client=wasm');
      await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible({ timeout: 60_000 });
      for (const [kind, name] of [['Archer', 'Archer'], ['StealthBomber', 'Stealth Bomber'], ['Biplane', 'Biplane']] as const) {
        await inject(page, { kind, faction: 'Rome' });
        const film = page.getByTestId('unit-intro-film');
        await expect(film).toHaveAttribute('data-phase', 'held', { timeout: 40_000 });
        // The last words come in 3.4 s after the film starts, which a short film's end can beat.
        await expect.poll(() => film.locator('.et-cine-stats').evaluate((el) => getComputedStyle(el).opacity)).toBe('1');
        await expect(film.getByRole('heading', { name, exact: true })).toBeVisible();
        const go = film.getByRole('button', { name: /^Continue/ });
        const guide = film.getByRole('button', { name: 'How to Play' });
        await expect(go).toBeFocused();
        if (viewport.width > viewport.height) {
          await page.keyboard.press('Tab');
          await expectFilmFocus(guide);
          await page.keyboard.press('Shift+Tab');
          await expectFilmFocus(go);
        }
        await expectFilmHover(guide, 'rgb(243, 234, 214)', 'rgba(14, 10, 5, 0.92)');
        await expectFilmHover(go, 'rgb(43, 36, 25)', 'rgb(242, 234, 216)');
        await page.mouse.move(2, 2);
        const buttons = (await film.locator('.et-cine-acts').boundingBox())!;
        const frame = (await film.locator('video').boundingBox())!;
        for (const part of await film.locator('.et-cine-pic, .et-cine-kicker, .et-cine-title, .et-cine-line, .et-cine-stats').all()) {
          const box = (await part.boundingBox())!;
          expect(box.x).toBeGreaterThanOrEqual(0);
          expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
          expect(box.y).toBeGreaterThanOrEqual(viewport.height > viewport.width ? frame.y + frame.height : 0);
          expect(box.y + box.height).toBeLessThanOrEqual(viewport.height > viewport.width ? buttons.y : viewport.height);
          expect(await part.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
        }
        for (const button of await film.locator('button').all()) {
          const box = (await button.boundingBox())!;
          expect(box.x).toBeGreaterThanOrEqual(0);
          expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
          expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
        }
        await page.screenshot({ path: info.outputPath(`${kind}-scene.png`) });
        await go.click();
        await expect(film).toHaveCount(0);
        await expect(page.getByTestId('unit-intro')).toHaveCount(0);
      }
    });
    test('a rival you knock out is one scene, or its still card', async ({ page }, info) => {
      test.setTimeout(120_000);
      await page.goto('/?client=wasm');
      await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible({ timeout: 60_000 });
      await inject(page, { eliminated: 'Aztecs' });
      const film = page.getByTestId('moment-film');
      await expect(film).toHaveAttribute('data-phase', 'held', { timeout: 40_000 });
      await expect(film.locator('.et-cine-title')).toHaveText('You defeated the Aztecs');
      await expect.poll(() => film.locator('.et-cine-line').evaluate((el) => getComputedStyle(el).opacity)).toBe('1');
      for (const part of await film.locator('.et-cine-kicker, .et-cine-title, .et-cine-line, button').all()) {
        const box = (await part.boundingBox())!;
        expect(box.x).toBeGreaterThanOrEqual(0);
        expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
        expect(box.y).toBeGreaterThanOrEqual(0);
        expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
      }
      await page.screenshot({ path: info.outputPath('fall-scene.png') });
      await film.getByRole('button', { name: /^Continue/ }).click();
      await expect(film).toHaveCount(0);
      await expect(page.locator('.moment-card')).toHaveCount(0);
      // No film: the card says it all, once, with every line in reach.
      await inject(page, { eliminated: 'Byzantium', cascade: true });
      const card = page.locator('.moment-card');
      await expect(card.getByRole('heading', { name: 'You defeated Byzantium' })).toBeVisible();
      for (const line of [/ fell · 2 other cities became barbarian camps/, 'Now barbarian camps: 2 you had not seen.']) {
        const row = card.getByText(line);
        await row.scrollIntoViewIfNeeded();
        await expect(row).toBeInViewport({ ratio: 1 });
      }
      await page.waitForTimeout(800);
      await page.screenshot({ path: info.outputPath('fall-card.png') });
      await card.getByRole('button', { name: /^Continue/ }).scrollIntoViewIfNeeded();
      const go = (await card.getByRole('button', { name: /^Continue/ }).boundingBox())!;
      expect(go.y + go.height).toBeLessThanOrEqual(viewport.height);
      await card.getByRole('button', { name: /^Continue/ }).click();
      await expect(card).toHaveCount(0);
    });
    // Every other film keeps its own page after it, and says in words what it shows.
    test('films say what they show', async ({ page }, info) => {
      test.setTimeout(120_000);
      await page.goto('/?client=wasm');
      await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible({ timeout: 60_000 });
      for (const [shot, options, kicker, title] of [
        ['contact', { meeting: 'Byzantium' }, 'First contact', 'You met Byzantium'],
        ['wonder', { wonder: 'HighlandParkFordPlant' }, 'You built', 'Highland Park Ford Plant'],
        ['era', { era: 3 }, 'Your empire has advanced', 'The Medieval Era'],
        ['opening', { opening: true, faction: 'Mongols' }, 'A new beginning', 'You lead the Mongols'],
      ] as const) {
        await inject(page, options);
        const film = page.locator('.et-cine');
        await expect(film.locator('.et-cine-title')).toHaveText(title);
        await expect(film.locator('.et-cine-kicker')).toHaveText(kicker);
        await expect.poll(() => film.locator('video').evaluate((v: HTMLVideoElement) => v.currentTime), { timeout: 25_000 }).toBeGreaterThan(2);
        const skipButton = film.getByRole('button', { name: /^Skip/ });
        await expectFilmHover(skipButton, 'rgb(243, 234, 214)', 'rgba(14, 10, 5, 0.92)');
        await page.mouse.move(2, 2);
        if (viewport.width > viewport.height) {
          await page.keyboard.press('Tab');
          await expectFilmFocus(skipButton);
        }
        const cap = (await film.locator('.et-cine-words').boundingBox())!, skip = (await skipButton.boundingBox())!;
        expect(cap.x).toBeGreaterThanOrEqual(0);
        if (viewport.height > viewport.width) expect(cap.y + cap.height).toBeLessThanOrEqual(skip.y);
        else expect(cap.x + cap.width).toBeLessThanOrEqual(skip.x);
        expect(skip.y + skip.height).toBeLessThanOrEqual(viewport.height);
        await page.screenshot({ path: info.outputPath(`${shot}-caption.png`) });
        await page.keyboard.press('Escape');
        await expect(film).toHaveCount(0);
        await page.reload();
        await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible({ timeout: 60_000 });
      }
    });
  });
}
