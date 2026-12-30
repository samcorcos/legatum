// The phone title (2026-12-11; mobile/pregame/beforeMap.css): the iPhone showed the wordmark cut off at both edges and
// the footer running over the menu. The title must fit the width, keep its rows 44px tall, stand at the foot in thumb
// reach and keep its painting edge to edge. Setup, the picker and Multiplayer are phone pages (phone-pregame-native.spec.ts).
import { devices, type Page } from '@playwright/test';
import { test, expect } from './fixtures';

/** Visible elements (with text of their own, or controls) that run past the left or right edge. */
const overflowing = (page: Page) => page.evaluate(() => {
  const bad: string[] = [];
  for (const el of document.querySelectorAll('body *')) {
    const cs = getComputedStyle(el);
    if (cs.display === 'none' || cs.visibility === 'hidden' || el.closest('.title-art, .world-backdrop, .guide-nav, .fs-gallery, svg, canvas')) continue;
    const b = el.getBoundingClientRect();
    if (!b.width || !b.height || b.bottom < 0 || b.top > innerHeight) continue;
    const own = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim());
    // gate-allow: a CSS selector of this test, not app text
    if ((own || el.matches('button, input, select')) && (b.left < -1 || b.right > innerWidth + 1)) bad.push(el.className || el.tagName);
  }
  return bad;
});

for (const name of ['iPhone SE', 'iPhone 13'] as const) test.describe(`before the map on ${name}`, () => {
  const { defaultBrowserType: _, ...device } = devices[name];
  test.use(device);

  test('the title fits the width, clear of the footer, and Settings goes back to it', async ({ page }) => {
    await page.goto('/?client=wasm');
    await expect(page.locator('html')).toHaveClass(/\bm-phone\b/);
    const primary = page.getByRole('button', { name: /^New game/ });
    await expect(primary).toBeVisible();
    await page.waitForTimeout(1000); // the menu rises in
    expect(await overflowing(page)).toEqual([]);
    const menu = (await page.locator('.title-menu').boundingBox())!, main = (await primary.boundingBox())!;
    expect(main.x).toBeGreaterThanOrEqual(menu.x);
    expect(main.x + main.width).toBeLessThanOrEqual(menu.x + menu.width);
    for (const b of await page.locator('.title-actions .btn.big:visible').all()) expect((await b.boundingBox())!.height).toBeGreaterThanOrEqual(44);
    // The painting is the screen: no version line over it, the menu stands at the foot in thumb reach, Settings is a
    // gear in the top corner, and a dead Continue (no saved game) is left out.
    await expect(page.locator('.title-foot')).toHaveCount(0);
    await expect(page.locator('.title-frame')).toBeHidden();
    const last = (await page.locator('.title-actions > .btn.big:visible').last().boundingBox())!;
    expect(last.y + last.height).toBeGreaterThan(page.viewportSize()!.height * 0.75);
    expect(last.y + last.height).toBeLessThanOrEqual(page.viewportSize()!.height);
    await expect(page.getByRole('button', { name: /^Continue/ })).toBeHidden();
    const gear = page.getByRole('button', { name: 'Settings' });
    const g = (await gear.boundingBox())!;
    expect(g.width).toBeGreaterThanOrEqual(44);
    expect(g.y).toBeLessThan(80);
    await gear.tap();
    await expect(page.getByTestId('settings-version')).toBeAttached();
    await page.getByRole('button', { name: 'Close settings' }).tap();
    await expect(primary).toBeVisible();
    // Multiplayer's page and its Back are in phone-pregame-native (it needs the relay's list).
  });
});

test.describe('browser note on a phone', () => {
  const { defaultBrowserType: _, ...device } = devices['Pixel 7'];
  test.use({ ...device, userAgent: 'Mozilla/5.0 (Android 14; Mobile; rv:133.0) Gecko/133.0 Firefox/133.0' });

  test('"Runs best in Chrome" follows the menu, never over a row', async ({ page }) => {
    await page.addInitScript(() => { Object.defineProperty(navigator, 'userAgentData', { get: () => undefined }); });
    await page.goto('/?client=wasm');
    const note = page.getByTestId('browser-note');
    await expect(note).toBeVisible();
    await page.waitForTimeout(1000); // the menu rises in
    const last = (await page.locator('.title-actions > .btn.big:visible').last().boundingBox())!;
    const box = (await note.boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(last.y + last.height);
  });
});

// #1859: the portrait crop exposed bare parchment at the right on a wide phone.
// Check the image itself once the opening zoom settles, before a tap can scroll the menu.
for (const [width, height] of [[664, 390], [640, 320], [390, 844]]) test.describe(`phone title at ${width}×${height}`, () => {
  test.use({ viewport: { width, height }, hasTouch: true, isMobile: true, deviceScaleFactor: 2 });

  for (const reducedMotion of ['no-preference', 'reduce'] as const) test(`painting covers the screen and How to Play fits (${reducedMotion})`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion });
    await page.goto('/?client=wasm');
    await expect(page.locator('.title-no-save')).toBeAttached();
    const bounds = await page.locator('.title-art-drift img').evaluate(async (img: HTMLImageElement) => {
      await img.decode();
      await document.fonts.ready;
      await Promise.all(img.getAnimations().map(a => a.finished));
      const pan = img.parentElement!.getAnimations().find(a => a instanceof CSSAnimation && a.animationName === 'title-pan');
      const measure = () => {
        const { left, right, top, bottom } = img.getBoundingClientRect();
        return { left, right, top, bottom };
      };
      if (!pan) return [measure()];
      pan.pause();
      return [0, Number(pan.effect!.getTiming().duration)].map(time => {
        pan.currentTime = time;
        return measure();
      });
    });
    expect(bounds).toHaveLength(reducedMotion === 'reduce' ? 1 : 2);
    if (height > width && reducedMotion === 'no-preference') expect(bounds[0].left).not.toBe(bounds[1].left);
    for (const box of bounds) {
      expect(box.left).toBeLessThanOrEqual(0.5);
      expect(box.top).toBeLessThanOrEqual(0.5);
      expect(box.right).toBeGreaterThanOrEqual(width - 0.5);
      expect(box.bottom).toBeGreaterThanOrEqual(height - 0.5);
    }
    const help = page.getByRole('button', { name: 'How to Play', exact: true });
    await expect(help).toBeInViewport({ ratio: 1 });
    await help.tap();
    await expect(page.getByTestId('guide-page')).toBeVisible();
  });
});
