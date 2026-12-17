import { test as base, expect } from '@playwright/test';
import { createServer } from 'vite';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';

// A turn of losses (#2097): rival air strikes destroy two of your units. The strikes fly as aircraft, and the Losses
// card names what you lost; it stays until closed, and Show losses on map leaves the lost unit's tile clear of the card.
const art = path.resolve('../.progress/art/losses');
const test = base.extend<{}, { devURL: string }>({
  devURL: [async ({}, use) => {
    const server = await createServer({ server: { host: '127.0.0.1', port: 0, strictPort: false } });
    await server.listen();
    try {
      const address = server.httpServer!.address();
      if (!address || typeof address === 'string') throw new Error('No Vite address');
      await use(`http://127.0.0.1:${address.port}`);
    } finally { await server.close(); }
  }, { scope: 'worker' }],
  baseURL: async ({ devURL }, use) => { await use(devURL); },
});

async function inject(page: import('@playwright/test').Page, story = false) {
  await page.evaluate(async (story) => {
    const file = '/src/test/celebrationFixture.ts';
    const { lossesCelebrationFixture } = await import(/* @vite-ignore */ file);
    await lossesCelebrationFixture({ story });
  }, story);
}

/** Restarts the turn's playback at a quarter speed: the dev server takes seconds to load the fixture. */
async function replaySlowly(page: import('@playwright/test').Page) {
  await page.evaluate(() => {
    const store = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum;
    const anim = store.getState().anim!;
    store.setState({ anim: { ...anim, start: performance.now(), rate: 0.25 } });
  });
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`${width}: the Losses card stays and shows each loss on the map`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await page.addInitScript(() => {
      if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: true, seen: ['welcome'] }));
    });
    await page.goto('/?client=wasm');
    test.setTimeout(180_000);
    await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible({ timeout: 60_000 });
    await mkdir(art, { recursive: true });
    // The game screen loads on the first injection; the second plays the turn over a drawn map.
    await inject(page);
    await expect(page.locator('[data-game-map]')).toBeVisible({ timeout: 60_000 });
    await page.keyboard.press('Escape');
    await inject(page);
    const card = page.getByTestId('losses-card');
    // Your fights play one at a time first (#2097 Part 2): the playback strip is on screen and the card waits for it.
    // The dev server takes seconds to load the fixture, so the playback restarts once the page has it, at a quarter
    // speed so a slow runner still sees the strip.
    await replaySlowly(page);
    await expect(page.getByTestId('fight-strip')).toContainText('Lost a');
    const strip = page.getByTestId('fight-strip');
    await expect(strip).toBeVisible();
    await expect(card).toHaveCount(0);
    const stripBox = await strip.boundingBox();
    expect(stripBox!.y + stripBox!.height).toBeLessThanOrEqual(height);
    await page.screenshot({ path: `${art}/${width}x${height}-00-queue.png` });
    await expect(card).toContainText('Lost', { timeout: 30_000 });
    await expect(strip).toHaveCount(0);
    await page.waitForTimeout(1500);
    await page.screenshot({ path: `${art}/${width}x${height}-01-strike.png` });
    // No timer ends it, and Return is not its key.
    await page.waitForTimeout(6000);
    await expect(card).toBeVisible();
    // Never stacked off the window: its button stays on screen.
    const box = await card.boundingBox();
    expect(box!.y + box!.height).toBeLessThanOrEqual(height);
    // The advisor (on by default) stands down while the card shows: only one of them is up.
    await expect(page.getByTestId('advisor')).toHaveCount(0);
    await card.getByRole('button', { name: 'Show losses on map' }).click();
    // It replays the first loss's fight: the card steps aside for the strip, never stacked with it, then returns.
    await expect(strip).toBeVisible();
    await expect(card).toHaveCount(0);
    await expect(card).toBeVisible();
    await expect(strip).toHaveCount(0);
    await page.screenshot({ path: `${art}/${width}x${height}-02-shown.png` });
    // The turn report repeats every loss: opening it tucks the card away.
    await page.keyboard.press('l');
    await expect(page.locator('.report-group[data-category="losses"]')).toBeVisible();
    await expect(card).toHaveCount(0);
    await page.keyboard.press('l');
    await card.getByRole('button', { name: 'Dismiss losses' }).click();
    await expect(card).toHaveCount(0);
  });
}

