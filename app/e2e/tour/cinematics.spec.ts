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

/** Mirrors the caption and portrait rules at the end of celebrate/eraTakeover.css. */
async function expectFilmFraming(film: Locator, viewport: { width: number; height: number }) {
  const video = film.locator('video');
  const caption = film.locator('.et-cine-cap');
  const skip = (await film.getByRole('button', { name: /^Skip/ }).boundingBox())!;
  expect(skip.y).toBeGreaterThanOrEqual(0);
  expect(skip.y + skip.height).toBeLessThanOrEqual(viewport.height);
  // The words show on every screen: a film that says nothing left new players guessing (#3773).
  const inside = async () => {
    const cap = (await caption.boundingBox())!;
    expect(cap.x).toBeGreaterThanOrEqual(0);
    expect(cap.x + cap.width).toBeLessThanOrEqual(viewport.width);
    expect(cap.y + cap.height).toBeLessThanOrEqual(viewport.height);
    return cap;
  };
  await expect(caption).toBeVisible();
  // In the film's own type: the end screen's paragraph style once left these words tiny and faint.
  const look = (part: string) => film.locator(part).evaluate((el) => { const c = getComputedStyle(el); return { size: parseFloat(c.fontSize), style: c.fontStyle, color: c.color, opacity: c.opacity }; });
  await expect.poll(async () => (await look('.et-cine-title')).opacity, { timeout: 15_000 }).toBe('1');
  expect(await look('.et-cine-title')).toMatchObject({ style: 'normal', color: 'rgb(243, 234, 214)' });
  expect((await look('.et-cine-title')).size).toBeGreaterThanOrEqual(28);
  expect((await look('.et-cine-kicker')).size).toBeGreaterThanOrEqual(14);
  const title = film.locator('.et-cine-title');
  const original = await title.textContent();
  const long = 'You met the Byzantine Empire · Constantine the Great';
  const upright = viewport.height > viewport.width;
  expect(await video.evaluate((v) => getComputedStyle(v).objectFit)).toBe(upright ? 'contain' : 'cover');
  for (const text of [null, long]) {
    if (text) await title.evaluate((el, t) => { el.textContent = t; }, text);
    const cap = await inside();
    if (!upright) {
      // Over the lower part of the picture, clear of Skip.
      expect(cap.y).toBeGreaterThanOrEqual(viewport.height * 0.35);
      expect(cap.x + cap.width).toBeLessThanOrEqual(skip.x);
      continue;
    }
    // Upright: the whole landscape frame, edge to edge, with the words and Skip under it.
    const frame = (await video.boundingBox())!;
    expect(frame.width).toBeCloseTo(viewport.width, 0);
    expect(frame.height).toBeCloseTo(viewport.width * 9 / 16, 0);
    expect(frame.y).toBeGreaterThanOrEqual(0);
    expect(cap.y).toBeGreaterThanOrEqual(frame.y + frame.height);
    const button = await film.getByRole('button', { name: /^Skip/ }).evaluate((b) => { const r = b.getBoundingClientRect(); return { top: r.top, bottom: r.bottom }; });
    expect(button.top).toBeGreaterThanOrEqual(cap.y + cap.height);
    expect(button.bottom).toBeLessThanOrEqual(viewport.height);
  }
  // The tour's screenshots are the record of what players see: put the film's own title back.
  await title.evaluate((el, t) => { el.textContent = t; }, original);
}

// A phone's end and introduction are the shell's plates (phone-moments); its film framing is checked at 320×568 below.
for (const viewport of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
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
      await page.waitForTimeout(800);
      await expectFilmFraming(film, viewport);
      await page.mouse.move(2, 2);
      await page.screenshot({ path: info.outputPath(`${kind}-film.png`) });
      await page.keyboard.press('Tab');
      await expect(skip).toBeFocused();
      // Twice at once: the second press lands in the card's 600 ms guard and must not close it.
      await page.keyboard.press('Escape');
      await page.keyboard.press('Escape');
      await expect(film).toHaveCount(0);
      const card = kind === 'opening' ? page.getByTestId('people-intro') : page.locator('dialog.gameover');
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

// Edge shapes for the caption: a short landscape window, a near-square upright one and the smallest phone.
for (const viewport of [{ width: 600, height: 500 }, { width: 600, height: 700 }, { width: 320, height: 568 }]) {
  test.describe(`film framing ${viewport.width}x${viewport.height}`, () => {
    test.use({ viewport });
    test('victory film keeps its frame, title and Skip on screen', async ({ page }, info) => {
      test.setTimeout(90_000);
      await loadFixture(page, gameOverCoreSave('victory'), 164);
      const film = page.getByTestId('victory-cinematic');
      await expect(film).toBeVisible({ timeout: 60_000 });
      await expect.poll(() => film.locator('video').evaluate((v: HTMLVideoElement) => v.videoWidth)).toBeGreaterThan(0);
      await page.waitForTimeout(800);
      await expectFilmFraming(film, viewport);
      await page.screenshot({ path: info.outputPath('victory-film.png') });
    });
  });
}
