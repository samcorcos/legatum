// The desktop app plays a whole game with no connection (issue 2270): the shell (main.cjs) serves app/dist, films
// packed in, from legatum://app/, and every request to the internet fails as it would with the network cable out
// (a dead proxy refuses them; each one is also recorded). The app must open, play its opening film from its own
// files, run turns, keep the game when it is closed and continue it on the next launch.
import { mkdtempSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, relative, resolve } from 'node:path';
import { _electron as electron, expect, test, type ElectronApplication, type Page } from '@playwright/test';

const ROOT = resolve(__dirname, '../..');
const films = require(join(ROOT, 'app/src/assets/cinematics/manifest.json')) as { films: Record<string, { sha256: string }> };
const audio = require(join(ROOT, 'app/public/audio/manifest.json')) as { file: string }[];

type Game = { getState(): { views?: { turn: number }[] } };

// A build made with the games service baked in (scripts/build-web.sh, as CI does) tries to send each finished turn's
// history to it. That upload is meant to fail offline: the game waits in the app's upload queue (platform/archive.ts)
// and goes when the connection is back. It is recorded apart; anything else the app asks the internet for fails the test.
const isGameUpload = (url: string) => /^https:\/\/[^/]+\/v1\/games\//.test(url);

const started = Date.now();
const stage = (what: string) => console.log(`[${((Date.now() - started) / 1000).toFixed(1)}s] ${what}`);

async function launch(userData: string): Promise<{ app: ElectronApplication; page: Page; outside: string[]; uploads: string[]; problems: string[] }> {
  const packaged = process.env.LEGATUM_DESKTOP_EXECUTABLE;
  // No network: every http(s) request goes to a proxy that is not there.
  const offline = ['--proxy-server=http://127.0.0.1:9', '--proxy-bypass-list=<-loopback>'];
  const app = await electron.launch({
    ...(packaged ? { executablePath: packaged, args: offline } : { args: [join(ROOT, 'desktop/main.cjs'), ...offline] }),
    env: { ...process.env, LEGATUM_USER_DATA: userData, ...(packaged ? {} : { LEGATUM_WEB_ROOT: join(ROOT, 'app/dist') }) },
  });
  // Electron's own output and each stage below go to the log, so a run that stalls in CI shows where.
  app.process().stdout?.on('data', (data) => process.stdout.write(`[electron] ${data}`));
  app.process().stderr?.on('data', (data) => process.stdout.write(`[electron] ${data}`));
  stage('launched');
  // Web links go to the system browser. Record them instead: a real browser started by the test (xdg-open on Linux)
  // holds the app's output open, and closing the app then never finishes.
  await app.evaluate(({ shell }) => {
    const opened: string[] = [];
    (globalThis as unknown as { opened: string[] }).opened = opened;
    shell.openExternal = async (url: string) => { opened.push(url); };
  });
  const outside: string[] = [];
  const uploads: string[] = [];
  const problems: string[] = [];
  await app.context().route(/^(https?|wss?):/, (route) => {
    const url = route.request().url();
    (isGameUpload(url) ? uploads : outside).push(url);
    return route.abort('internetdisconnected');
  });
  const page = await app.firstWindow();
  stage(`window open at ${page.url()}`);
  page.on('pageerror', (error) => problems.push(`uncaught: ${error.message}`));
  page.on('console', (message) => {
    // Chromium logs each refused request; the upload's own refusal is expected (its location is the upload's address).
    if (message.type() === 'error' && !isGameUpload(message.location().url)) problems.push(`console: ${message.text()}`);
  });
  page.on('response', (response) => { if (response.status() >= 400) problems.push(`HTTP ${response.status()}: ${response.url()}`); });
  return { app, page, outside, uploads, problems };
}

const opened = (app: ElectronApplication) => app.evaluate(() => (globalThis as unknown as { opened: string[] }).opened);
/** Every file of the 3D map's models, as scripts/build-map-web.sh copies them into the build. */
const models = readdirSync(join(ROOT, 'assets/tabletop'), { recursive: true, withFileTypes: true })
  .filter((entry) => entry.isFile())
  .map((entry) => relative(join(ROOT, 'assets/tabletop'), join(entry.parentPath, entry.name)).replaceAll('\\', '/'));