// A turn's story waits for your fights (UI review of #2119): while the queue plays, no story card covers the struck tile;
// the ruin's hoard comes after, with the Losses card as one strip under it.
for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`${width}: the story card waits for the fights`, async ({ page }) => {
    test.setTimeout(180_000);
    await page.setViewportSize({ width, height });
    await page.addInitScript(() => {
      if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: ['welcome'] }));
    });
    await page.goto('/?client=wasm');
    await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible({ timeout: 60_000 });
    await mkdir(art, { recursive: true });
    await inject(page, true);
    await expect(page.locator('[data-game-map]')).toBeVisible({ timeout: 60_000 });
    await page.keyboard.press('Escape');
    await inject(page, true);
    await replaySlowly(page);
    const strip = page.getByTestId('fight-strip');
    await expect(strip).toBeVisible();
    const story = page.locator('.moment-card:not(.losses-card)');
    // Read in one go while the strip is up: no card at all over the map's central frame, where the queue brings each
    // fight (the camera glides to any fight outside it).
    let looks = 0;
    for (;;) {
      const now = await page.evaluate(() => {
        const r = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        const x = r.left + r.width / 2, y = r.top + r.height / 2;
        const cards = [...document.querySelectorAll('.moment-card')];
        return {
          playing: !!document.querySelector('[data-testid="fight-strip"]'),
          stories: cards.filter((c) => !c.classList.contains('losses-card')).length,
          covered: cards.some((c) => { const b = c.getBoundingClientRect(); return x >= b.left && x <= b.right && y >= b.top && y <= b.bottom; }),
        };
      });
      if (!now.playing) break;
      looks++;
      expect(now.stories, 'no story card while your fights play').toBe(0);
      expect(now.covered, 'nothing covers the struck tile').toBe(false);
      if (looks === 1) await page.screenshot({ path: `${art}/${width}x${height}-10-story-waits.png` });
      await page.waitForTimeout(250);
    }
    expect(looks).toBeGreaterThan(0);
    // After the fights: the hoard's card, then the losses, as one strip under it while the story card is still up.
    await expect(story).toContainText('The buried hoard', { timeout: 30_000 });
    await expect(strip).toHaveCount(0);
    await expect(page.getByTestId('losses-card')).toBeVisible({ timeout: 30_000 });
    const after = await page.evaluate(() => ({ story: !!document.querySelector('.moment-card:not(.losses-card)'), strip: !!document.querySelector('.losses-strip') }));
    if (after.story) expect(after.strip, 'under a story card the losses are one strip').toBe(true);
    await page.screenshot({ path: `${art}/${width}x${height}-11-story-after.png` });
  });
}

// A 320 px phone (UI review of #2116): the one-line notice and its close button stay inside the window.
test('320: the phone notice and its × fit the window', async ({ page }) => {
  test.setTimeout(180_000);
  await page.setViewportSize({ width: 320, height: 568 });
  await page.addInitScript(() => {
    if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: ['welcome'] }));
  });
  await page.goto('/?client=wasm&mobile=1');
  // The phone shell's pregame has its own buttons: wait for the game store, then inject the turn.
  await page.waitForFunction(() => 'legatum' in window, null, { timeout: 60_000 });
  await mkdir(art, { recursive: true });
  await inject(page);
  await expect(page.locator('[data-game-map]')).toBeVisible({ timeout: 60_000 });
  await inject(page);
  const toast = page.getByTestId('losses-toast');
  await expect(toast).toBeVisible({ timeout: 30_000 });
  const x = await page.getByRole('button', { name: 'Dismiss losses' }).boundingBox();
  expect(x!.x).toBeGreaterThanOrEqual(0);
  expect(x!.x + x!.width).toBeLessThanOrEqual(320);
  const box = await toast.boundingBox();
  expect(box!.x + box!.width).toBeLessThanOrEqual(320);
  await page.screenshot({ path: `${art}/320x568-toast.png` });
});
