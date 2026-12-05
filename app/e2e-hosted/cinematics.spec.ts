import { test, expect } from '@playwright/test';
import manifest from '../src/assets/cinematics/manifest.json' with { type: 'json' };

test.skip(process.env.LEGATUM_LIVE_CINEMATICS !== '1', 'Opt in to real R2 playback under shipping CSP');

test('a real new game plays the opening film under the shipping CSP', async ({ page, request }) => {
  const violations: string[] = [];
  await page.addInitScript(() => {
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  });
  page.on('console', message => {
    if (/Content Security Policy|Refused to load media/i.test(message.text())) violations.push(message.text());
  });
  const response = await request.get('/');
  expect(response.headers()['content-security-policy']).toContain("media-src 'self' https://cinematics.playlegatum.com;");
  await page.goto('/');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
  await page.getByRole('button', { name: /^Start game/ }).click();
  const video = page.locator('video');
  await expect(video).toHaveAttribute('src', manifest.films.opening.url, { timeout: 60000 });
  await expect.poll(() => video.evaluate((v: HTMLVideoElement) =>
    v.videoWidth > 0 && v.currentTime > 0.15 && !v.paused && !v.error && v.getVideoPlaybackQuality().totalVideoFrames > 0
  )).toBe(true);
  // Let the network film finish normally: no seek, mocked bytes or synthetic events.
  await expect(video).toHaveCount(0, { timeout: 30000 });
  const begin = page.getByTestId('people-intro').getByRole('button', { name: /^Begin/ });
  await expect(begin).toBeFocused();
  await begin.click();
  await expect(page.getByTestId('people-intro')).toHaveCount(0);
  await expect(page.getByTestId('turn-number')).toHaveText('1');
  expect(violations).toEqual([]);
});
