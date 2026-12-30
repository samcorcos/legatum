// The desktop app plays a whole game with no connection (issue 2268): the app is app/dist inside Electron, with every
// cinematic packed into it by tools/release/bundle-films.mjs. Here the same build runs as the app sees it (the
// `legatumDesktop` bridge stubbed) with every request off this site refused: the game must start, play its opening film
// from the packed copy, find every music track and sound in its own files, and run turns without a single request
// leaving the site.
//   scripts/build-web.sh && node tools/release/bundle-films.mjs app/dist && cd app && npm run e2e:hosted -- app-offline
import { existsSync } from 'node:fs';
import { expect, test } from '@playwright/test';
import { setMapSeed } from '../e2e/mapSeed';
import { endPlanning } from '../e2e/turnActions';
import manifest from '../src/assets/cinematics/manifest.json' with { type: 'json' };
import audio from '../public/audio/manifest.json' with { type: 'json' };
import { clearOverlays } from './clearOverlays';

const packed = existsSync(new URL(`../dist/cinematics/opening/${manifest.films.opening.sha256}.mp4`, import.meta.url));

test('the desktop app plays a game offline: opening film, music and turns from its own files', async ({ page, baseURL }) => {
  test.skip(!packed, 'app/dist has no packed films: run node tools/release/bundle-films.mjs app/dist first');
  test.setTimeout(240_000);
  const origin = new URL(baseURL!).origin;
  const outside: string[] = [];
  const problems: string[] = [];
  await page.route('**/*', (route) => {
    const url = new URL(route.request().url());
    if (url.origin === origin || url.protocol === 'data:' || url.protocol === 'blob:') return route.continue();
    outside.push(route.request().url());
    return route.abort('internetdisconnected');
  });
  page.on('pageerror', (error) => problems.push(`uncaught: ${error.message}`));
  page.on('response', (response) => { if (response.status() >= 400) problems.push(`HTTP ${response.status()}: ${response.url()}`); });
  await page.addInitScript(() => {
    (window as unknown as { legatumDesktop: unknown }).legatumDesktop = { platform: 'win32' };
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  });

  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Legatum', exact: true })).toBeVisible({ timeout: 60_000 });
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await expect(page.getByRole('heading', { name: 'Single Player', exact: true })).toBeVisible({ timeout: 60_000 });
  await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
  await page.getByRole('radiogroup', { name: 'AI level', exact: true }).getByRole('radio', { name: /^Easy/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });

  // The opening film plays from the copy inside the app, not the cinematics host.
  const opening = page.getByTestId('opening-cinematic');
  await expect(opening).toBeVisible({ timeout: 30_000 });
  const video = opening.locator('video');
  await expect(video).toHaveAttribute('src', `./cinematics/opening/${manifest.films.opening.sha256}.mp4`);
  await expect.poll(() => video.evaluate((v: HTMLVideoElement) => v.readyState >= 2 && !v.error), { timeout: 30_000 }).toBe(true);
  await opening.getByRole('button', { name: /^Skip/ }).click();
  const intro = page.getByTestId('people-intro');
  await intro.getByRole('button', { name: /^Begin/ }).click();
  await expect(intro).toHaveCount(0);

  // A few turns, with the AI empires moving: the engine and AI run in the app.
  const counter = page.getByTestId('turn-number');
  for (let turn = 1; turn <= 3; turn++) {
    await clearOverlays(page);
    await endPlanning(page);
    await expect(counter).toHaveText(String(turn + 1), { timeout: 60_000 });
  }
  // Automated browsers keep the game silent (feel/sound.ts), so the music is checked as files: every track and sound
  // the game can play is in the app and loads from its own files.
  const missing = await page.evaluate(async (files) => {
    const bad: string[] = [];
    for (const file of files) { const r = await fetch(`./audio/${file}`); if (!r.ok || (await r.arrayBuffer()).byteLength === 0) bad.push(file); }
    return bad;
  }, audio.map((entry) => entry.file));
  expect(audio.filter((entry) => entry.file.startsWith('music/')).length).toBeGreaterThan(40);
  expect(missing).toEqual([]);

  expect(outside, 'requests that would need a connection').toEqual([]);
  expect(problems).toEqual([]);
});