/** GitHub's Mac has a graphics chip, so 3D that doesn't start there is a fault. `LEGATUM_EXPECT_3D=1` says so of another computer, 0 of none. */
const expect3d = process.env.LEGATUM_EXPECT_3D ? process.env.LEGATUM_EXPECT_3D === '1' : process.platform === 'darwin';

/** The map the game is on once 3D has started or given up. A computer with a graphics chip must get 3D; one without (GitHub's
 * Windows and Linux) must try it, get 2D and play on. */
async function settledMap(page: Page): Promise<string> {
  const { api, chip } = await page.evaluate(async () => {
    type Gpu = { requestAdapter(options: { powerPreference: string }): Promise<{ info: { vendor: string; architecture: string; isFallbackAdapter?: boolean } } | null> };
    const gpu = (navigator as unknown as { gpu?: Gpu }).gpu;
    const info = (await gpu?.requestAdapter({ powerPreference: 'high-performance' }))?.info;
    return { api: !!gpu, chip: info && { name: `${info.vendor} ${info.architecture}`.trim(), software: !!info.isFallbackAdapter } };
  });
  const map = page.locator('canvas.map-canvas');
  const solid = expect3d || (!!chip && !chip.software);
  await expect(map).toHaveAttribute('data-map-status', solid ? 'active' : chip ? /^(active|failed)$/ : api ? 'failed' : 'off', { timeout: 90_000 });
  const mode = (await map.getAttribute('data-map-mode'))!;
  if (solid) {
    expect(mode).toBe('3d');
    await expect(page.locator('canvas[data-map-surface="3d"]')).toBeVisible();
    // The sign goes once a picture holds every model.
    await expect(page.getByText('Starting the 3D map', { exact: true })).toHaveCount(0, { timeout: 60_000 });
  }
  stage(`${mode} map on ${chip ? `${chip.name}${chip.software ? ' (software)' : ''}` : 'no graphics chip'}`);
  return mode;
}

