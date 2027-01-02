// The hosted web build ("Play in your browser"), played the way a visitor gets it: app/dist from
// scripts/build-web.sh on a static server with no backend (serve.mjs). Everything a visitor can
// reach must work without a server: any console error, failed request, request to an unapproved host or
// request for the game server's /api or /ws fails the test. A build with LEGATUM_GAMES_URL also sends each
// game to that upload Worker (src/platform/gameUpload.ts): the test answers those itself, so a test game never
// lands in the real bucket, and checks that the game was sent.
import { disableHints } from '../e2e/autosave';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { expect, test, type APIRequestContext, type Page } from '@playwright/test';
import { flatMap } from '../e2e/fixtures';
import { setMapSeed } from '../e2e/mapSeed';
import filmManifest from '../src/assets/cinematics/manifest.json' with { type: 'json' };
const filmUrls = new Set(Object.values(filmManifest.films).map((film) => film.url));
import { endPlanning, skipOpeningFilm } from '../e2e/turnActions';
import { clearOverlays } from './clearOverlays';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';

type GameWindow = Window & {
  legatum: typeof useGame;
  legatumMap: { toScreen(hex: Hex): { x: number; y: number }; redraw(): void };
};

// Every test stands alone and only reads dist, so they may run side by side (LEGATUM_HOSTED_WORKERS).
test.describe.configure({ mode: 'parallel' });
test.beforeEach(({ page }) => page.addInitScript(flatMap));

/** The game-upload Worker the build under test was built with, if any (scripts/build-web.sh). */
const gamesOrigin = process.env.LEGATUM_GAMES_URL ? new URL(process.env.LEGATUM_GAMES_URL).origin : null;

/** scripts/build-web.sh bakes in the live relay unless LEGATUM_RELAY_URL=none; then Multiplayer is disabled. */
const relayBuilt = process.env.LEGATUM_RELAY_URL !== 'none';

