import { test as base, expect } from '@playwright/test';
import { createServer } from 'vite';
import { openLateRace } from './lateRaceSave';

// #2167: in an 8-empire game the leader ribbon reaches over the moment lane (at 1000 px it starts at x 487 and the
// lane is x 352–648), so a card covered the first rival portraits until it was closed. The card now sits under it.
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

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`${width}: a card leaves every rival portrait in an 8-empire game uncovered`, async ({ page }) => {
    test.setTimeout(240_000);
    await page.setViewportSize({ width, height });
    await openLateRace(page);
    await page.evaluate(async () => {
      const file = '/src/test/celebrationFixture.ts';
      (await import(/* @vite-ignore */ file)).lossesOverOpenGame();
    });
    const card = page.getByTestId('losses-card');
    await expect(card).toBeVisible({ timeout: 60_000 });
    const ribbon = page.locator('.leader-ribbon');
    await expect.poll(async () => (await card.boundingBox())!.y - ((await ribbon.boundingBox())!.y + (await ribbon.boundingBox())!.height)).toBeGreaterThanOrEqual(8);
    const box = (await card.boundingBox())!;
    expect(box.y + box.height).toBeLessThanOrEqual(height);
    // Each portrait can be clicked: nothing is drawn over its centre.
    const covered = await page.evaluate(() => [...document.querySelectorAll<HTMLElement>('.leader-ribbon .lr-track > *')].filter((el) => {
      const r = el.getBoundingClientRect();
      return !el.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2));
    }).length);
    expect(covered).toBe(0);
    // Closing the card gives the lane back its place.
    await card.getByRole('button', { name: /Dismiss/ }).click();
    await expect(card).toHaveCount(0);
    await expect.poll(() => page.evaluate(() => parseFloat(document.querySelector<HTMLElement>('.game')!.style.getPropertyValue('--moment-lane-drop') || '0'))).toBe(0);
  });
}