/** Settings offers the website's choices, and says why the map is 2D when 3D couldn't start. */
async function checkSettings(page: Page, mode: string) {
  await page.getByRole('button', { name: 'Menu', exact: true }).click();
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Settings', exact: true });
  await expect(dialog.getByRole('group', { name: 'Map view' }).getByRole('button', { name: mode.toUpperCase(), exact: true })).toHaveAttribute('aria-pressed', 'true');
  const quality = dialog.getByRole('group', { name: 'Graphics quality' });
  if (mode === '3d') await expect(quality.getByRole('button', { name: 'High', exact: true })).toHaveAttribute('aria-pressed', 'true');
  else {
    await expect(quality).toHaveCount(0);
    await expect(dialog.getByText(/^(The 3D map (couldn't start|stopped)\. Choose 3D to try again\.|This computer cannot show the 3D map\.)$/)).toBeVisible();
  }
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
}

const turn = (page: Page) => page.evaluate(() => (window as unknown as { legatum: Game }).legatum.getState().views?.[0]?.turn ?? 0);

test('the desktop app plays offline: opening film, sounds and turns from its own files, and the game survives a restart', async () => {
  const userData = mkdtempSync(join(tmpdir(), 'legatum-desktop-'));
  const first = await launch(userData);
  const { page } = first;
  await expect(page).toHaveURL(/^legatum:\/\/app\//);
  await expect(page).toHaveTitle(/^Legatum/);
  expect(await page.evaluate(() => (window as unknown as { legatumDesktop?: { platform: string } }).legatumDesktop?.platform)).toBe(process.platform);
  // The page gets no Node, opens no windows and cannot navigate off the app (web links go to the system browser).
  expect(await page.evaluate(() => typeof (window as unknown as { require?: unknown }).require)).toBe('undefined');
  await page.evaluate(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })));
  await expect(page.getByRole('heading', { name: 'Legatum', exact: true })).toBeVisible({ timeout: 60_000 });
  stage('main menu');
  await expect(page.getByText('Runs best in Chrome')).toHaveCount(0);
  expect(await page.evaluate(() => window.open('https://example.com/') === null)).toBe(true);
  await expect.poll(() => opened(first.app)).toEqual(['https://example.com/']);
  expect(first.app.windows()).toHaveLength(1);

  await page.getByRole('button', { name: /^Single Player/ }).click();
  await expect(page.getByRole('heading', { name: 'Single Player', exact: true })).toBeVisible({ timeout: 60_000 });
  await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
  await page.getByRole('radiogroup', { name: 'AI level', exact: true }).getByRole('radio', { name: /^Very Easy/ }).click();
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
  stage('game started');

  // The opening film plays from the copy packed inside the app.
  const opening = page.getByTestId('opening-cinematic');
  await expect(opening).toBeVisible({ timeout: 30_000 });
  const video = opening.locator('video');
  await expect(video).toHaveAttribute('src', `./cinematics/opening/${films.films.opening.sha256}.mp4`);
  await expect.poll(() => video.evaluate((v: HTMLVideoElement) => v.readyState >= 2 && !v.error), { timeout: 30_000 }).toBe(true);
  await opening.getByRole('button', { name: /^Skip/ }).click();
  const intro = page.getByTestId('people-intro');
  await intro.getByRole('button', { name: /^Begin/ }).click();
  await expect(intro).toHaveCount(0);

  // Every music track and sound is in the app (an automated window stays silent, so they are checked as files).
  const missing = await page.evaluate(async (files) => {
    const bad: string[] = [];
    for (const file of files) { const r = await fetch(`./audio/${file}`); if (!r.ok || (await r.arrayBuffer()).byteLength === 0) bad.push(file); }
    return bad;
  }, audio.map((entry) => entry.file));
  expect(missing).toEqual([]);

  // Every model of the 3D map is in the app too, and a new player's game opens in 3D.
  const absent = await page.evaluate(async (files) => {
    const bad: string[] = [];
    for (const file of files) { const r = await fetch(`./map-gpu/board/${file}`, { method: 'HEAD' }); if (!r.ok || r.headers.get('content-length') === '0') bad.push(file); }
    return bad;
  }, models);
  expect(models.length).toBeGreaterThan(0);
  expect(absent).toEqual([]);
  const mode = await settledMap(page);
  await checkSettings(page, mode);

  // Three turns, the AI empires playing theirs.
  type Ready = { getState(): { toggleReady(): Promise<void> } };
  for (let i = 1; i <= 3; i++) {
    await page.evaluate(() => (window as unknown as { legatum: Ready }).legatum.getState().toggleReady());
    await expect.poll(() => turn(page), { timeout: 60_000 }).toBe(1 + i);
    stage(`turn ${1 + i}`);
  }
  await expect(page.locator('canvas.map-canvas')).toHaveAttribute('data-map-mode', mode);
  expect(first.outside, 'requests that would need a connection').toEqual([]);
  expect(first.problems).toEqual([]);
  // The autosave is written to the app's database a moment after the turn resolves; close once it holds turn 4.
  await expect.poll(() => page.evaluate(() => new Promise<number>((done) => {
    const open = indexedDB.open('legatum-autosave-v1');
    open.onerror = () => done(0);
    open.onsuccess = () => {
      const db = open.result;
      const all = db.transaction('saves').objectStore('saves').getAll();
      all.onsuccess = () => { db.close(); done(Math.max(0, ...all.result.map((r: { turn: number }) => r.turn))); };
      all.onerror = () => { db.close(); done(0); };
    };
  })), { timeout: 30_000 }).toBe(4);
  await first.app.close();
  stage('closed; launching again');

  // The next launch continues the same game from the same saves.
  const second = await launch(userData);
  await expect(second.page.getByRole('heading', { name: 'Legatum', exact: true })).toBeVisible({ timeout: 60_000 });
  await second.page.getByRole('button', { name: /^Continue/ }).click();
  await expect.poll(() => turn(second.page), { timeout: 60_000 }).toBe(4);
  expect(await settledMap(second.page)).toBe(mode);
  expect(second.outside).toEqual([]);
  expect(second.problems).toEqual([]);
  // Last, because Playwright then waits on the navigation the app refused: a web link never replaces the game.
  await second.page.evaluate(() => { const a = document.createElement('a'); a.href = 'https://example.com/'; document.body.append(a); a.click(); a.remove(); });
  await second.page.waitForTimeout(500);
  expect(await second.app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows().map((w) => w.webContents.getURL()))).toEqual(['legatum://app/']);
  expect(await opened(second.app)).toEqual(['https://example.com/']);
  await second.app.close();
});