const version = (JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8')) as { version: string }).version;

/** Locate the hashed WASM engine asset across the entry script and any code-split JS chunks. */
async function findWasmAsset(request: APIRequestContext, html: string): Promise<string | null> {
  const queue: string[] = [];
  const seen = new Set<string>();
  const enqueue = (asset: string) => {
    const normalized = asset.startsWith('assets/') ? asset : `assets/${asset}`;
    if (!seen.has(normalized)) {
      seen.add(normalized);
      queue.push(normalized);
    }
  };
  for (const match of html.matchAll(/assets\/([\w.-]+\.js)/g)) enqueue(match[1]);
  while (queue.length > 0) {
    const jsPath = queue.shift()!;
    const res = await request.get(`/${jsPath}`);
    if (!res.ok()) continue;
    const text = await res.text();
    const wasm = /legatum_bg-[\w-]+\.wasm/.exec(text);
    if (wasm) return wasm[0];
    for (const match of text.matchAll(/assets\/([\w.-]+\.js)/g)) enqueue(match[1]);
    for (const match of text.matchAll(/["']\.\/([\w.-]+\.js)["']/g)) enqueue(match[1]);
  }
  return null;
}

/** What goes wrong on a static host: collected for the whole test, asserted at the end.
 * `dropped` collects the site's own pictures the page cancelled by replacing them; the test must then check they load. */
function watch(page: Page, origin: string, isReloading?: () => boolean, dropped?: Set<string>) {
  const problems: string[] = [];
  page.on('console', (message) => {
    if (message.type() === 'error') problems.push(`console: ${message.text()} (${message.location().url})`);
  });
  page.on('pageerror', (error) => problems.push(`uncaught: ${error.message}`));
  page.on('requestfailed', (request) => {
    const error = request.failure()?.errorText;
    const url = new URL(request.url());
    // Upload pings can be aborted when superseded by a newer turn or reload; reloads also abort in-flight background asset preloads.
    if (error === 'net::ERR_ABORTED') {
      if (gamesOrigin && url.origin === gamesOrigin) return;
      if (request.resourceType() === 'media' && filmUrls.has(request.url())) return;
      if (isReloading?.() && url.origin === origin) return;
      // A redraw that replaces a picture still loading cancels its request (Chromium 161 fetches it again on each redraw
      // while a test intercepts requests, #3632). A picture the host fails to send is another error or an HTTP status.
      if (dropped && url.origin === origin && request.resourceType() === 'image') { dropped.add(request.url()); return; }
    }
    problems.push(`failed: ${request.url()} ${error}`);
  });
  page.on('request', (request) => {
    const url = new URL(request.url());
    if (url.protocol === 'data:' || url.protocol === 'blob:') return;
    if (url.origin === gamesOrigin) return;
    if (request.resourceType() === 'media' && filmUrls.has(request.url())) return;
    if (url.origin !== origin) problems.push(`request to another host: ${request.url()}`);
    else if (/^\/(api|ws)(\/|$)/.test(url.pathname)) problems.push(`request for the game server: ${url.pathname}`);
  });
  page.on('response', (response) => {
    if (response.status() >= 400) problems.push(`HTTP ${response.status()}: ${response.url()}`);
  });
  return problems;
}

/** The pictures `watch` saw cancelled that the host does not serve: each is a problem. */
async function droppedThatDoNotLoad(request: APIRequestContext, dropped: Set<string>) {
  const broken: string[] = [];
  for (const url of dropped) {
    const picture = await request.get(url);
    if (!picture.ok() || !picture.headers()['content-type']?.startsWith('image/') || !(await picture.body()).length) broken.push(`cancelled, and does not load: ${url}`);
  }
  return broken;
}

/** Close whatever the turn opened (alarms, the report, research, celebrations), as Escape does for a player. */
const clear = (page: Page) => clearOverlays(page);

async function endTurn(page: Page) {
  const counter = page.getByTestId('turn-number');
  const turn = Number(await counter.textContent());
  await clear(page);
  await endPlanning(page);
  await expect(counter).toHaveText(String(turn + 1), { timeout: 60_000 });
  await clear(page);
}

/** The human's cities and Settler, read from the same view the screen draws. */
const empire = (page: Page) => page.evaluate(() => {
  const state = (window as unknown as GameWindow).legatum.getState();
  const view = state.views![0];
  const me = view.me;
  const cities = view.cities.filter((c) => c.owner === me);
  const settler = view.units.find((u) => u.owner === me && u.kind === 'Settler') ?? null;
  const producing = cities[0]?.detail?.producing;
  const sites = settler && state.client!.settlementSites ? state.client!.settlementSites(view, settler.id, []) : [];
  const reachable = sites.filter((s) => s.travel_turns !== null).sort((a, b) => a.travel_turns! - b.travel_turns! || b.score - a.score);
  return {
    cities: cities.length,
    capital: cities[0]?.id ?? null,
    buildingSettler: producing?.kind === 'Unit' && producing.unit === 'Settler',
    settler: settler && { id: settler.id, pos: settler.pos },
    site: reachable[0]?.pos ?? null,
    scouts: view.units.filter((u) => u.owner === me && u.kind === 'Scout').map((u) => u.id),
  };
});

const ENGINE = /\/assets\/legatum_bg-[\w-]+\.wasm$/;

test('a slow engine download shows the loading plate, then the title', async ({ page, baseURL }) => {
  const problems = watch(page, new URL(baseURL!).origin);
  // Hold the engine until the plate has been seen, so the check never races a fast connection.
  let release!: () => void;
  const held = new Promise<void>((resolve) => { release = resolve; });
  await page.route(ENGINE, async (route) => { await held; await route.continue(); });
  await page.goto('/');
  const plate = page.getByTestId('boot-plate');
  await expect(plate).toBeVisible();
  await expect(plate.getByRole('img', { name: 'Legatum' })).toBeVisible();
  await expect(plate).toContainText('Loading the game…');
  release();
  await expect(page.getByRole('heading', { name: 'Legatum', exact: true })).toBeVisible({ timeout: 60_000 });
  await expect(plate).toHaveCount(0);
  expect(problems).toEqual([]);
});

test('an engine that cannot download shows Reload, never a blank page', async ({ page }) => {
  await page.route(ENGINE, (route) => route.abort());
  await page.goto('/');
  const card = page.getByTestId('crash-screen');
  await expect(card).toBeVisible({ timeout: 60_000 });
  await expect(card.getByRole('heading', { name: 'The game could not load' })).toBeVisible();
  const reload = card.getByRole('button', { name: /^Reload/ });
  await expect(reload).toBeFocused();
  // With the connection back, Return reloads into the game.
  await page.unroute(ENGINE);
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Legatum', exact: true })).toBeVisible({ timeout: 60_000 });
});

test('a kept build plays from its own address, and sends new games to the newest version', async ({ page, request, baseURL }) => {
  let navigating = false;
  const whileNavigating = async <T>(fn: () => Promise<T>): Promise<T> => {
    navigating = true;
    try { return await fn(); }
    finally { navigating = false; }
  };
  const dropped = new Set<string>();
  const problems = watch(page, new URL(baseURL!).origin, () => navigating, dropped);
  // tools/release/keep-builds.mjs lists this build first and publishes it at v/<id>/ too.
  const list = JSON.parse(readFileSync(new URL('../dist/versions.json', import.meta.url), 'utf8')) as { builds: { id: string }[] };
  const mine = list.builds[0];
  await page.goto(`/v/${mine.id}/`);
  await expect(page.getByRole('heading', { name: 'Legatum', exact: true })).toBeVisible({ timeout: 60_000 });
  const solo = page.getByRole('button', { name: /^Single Player/ });
  await expect(solo).not.toContainText('New games start on the newest version');
  // A newer deploy lands while this tab sits on the title: it says so, and a new game opens on the newest version.
  await page.route('**/versions.json', (route) => route.fulfill({ json: { builds: [{ ...mine, id: 'newer00', label: 'Newer' }, { ...mine, retiredAt: new Date().toISOString() }] } }));
  await whileNavigating(() => page.reload());
  await expect(solo).toContainText('New games start on the newest version');
  await whileNavigating(async () => {
    await solo.click();
    await page.waitForURL((u) => u.pathname === '/');
  });
  await expect(page.getByRole('button', { name: /^Start game/ })).toBeVisible({ timeout: 60_000 });
  expect(new URL(page.url()).pathname).toBe('/');
  problems.push(...await droppedThatDoNotLoad(request, dropped));
  expect(problems).toEqual([]);
});

test('an autosave from older rules continues in the build that made it', async ({ page, baseURL }) => {
  let navigating = false;
  const whileNavigating = async <T>(fn: () => Promise<T>): Promise<T> => {
    navigating = true;
    try { return await fn(); }
    finally { navigating = false; }
  };
  const problems = watch(page, new URL(baseURL!).origin, () => navigating);
  const list = JSON.parse(readFileSync(new URL('../dist/versions.json', import.meta.url), 'utf8')) as { builds: { id: string; rules: number }[] };
  const mine = list.builds[0];
  // A kept older build: this build's own page, with its real headers, stands in at v/old0049/, and the site lists it
  // with the older rules. It is answered here, never written to dist, which the deploy publishes after the tests.
  await page.route(/\/v\/old0049\/(\?|$)/, async (route) => route.fulfill({ response: await route.fetch({ url: `${baseURL}/v/${mine.id}/` }) }));
  await page.route('**/versions.json', (route) => route.fulfill({ json: { builds: [mine, { ...mine, id: 'old0049', rules: mine.rules - 1, label: 'Older' }] } }));
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Legatum', exact: true })).toBeVisible({ timeout: 60_000 });
  const save = { format: 'legatum-save', version: 1, client: 'wasm', savedAt: new Date().toISOString(), turn: 40, names: ['Rome'], game: `{"save_version":${mine.rules - 1}}`, build: 'old0049' };
  await page.evaluate((text) => new Promise<void>((resolve, reject) => {
    const open = indexedDB.open('legatum-autosave-v1', 1);
    open.onupgradeneeded = () => { open.result.createObjectStore('saves', { keyPath: 'id' }); open.result.createObjectStore('orders', { keyPath: 'key' }); };
    open.onerror = () => reject(open.error);
    open.onsuccess = () => {
      const tx = open.result.transaction('saves', 'readwrite');
      tx.objectStore('saves').put({ id: 'rome:40', campaign: 'rome', turn: 40, savedAt: new Date().toISOString(), label: 'Rome', text });
      tx.oncomplete = () => { open.result.close(); resolve(); };
      tx.onerror = () => reject(tx.error);
    };
  }), JSON.stringify(save));
  await whileNavigating(() => page.reload());
  const resume = page.getByRole('button', { name: /^Continue/ });
  await expect(resume).toContainText('opens in the version it started on');
  await expect(page.locator('.title-notice')).toHaveCount(0);
  await whileNavigating(async () => {
    await resume.click();
    await page.waitForURL(/\/v\/old0049\//);
  });
  // The stand-in is this build, so it cannot open the older rules: it says so and sends the game nowhere else.
  await expect(page.locator('.title-notice')).toContainText('older rules', { timeout: 60_000 });
  expect(new URL(page.url()).pathname).toBe('/v/old0049/');
  expect(problems).toEqual([]);
});

test('an automated browser session uploads nothing to the games store', async ({ page, baseURL, request }) => {
  test.skip(!gamesOrigin, 'Requires a build with LEGATUM_GAMES_URL');
  const dropped = new Set<string>();
  const problems = watch(page, new URL(baseURL!).origin, undefined, dropped);
  const uploads: string[] = [];
  await page.route(`${gamesOrigin}/**`, (route) => {
    uploads.push(`${route.request().method()} ${route.request().url()}`);
    return route.fulfill({
      status: route.request().method() === 'OPTIONS' ? 204 : 200,
      headers: { 'Access-Control-Allow-Origin': '*', 'Access-Control-Allow-Methods': 'PUT, OPTIONS', 'Access-Control-Allow-Headers': 'Content-Type, X-Upload-Key' },
      body: route.request().method() === 'OPTIONS' ? '' : '{}',
    });
  });

  await disableHints(page);
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Legatum', exact: true })).toBeVisible({ timeout: 60_000 });
  await expect(page.locator('.title-upload-note')).toHaveCount(0);
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await expect(page.getByRole('heading', { name: 'Single Player', exact: true })).toBeVisible({ timeout: 60_000 });
  await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
  await page.getByRole('radiogroup', { name: 'AI level', exact: true }).getByRole('radio', { name: /^Easy/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
  await skipOpeningFilm(page);
  await page.getByTestId('people-intro').getByRole('button', { name: /^Begin/ }).click();
  await endTurn(page);
  // Allow the post-turn autosave and history flush microtasks to settle before asserting no request left the page.
  await page.waitForTimeout(500);

  problems.push(...await droppedThatDoNotLoad(request, dropped));
  expect(uploads, 'automated browser sessions must send nothing to the upload Worker').toEqual([]);
  expect(problems).toEqual([]);
});

test('a visitor plays: title, a people, turns, a second city, save and load, with no server', async ({ page, baseURL, request }) => {
  test.setTimeout(300_000);
  let reloading = false;
  const reload = async () => {
    reloading = true;
    try { await page.reload(); }
    finally { reloading = false; }
  };
  const dropped = new Set<string>();
  const problems = watch(page, new URL(baseURL!).origin, () => reloading, dropped);
  const uploads: string[] = [];
  if (gamesOrigin) {
    await page.route(`${gamesOrigin}/**`, (route) => {
      if (route.request().method() === 'PUT') uploads.push(new URL(route.request().url()).pathname);
      return route.fulfill({
        status: route.request().method() === 'OPTIONS' ? 204 : 200,
        headers: { 'Access-Control-Allow-Origin': '*', 'Access-Control-Allow-Methods': 'PUT, OPTIONS', 'Access-Control-Allow-Headers': 'Content-Type' },
        body: route.request().method() === 'OPTIONS' ? '' : '{}',
      });
    });
    // Automated browsers suppress uploads by default (gameUpload.ts); opt back in on loopback only after
    // intercepting the upload origin above so this test still verifies the upload path end to end.
    await page.addInitScript((origin) => {
      (globalThis as Record<string, unknown>).__legatumAllowTestUpload = origin;
    }, gamesOrigin);
  }

  // The host: security headers, the engine's MIME type, a real 404, the link-preview card.
  const index = await request.get('/');
  expect(index.headers()['content-security-policy']).toContain("script-src 'self' 'wasm-unsafe-eval'");
  expect(index.headers()['content-security-policy']).toContain("media-src 'self' https://cinematics.playlegatum.com;");
  expect(index.headers()['x-content-type-options']).toBe('nosniff');
  const html = await index.text();
  expect(html).toContain('<meta name="twitter:card" content="summary_large_image" />');
  const image = /<meta property="og:image" content="(https:\/\/[^"]+)\/og\.jpg" \/>/.exec(html);
  expect(image, 'og:image is an absolute https address').not.toBeNull();
  expect(html).not.toContain('%SITE_URL%');
  expect((await request.get('/og.jpg')).headers()['content-type']).toBe('image/jpeg');
  const wasm = await findWasmAsset(request, html);
  expect(wasm, 'built bundle references legatum_bg-*.wasm').not.toBeNull();
  const engine = await request.get(`/assets/${wasm!}`);
  expect(engine.headers()['content-type']).toBe('application/wasm');
  expect(engine.headers()['cache-control']).toContain('immutable');
  const missing = await request.get('/no-such-page');
  expect(missing.status()).toBe(404);
  expect(await missing.text()).toContain('There is nothing at this address');
  expect((await request.get('/api/status')).status()).toBe(404);
  const licencesText = await (await request.get('/THIRD_PARTY_LICENSES.txt')).text();
  expect(licencesText).toContain('SIL OPEN FONT LICENSE Version 1.1');
  expect(licencesText).toContain('PolyForm Noncommercial License 1.0.0');
  expect(licencesText).toContain('Required Notice: Copyright (c) 2026 Sam Corcos');
  expect(licencesText).toContain('Copyright (c) 2026 Sam Corcos and contributors');
  expect(licencesText).toContain('Permission is hereby granted, free of charge, to any person obtaining a copy');

  // Title: the build label carries the app version; online play is offered when the build has a relay.
  await disableHints(page);
  await page.goto('/');
  await expect(page).toHaveTitle(/^Legatum/);
  await expect(page.getByRole('heading', { name: 'Legatum', exact: true })).toBeVisible({ timeout: 60_000 });
  await expect(page.locator('.title-foot')).toContainText(`Version ${version}`);
  if (relayBuilt) await expect(page.getByRole('button', { name: /^Multiplayer/ })).toBeEnabled();
  else await expect(page.getByRole('button', { name: /^Multiplayer/ })).toBeDisabled();

  // The licence notices open inside the Credits.
  await page.getByRole('button', { name: /^How to Play/ }).click();
  await page.getByRole('navigation', { name: 'How to Play chapters' }).getByRole('button', { name: /Credits/ }).click();
  await expect(page.getByText('PolyForm Noncommercial License 1.0.0')).toBeVisible();
  await page.getByText('Open-source licences', { exact: true }).click();
  await expect(page.locator('.guide-licences pre')).toContainText('Legatum: licence and third-party notices');
  await page.getByRole('button', { name: 'Close How to Play' }).click();

  // Single player on a small map, as Athens.
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await expect(page.getByRole('heading', { name: 'Single Player', exact: true })).toBeVisible({ timeout: 60_000 });
  await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
  await page.getByRole('radiogroup', { name: 'AI level', exact: true }).getByRole('radio', { name: /^Easy/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
  const picker = page.locator('dialog[data-testid="faction-stage"][open]');
  await picker.getByRole('option', { name: /Athens/ }).click();
  // The open sheet shows Athens' portrait and crest, whatever became of the pictures they replaced.
  for (const name of ['people-athens-360', 'crest-athens-128']) {
    const picture = picker.locator(`.fs-portrait img[src*="${name}"], .fs-portrait img[srcset*="${name}"]`);
    await expect(picture).toBeVisible();
    await expect.poll(() => picture.evaluate((img: HTMLImageElement) => img.complete && img.naturalWidth > 0), { message: `${name} is loaded` }).toBe(true);
  }
  await picker.getByTestId('faction-confirm').click();
  await expect(page.getByRole('button', { name: /^Seat 1 faction:/ })).toContainText('Athens');
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
  // A new game opens on the people's introduction; Begin starts the first turn.
  const intro = page.getByTestId('people-intro');
  await skipOpeningFilm(page);
  await expect(intro.getByRole('heading', { name: 'Athens', exact: true })).toBeVisible();
  await intro.getByRole('button', { name: /^Begin/ }).click();
  await expect(intro).toHaveCount(0);

  // Play until a second city stands: grow the capital, build a Settler, walk it to a site, found.
  const capital = (await empire(page)).capital!;
  await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), capital);
  await page.locator('.city-panel .production-choice:not(.unavailable) .prod').first().click();
  let founded = false;
  for (let turn = 1; turn <= 60 && !founded; turn++) {
    await clear(page);
    const now = await empire(page);
    if (now.cities >= 2) { founded = true; break; }
    // Scouts explore on their own, so the Settler has somewhere known to go.
    for (const id of now.scouts) {
      await page.evaluate((unit) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id: unit }, true), id);
      const explore = page.getByRole('button', { name: /^Auto-explore/ }).first();
      if (await explore.isVisible() && await explore.isEnabled()) await explore.click();
    }
    if (now.settler) {
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), now.settler.id);
      const found = page.getByRole('button', { name: /^Found City/ }).first();
      if (await found.isVisible() && await found.isEnabled()) await found.click();
      else if (now.site) {
        // Right-click the site on the map: the Settler's move order, as a player gives it.
        const at = await page.evaluate((pos) => {
          const win = window as unknown as GameWindow;
          win.legatum.getState().jumpTo(pos);
          win.legatumMap.redraw();
          return win.legatumMap.toScreen(pos);
        }, now.site);
        await page.mouse.click(at.x, at.y, { button: 'right' });
      }
    } else if (!now.buildingSettler && now.capital !== null) {
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), now.capital);
      const settler = page.getByRole('button', { name: 'Build Settler', exact: true });
      if (await settler.isVisible() && await settler.getAttribute('aria-disabled') !== 'true') await settler.click();
    }
    await endTurn(page);
  }
  expect(founded, 'a second city was founded within 60 turns').toBe(true);
  const turn = Number(await page.getByTestId('turn-number').textContent());
  expect(turn).toBeGreaterThan(5);

  // Save to file is a download in a browser; Load Game reads it back to the same turn.
  await page.getByRole('button', { name: 'Menu', exact: true }).click();
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Save to file…', exact: true }).click();
  const done = await download;
  expect(done.suggestedFilename()).toBe(`legatum-turn-${turn}.legatum`);
  const file = await done.path();
  const raw = readFileSync(file);
  expect(raw[0]).toBe(0x1f);
  expect(raw[1]).toBe(0x8b);
  expect(gunzipSync(raw).toString('utf8')).toContain('"legatum-save"');

  // Orders entered this turn survive a reload: they are kept a moment after each change, beside the autosave.
  await clear(page);
  await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), (await empire(page)).capital!);
  const choices = page.locator('.city-panel .production-choice:not(.unavailable) .prod');
  const orders = () => page.evaluate(() => JSON.stringify((window as unknown as GameWindow).legatum.getState().orders[0]));
  for (let i = (await choices.count()) - 1; i >= 0 && (await orders()) === '[]'; i--) await choices.nth(i).click();
  const entered = await orders();
  expect(entered, 'an order was entered this turn').not.toBe('[]');
  await expect.poll(() => page.evaluate((expected) => new Promise<boolean>((resolve) => {
    const matches = (text: string | undefined) => {
      try { return JSON.stringify(JSON.parse(text ?? '')[0]) === expected; }
      catch { return false; }
    };
    const fallback = () => {
      try { return matches(JSON.parse(localStorage.getItem('legatum.autosave.orders.v1') ?? 'null')?.text); }
      catch { return false; }
    };
    const open = indexedDB.open('legatum-autosave-v1');
    open.onerror = () => resolve(fallback());
    open.onsuccess = () => {
      const db = open.result;
      const get = db.transaction('orders').objectStore('orders').get('current');
      get.onsuccess = () => { db.close(); resolve(matches(get.result?.text) || fallback()); };
      get.onerror = () => { db.close(); resolve(fallback()); };
    };
  }), entered), { message: 'the pending orders are saved' }).toBe(true);

  // The autosave survives a reload: Continue returns to the same turn with both cities, and the orders.
  await reload();
  const resume = page.getByRole('button', { name: /^Continue/ });
  await expect(resume).toBeEnabled();
  await expect(resume).toContainText(`Turn ${turn}`);
  await resume.click();
  await expect(page.getByTestId('turn-number')).toHaveText(String(turn), { timeout: 60_000 });
  expect((await empire(page)).cities).toBe(2);
  expect(await orders(), 'the orders entered before the reload are still there').toBe(entered);
  await endTurn(page);

  // A newest save that will not open is skipped: Continue offers the turn before it.
  await expect(page.getByTestId('turn-number')).toHaveText(String(turn + 1));
  await expect.poll(() => page.evaluate(() => new Promise<number[]>((resolve) => {
    const open = indexedDB.open('legatum-autosave-v1');
    open.onsuccess = () => {
      const db = open.result;
      const all = db.transaction('saves').objectStore('saves').getAll();
      all.onsuccess = () => { db.close(); resolve((all.result as { turn: number }[]).map((save) => save.turn)); };
    };
  })), { message: 'the new turn is saved beside the old one' }).toEqual(expect.arrayContaining([turn, turn + 1]));
  await page.evaluate((expectedTurn) => new Promise<void>((resolve, reject) => {
    const open = indexedDB.open('legatum-autosave-v1');
    open.onerror = () => reject(open.error);
    open.onsuccess = () => {
      const db = open.result;
      const tx = db.transaction('saves', 'readwrite');
      const store = tx.objectStore('saves');
      const all = store.getAll();
      all.onsuccess = () => {
        const newest = (all.result as { turn: number }[]).find((save) => save.turn === expectedTurn);
        if (!newest) { tx.abort(); reject(new Error(`Missing autosave for turn ${expectedTurn}`)); return; }
        store.put({ ...newest, text: '{"format":"legatum-save"' });
      };
      tx.oncomplete = () => { db.close(); resolve(); };
      tx.onerror = () => reject(tx.error);
    };
  }), turn + 1);
  await reload();
  await expect(page.locator('.title-notice')).toContainText(`Your latest save (turn ${turn + 1}) could not be opened. Continue opens turn ${turn} instead.`);
  await expect(resume).toContainText(`Turn ${turn}`);
  await resume.click();
  await expect(page.getByTestId('turn-number')).toHaveText(String(turn), { timeout: 60_000 });
  expect((await empire(page)).cities).toBe(2);
  await endTurn(page);

  // Load the downloaded file from the title screen.
  await reload();
  const chooser = page.waitForEvent('filechooser');
  await page.getByRole('button', { name: /^Load Game/ }).click();
  await (await chooser).setFiles(file);
  // The autosave is a game in progress, so the file asks before replacing it (ReplaceGameDialog).
  await page.getByRole('button', { name: /^Load the file/i }).click();
  await expect(page.getByTestId('turn-number')).toHaveText(String(turn), { timeout: 60_000 });
  expect((await empire(page)).cities).toBe(2);

  problems.push(...await droppedThatDoNotLoad(request, dropped));
  expect(problems, 'no console errors, failed requests, or requests beyond the static files').toEqual([]);
  if (gamesOrigin) expect(uploads.length, 'the game was sent to the upload Worker').toBeGreaterThan(0);
});
