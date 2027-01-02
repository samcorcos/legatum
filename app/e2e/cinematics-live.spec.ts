import { disableHints } from './autosave';
import type { Page } from '@playwright/test';
import { expect, test } from './devServer';
import { FACTIONS, GREAT_WORKS } from '../src/data';
import manifest from '../src/assets/cinematics/manifest.json' with { type: 'json' };

const expectedAcquisitionIdentities = 49;
const acquisitionCardsAwaitingFilm = new Map([
  ['unit/cossack', 'Cossack'],
  ['unit/warakaq', "Warak'aq"],
]);
const meetingsAwaitingFilm = new Set(['Russia', 'Inca']);

// Explicit opt-in: no network/media mocking, no silent skip when an expected film cannot play.
test.use({ launchOptions: { executablePath: process.env.LEGATUM_CHROMIUM } });
test.skip(process.env.LEGATUM_LIVE_CINEMATICS !== '1', 'Opt in to real remote media verification');
async function inject(page: Page, options: Record<string, unknown>) {
  return page.evaluate(async options => {
    const path = '/e2e/cinematicFixture.ts'; return (await import(/* @vite-ignore */ path)).inject(options);
  }, options);
}
async function playing(page: Page, id: string) {
  const film = manifest.films[id as keyof typeof manifest.films];
  expect(film, `Manifest must provide ${id}`).toBeTruthy();
  await expect(page.locator('video')).toHaveAttribute('src', film.url);
  await expect.poll(() => page.locator('video').evaluate((v: HTMLVideoElement) => ({
    decoded: v.videoWidth > 0 && v.videoHeight > 0 && v.getVideoPlaybackQuality().totalVideoFrames > 0,
    advancing: !v.paused && v.currentTime > 0.15,
    error: v.error?.message ?? null,
  })), { timeout: 25000, message: `Real R2 decode and playback required for ${id}` }).toEqual({ decoded: true, advancing: true, error: null });
}
/** One press ends a first unit's scene: there is no second card behind it. */
async function endScene(page: Page) {
  await expect(page.locator('.et-skip')).toBeFocused();
  await page.waitForTimeout(650);
  await page.keyboard.press('Escape');
  await expect(page.locator('video')).toHaveCount(0);
  await expect(page.getByTestId('unit-intro')).toHaveCount(0);
}
test('current wonder media decode independently of completion events', async ({ page }) => {
  test.setTimeout(120000);
  await page.goto('/');
  // Delivery/codec verification only. These subjects are not substituted into legacy gameplay IDs.
  for (const id of GREAT_WORKS) {
    const url = manifest.films[`wonders/${id}` as keyof typeof manifest.films].url;
    await page.evaluate(async src => {
      const video = document.createElement('video');
      video.muted = true; video.src = src;
      document.body.appendChild(video);
      await video.play();
    }, url);
    await playing(page, `wonders/${id}`);
    await page.locator('video').evaluate((video: HTMLVideoElement) => { video.pause(); video.remove(); });
  }
});
for (const viewport of [{ width: 1440, height: 900 }, { width: 1000, height: 600 }]) {
  test.describe(`${viewport.width}x${viewport.height}`, () => {
    test.use({ viewport });
    test.beforeEach(async ({ page }) => {
      await disableHints(page);
      const media: unknown[] = [];
      page.on('response', r => { if (r.url().includes('cinematics.playlegatum.com')) media.push({ url: r.url(), status: r.status(), type: r.headers()['content-type'] }); });
      page.on('requestfailed', r => { if (r.url().includes('cinematics.playlegatum.com')) media.push({ url: r.url(), failure: r.failure() }); });
      (page as Page & { cinematicNetwork?: unknown[] }).cinematicNetwork = media;
      await page.goto('/?client=wasm');
      await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible();
    });
    test.afterEach(async ({ page }) => {
      await test.info().attach('cinematic-network.json', { body: JSON.stringify((page as Page & { cinematicNetwork?: unknown[] }).cinematicNetwork ?? [], null, 2), contentType: 'application/json' });
    });
    test('all acquisition identities show their cards and decode published films', async ({ page }) => {
      test.setTimeout(300000);
      const identities = await page.evaluate(async () => { const p = '/e2e/cinematicFixture.ts'; return (await import(/* @vite-ignore */ p)).identities; });
      expect(identities).toHaveLength(expectedAcquisitionIdentities);
      for (const [i, identity] of identities.entries()) {
        await inject(page, { ...identity, mode: ['build', 'buy', 'upgrade'][i % 3] });
        const filmId = `unit/${identity.id}`;
        const cardName = acquisitionCardsAwaitingFilm.get(filmId);
        if (cardName && !Object.hasOwn(manifest.films, filmId)) {
          const card = page.getByTestId('unit-intro');
          await expect(card.getByRole('heading', { name: cardName, exact: true })).toBeVisible();
          await expect(card.getByRole('button', { name: /^Continue\b/ })).toBeFocused();
          await expect(page.locator('video')).toHaveCount(0);
        } else {
          await playing(page, filmId);
        }
        const box = await page.getByTestId('unit-intro').boundingBox();
        expect(box!.x).toBeGreaterThanOrEqual(-1); expect(box!.width).toBeLessThanOrEqual(viewport.width + 1);
        await page.waitForTimeout(650);
        await page.getByTestId('unit-intro').getByRole('button', { name: /^Continue\b/ }).click();
      }
    });
    test('all acquisition mappings retain full cards with animations disabled', async ({ page }) => {
      test.setTimeout(120000);
      const identities = await page.evaluate(async () => { const p = '/e2e/cinematicFixture.ts'; return (await import(/* @vite-ignore */ p)).identities; });
      expect(identities).toHaveLength(expectedAcquisitionIdentities);
      for (const [i, identity] of identities.entries()) {
        await inject(page, { ...identity, mode: ['build', 'buy', 'upgrade'][i % 3], animations: false });
        await expect(page.getByTestId('unit-intro')).toBeVisible();
        await expect(page.getByTestId('unit-intro').locator('h2')).not.toBeEmpty();
        await expect(page.locator('video')).toHaveCount(0);
      }
    });
    test('actual end event hands off, queued cards survive, and effects mute applies', async ({ page }) => {
      test.setTimeout(60000);
      await inject(page, { kind: 'CombatDrone', muted: true, queue: true });
      await playing(page, 'unit/drone-swarm');
      await expect(page.locator('video')).toHaveJSProperty('muted', true);
      // Do not dispatch ended or seek: let the full remote clip reach its last clear frame.
      await expect(page.getByTestId('unit-intro-film')).toHaveAttribute('data-phase', 'held', { timeout: 20000 });
      await expect(page.getByTestId('unit-intro').getByRole('button', { name: /^Continue\b/ })).toBeFocused();
      await page.getByTestId('unit-intro').getByRole('button', { name: /^Continue\b/ }).click();
      await playing(page, 'unit/archer'); await endScene(page);
    });
    test('failed acquisition, repeat and load baseline do not create introductions', async ({ page }) => {
      for (const mode of ['failed', 'repeat', 'load']) {
        await inject(page, { kind: 'Archer', mode });
        await expect(page.getByTestId('unit-intro')).toHaveCount(0);
      }
    });
    test('disabled animations and reduced motion show cards without fetching video', async ({ page }) => {
      const requests: string[] = []; page.on('request', r => { if (r.url().endsWith('.mp4')) requests.push(r.url()); });
      await inject(page, { kind: 'Archer', animations: false });
      await expect(page.getByTestId('unit-intro')).toBeVisible(); await expect(page.locator('video')).toHaveCount(0);
      await page.emulateMedia({ reducedMotion: 'reduce' });
      await inject(page, { kind: 'CombatDrone' });
      await expect(page.getByTestId('unit-intro')).toBeVisible(); await expect(page.locator('video')).toHaveCount(0);
      expect(requests).toEqual([]);
    });
    test('network failure falls back to card and focus without skipping the next event', async ({ page }) => {
      await page.route('https://cinematics.playlegatum.com/**', route => route.abort('failed'));
      await inject(page, { kind: 'CombatDrone', queue: true });
      await expect(page.getByTestId('unit-intro-film')).toHaveCount(0);
      await expect(page.getByTestId('unit-intro').getByRole('button', { name: /^Continue\b/ })).toBeFocused();
      await page.waitForTimeout(650);
      await page.getByTestId('unit-intro').getByRole('button', { name: /^Continue\b/ }).click();
      await expect(page.getByTestId('unit-intro').locator('h2')).toHaveText('Archer');
      await expect(page.getByTestId('unit-intro-film')).toHaveCount(0);
    });
    test('opening and outcome films decode within the app', async ({ page }) => {
      test.setTimeout(90000);
      for (const [id, options] of [['opening', { opening: true }], ['victory', { outcome: 'victory' }], ['defeat', { outcome: 'rival-victory' }]] as const) {
        await page.reload();
        await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible();
        await inject(page, options); await playing(page, id);
        await page.keyboard.press('Escape'); await expect(page.locator('video')).toHaveCount(0);
        if (id === 'opening') await expect(page.getByTestId('people-intro').getByRole('button', { name: /^Begin/ })).toBeFocused();
        else await expect(page.locator('.gameover')).toHaveAttribute('data-stage', 'reveal');
        await page.screenshot({ path: test.info().outputPath(`${id}-card.png`), animations: 'disabled' });
      }
    });
    test('first contact shows every faction and decodes published meeting and wonder films', async ({ page }) => {
      test.setTimeout(180000);
      for (const faction of FACTIONS) {
        await inject(page, { meeting: faction });
        const filmId = `first-contact/${faction.toLowerCase()}`;
        if (meetingsAwaitingFilm.has(faction) && !Object.hasOwn(manifest.films, filmId)) {
          const meeting = page.getByTestId('meeting-takeover');
          await expect(meeting).toHaveAttribute('data-people', faction);
          await expect(meeting.getByRole('button', { name: /^Continue/ })).toBeFocused();
        } else {
          await playing(page, filmId);
          await page.keyboard.press('Escape');
        }
        await expect(page.locator('video')).toHaveCount(0);
      }
      // These are the current rules' seven identifiers, not the proposed replacement roster.
      for (const wonder of GREAT_WORKS) {
        await inject(page, { wonder }); await playing(page, `wonders/${wonder}`);
        await page.keyboard.press('Escape'); await expect(page.locator('video')).toHaveCount(0);
        await expect(page.locator('.moment-world-wonder .wonder-history')).toBeVisible();
        await expect(page.locator('.moment-world-wonder [data-primary-action]')).toBeFocused();
        await expect(page.locator('.moment-lane [data-settling="true"]')).toHaveCount(0);
        await page.screenshot({ path: test.info().outputPath(`${wonder}-card.png`), animations: 'disabled' });
      }
    });
    test('wonder ends naturally, history stays readable and can be reopened', async ({ page }) => {
      test.setTimeout(60000);
      await inject(page, { wonder: 'GreatLibrary' });
      await playing(page, 'wonders/GreatLibrary');
      await expect(page.locator('video')).toHaveCount(0, { timeout: 20000 });
      const card = page.locator('.moment-world-wonder');
      await expect(card.getByRole('heading', { name: 'Library of Alexandria', exact: true })).toBeVisible();
      const primary = card.getByRole('button', { name: /^Continue/ });
      await expect(primary).toBeFocused();
      const box = await primary.boundingBox();
      expect(box!.y).toBeGreaterThanOrEqual(0);
      expect(box!.y + box!.height).toBeLessThanOrEqual(viewport.height);
      await card.locator('.wonder-history p').last().click();
      await expect(card).toBeVisible(); // Reading is not dismissal.
      await card.getByText('Historical sources', { exact: true }).click();
      await expect(card.locator('.wonder-history a').first()).toBeVisible();
      await expect(page.locator('.moment-lane [data-settling="true"]')).toHaveCount(0);
      await card.getByRole('button', { name: 'History in How to Play' }).focus();
      await page.keyboard.press('Enter');
      await expect(page.getByRole('button', { name: 'Close How to Play' })).toBeVisible();
      await expect(page.locator('.guide-page').getByRole('heading', { name: 'Library of Alexandria', exact: true })).toBeInViewport({ ratio: 1 });
      await page.screenshot({ path: test.info().outputPath('wonder-guide.png'), animations: 'disabled' });
      await page.getByRole('button', { name: 'Close How to Play' }).click();
      await expect(primary).toBeFocused();
      await expect(page.locator('video')).toHaveCount(0); // Closing the Guide must not replay the film.
      await primary.click();
      await expect(card).toHaveCount(0);
    });
    test('era transitions decode and reopen without replay', async ({ page }) => {
      test.setTimeout(90000);
      for (const [era, id] of [[2, 'classical'], [3, 'medieval'], [4, 'renaissance'], [5, 'industrial'], [6, 'machine'], [7, 'modern'], [8, 'contemporary'], [9, 'future']] as const) {
        await inject(page, { era }); await playing(page, id);
        await page.keyboard.press('Escape'); await expect(page.locator('video')).toHaveCount(0);
        await inject(page, { era }); await expect(page.locator('video')).toHaveCount(0);
      }
    });
    test('mission film pilot plays on MissionBegun, holds on clear frame, closes to map, and never replays', async ({ page }) => {
      test.setTimeout(60000);
      await inject(page, { faction: 'Mongols', missionBegun: { chapter: 2, route: 2 }, muted: true });
      await playing(page, 'missions/mongols-2-2');
      const scene = page.getByTestId('mission-film');
      await expect(scene.locator('.et-cine-kicker')).toHaveText('Otrar, 1218');
      await expect(scene.locator('.et-cine-title')).toHaveText('The khan’s merchants were murdered');
      // Let the remote clip reach its held clear frame naturally (no seek or synthetic events).
      await expect(scene).toHaveAttribute('data-phase', 'held', { timeout: 20000 });
      await page.screenshot({ path: test.info().outputPath('mission-film-otrar-held.png'), animations: 'disabled' });
      const cont = scene.getByRole('button', { name: /^Continue\b/ });
      await expect(cont).toBeFocused();
      await cont.click();
      await expect(page.locator('video')).toHaveCount(0);
      await expect(scene).toHaveCount(0);
      // Stopping and beginning the same mission again in the same game must never replay the film.
      await inject(page, { faction: 'Mongols', missionBegun: { chapter: 2, route: 2 }, muted: true });
      await expect(page.locator('video')).toHaveCount(0);
      await expect(scene).toHaveCount(0);
    });
  });
}
