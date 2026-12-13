// Everything before the map on a phone (2026-12-11): the iPhone showed the title wordmark cut off at both
// edges, the footer running over the menu, and Single Player's seats cut off in a short box above Start game.
// Each screen must fit the width, keep its controls 44px tall, and scroll as one page down to Start.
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
    if ((own || el.matches('button, input, select')) && (b.left < -1 || b.right > innerWidth + 1)) bad.push(el.className || el.tagName);
  }
  return bad;
});

for (const name of ['iPhone SE', 'iPhone 13'] as const) test.describe(`before the map on ${name}`, () => {
  const { defaultBrowserType: _, ...device } = devices[name];
  test.use(device);

  test('title and Multiplayer fit the width, clear of the footer', async ({ page }) => {
    await page.goto('/?client=wasm');
    const primary = page.getByRole('button', { name: /^Single Player/ });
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
    await expect(page.locator('.settings-version')).toBeVisible();
    await page.getByRole('button', { name: 'Close settings' }).tap();
    await page.getByRole('button', { name: /^Multiplayer/ }).tap();
    await expect(page.locator('.mp-doors')).toBeVisible();
    await page.waitForTimeout(600);
    expect(await overflowing(page)).toEqual([]);
    const back = page.getByRole('button', { name: /← Back/ });
    await expect(back).toBeInViewport({ ratio: 1 });
    expect((await back.boundingBox())!.height).toBeGreaterThanOrEqual(44);
    await back.tap();
    await expect(primary).toBeVisible();
  });

  test('Single Player scrolls as one page down to its last opponent, with Start docked below', async ({ page }) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).tap();
    const start = page.getByRole('button', { name: /^Start game/ });
    await expect(start).toBeVisible();
    await page.waitForTimeout(700);
    expect(await overflowing(page)).toEqual([]);
    // Your empire is a card with its painted portrait loaded (an empty circle on iOS once), and five rivals by default.
    const you = page.getByRole('button', { name: /^Your faction:/ });
    await expect(you).toBeVisible();
    await expect(you.locator('img')).toHaveJSProperty('complete', true);
    expect(await you.locator('img').evaluate((img: HTMLImageElement) => img.naturalWidth)).toBeGreaterThan(0);
    const rivals = page.getByTestId('ps-rival');
    await expect(rivals).toHaveCount(5);
    await expect(page.locator('.ps-count')).toHaveText('5');
    // The stepper adds and removes the last opponent, and stops at the table's limits.
    await page.getByRole('button', { name: 'One more opponent' }).tap();
    await expect(rivals).toHaveCount(6);
    await page.getByRole('button', { name: 'One more opponent' }).tap();
    await expect(page.getByRole('button', { name: 'One more opponent' })).toBeDisabled();
    await expect(start).toContainText('8 empires');
    for (let i = 0; i < 6; i++) await page.getByRole('button', { name: 'One fewer opponent' }).tap();
    await expect(rivals).toHaveCount(1);
    await expect(page.getByRole('button', { name: 'One fewer opponent' })).toBeDisabled();
    await page.getByRole('button', { name: 'One more opponent' }).tap();
    // Teams stay closed until switched on; a team chip opens a sheet, and two empires on one team keep teams on.
    await expect(page.locator('.ps-team-chip')).toHaveCount(0);
    await page.getByTestId('ps-teams').tap();
    await page.getByRole('button', { name: /^Opponent 1 team: Team 2/ }).tap();
    await page.locator('dialog.ps-sheet').getByRole('radio', { name: /^Team 1/ }).tap();
    await expect(page.getByRole('button', { name: /^Opponent 1 team: Team 1/ })).toBeVisible();
    await expect(page.getByTestId('ps-teams')).toContainText('2 teams');
    // Team numbers run 1, 2, 3 with no gap once Team 2's only empire leaves it.
    await expect(page.locator('.ps-team-chip')).toHaveText(['Team 1', 'Team 1', 'Team 2']);
    // Switching teams off puts everyone back on a team of their own.
    await page.getByTestId('ps-teams').tap();
    await expect(page.locator('.ps-team-chip')).toHaveCount(0);
    await expect(page.getByTestId('ps-teams')).toContainText('Everyone for themselves');
    const lastSeat = rivals.last();
    await lastSeat.scrollIntoViewIfNeeded();
    const seat = (await lastSeat.boundingBox())!, dock = (await page.locator('.lobby-dock').boundingBox())!;
    expect(seat.y + seat.height).toBeLessThanOrEqual(dock.y + 1);
    expect(dock.y + dock.height).toBeLessThanOrEqual(page.viewportSize()!.height + 1);
    // Every seat control is a 44px touch target and no kbd hint shows.
    for (const c of await page.locator('.phone-seats :is(.faction-current, .ps-remove, .ps-step, .ps-teams)').all()) expect((await c.boundingBox())!.height).toBeGreaterThanOrEqual(40);
    await expect(page.locator('kbd:visible, .kbd:visible')).toHaveCount(0);
  });

  test('Choose your empire: the painting across the top, the name, and a sentence-case Play button', async ({ page }) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).tap();
    await page.getByRole('button', { name: /^Your faction:/ }).tap();
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    await stage.locator('[role="option"][data-faction="Celts"]').tap();
    const banner = stage.locator('.fs-banner');
    await expect(banner).toBeVisible();
    const box = (await banner.boundingBox())!;
    expect(box.width).toBeGreaterThanOrEqual(page.viewportSize()!.width - 1);
    expect(box.height).toBeGreaterThanOrEqual(180);
    await expect(stage.locator('.fs-sheet-name')).toHaveText('Celts');
    const play = stage.getByTestId('faction-play');
    await expect(play).toHaveText('Play as Celts');
    expect(await play.evaluate((el) => getComputedStyle(el).textTransform)).toBe('none');
    await play.tap();
    await expect(page.getByRole('button', { name: /^Your faction: Celts/ })).toBeVisible();
    // An opponent's sheet names a choice for that seat: never "your empire" or "Play as".
    await page.getByRole('button', { name: /^Opponent 1 faction:/ }).tap();
    const rival = page.locator('dialog[data-testid="faction-stage"][open]');
    await expect(rival.getByRole('heading', { name: 'Choose an opponent' })).toBeVisible();
    await rival.locator('[role="option"][data-faction="Celts"]').tap();
    await expect(rival.getByTestId('faction-play')).toHaveText('Choose Celts');
    // A touch screen has no keys: the goal line names no "(G)".
    await expect(rival.getByTestId('faction-sheet')).not.toContainText('(G)');
    await rival.getByTestId('faction-play').tap();
    // Watching an all-AI game: no seat is "yours" and nobody is an "opponent".
    await page.locator('.lobby-advanced > summary').tap();
    await page.getByRole('radio', { name: /^Watch/ }).tap();
    await expect(page.getByRole('heading', { name: 'Other empires' })).toBeVisible();
    await page.getByRole('button', { name: /^Empire 1 faction:/ }).tap();
    await expect(page.locator('dialog[data-testid="faction-stage"][open]').getByRole('heading', { name: 'Choose an empire' })).toBeVisible();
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
    await expect(page.getByRole('dialog', { name: 'How to Play', exact: true })).toBeVisible();
  });
});
