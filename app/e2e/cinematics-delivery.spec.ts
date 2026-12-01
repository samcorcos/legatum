import { test, testWithFailingRequests, expect } from './fixtures';
import manifest from '../src/assets/cinematics/manifest.json' with { type: 'json' };

// Deliberate network failure: the ordinary tour separately rejects all console/resource errors.
testWithFailingRequests('an unavailable remote opening leaves a usable introduction', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.route('https://cinematics.playlegatum.com/**', (route) => route.abort('failed'));
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await page.getByRole('button', { name: /^Start game/ }).click();
  const intro = page.getByTestId('people-intro');
  await expect(intro).toBeVisible({ timeout: 60_000 });
  await expect(page.getByTestId('opening-cinematic')).toHaveCount(0);
  await expect(intro.locator('[data-primary-action]')).toBeFocused();
  await page.waitForTimeout(650);
  await page.keyboard.press('Enter');
  await expect(intro).toHaveCount(0);
  expect(errors).toEqual([]);
});

for (const preference of ['reduced motion', 'Map animations off'] as const) test(`${preference} never requests a remote opening`, async ({ page }) => {
  const requests: string[] = [];
  page.on('request', (r) => { if (r.url().startsWith(manifest.baseUrl)) requests.push(r.url()); });
  if (preference === 'reduced motion') await page.emulateMedia({ reducedMotion: 'reduce' });
  else await page.addInitScript(() => localStorage.setItem('legatum.combat-fx', JSON.stringify({ enabled: false })));
  await page.addInitScript(() => localStorage.setItem('legatum.intro.v1', 'on'));
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('people-intro')).toBeVisible({ timeout: 60_000 });
  expect(requests).toEqual([]);
});

test('every pinned remote film decodes under the shipping media policy', async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto('/');
  expect((await page.request.get('/')).headers()['content-security-policy']).toContain("media-src 'self' https://cinematics.playlegatum.com;");
  for (const [id, film] of Object.entries(manifest.films)) {
    const decoded = await page.evaluate(async (src) => {
      const video = document.createElement('video');
      video.muted = true; video.playsInline = true; video.src = src;
      document.body.append(video);
      try {
        await video.play();
        return { width: video.videoWidth, height: video.videoHeight, duration: video.duration };
      } finally { video.pause(); video.removeAttribute('src'); video.load(); video.remove(); }
    }, film.url);
    expect(decoded.width, id).toBeGreaterThan(0);
    expect(decoded.height, id).toBeGreaterThan(0);
    expect(decoded.duration, id).toBeCloseTo(film.durationSeconds, 1);
  }
});
