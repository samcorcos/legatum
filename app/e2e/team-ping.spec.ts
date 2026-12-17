import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { listedGameName } from './listedName';
import { setMapSeed } from './mapSeed';

// Team pings in an online game: the Ping control shows with a human teammate, a click on the map pings that
// tile, and the teammate's browser shows the ring with a way to it. Hot seat is gone (2026-11-23), so the host
// and guest are two browser contexts joined through the real relay under wrangler dev.
const SHOTS = process.env.LEGATUM_SHOTS;

async function startOnline(host: Page, guest: Page) {
  await host.goto('/?client=wasm');
  await host.getByRole('button', { name: /^Multiplayer/ }).click();
  await host.getByLabel('Your name', { exact: true }).fill('Ada');
  await host.getByRole('button', { name: /^Host Game/ }).click();
  await expect(host.getByRole('heading', { name: 'Game room', exact: true })).toBeVisible();
  const small = host.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ });
  await small.click();
  await expect(small).toBeChecked();
  await setMapSeed(host, '9001');
  await expect(host.getByLabel('Seat 2 team', { exact: true })).toHaveValue('1');
  await host.getByLabel('Seat 2 team', { exact: true }).selectOption('0');

  await guest.goto('/?client=wasm');
  await guest.getByRole('button', { name: /^Multiplayer/ }).click();
  await guest.getByRole('button', { name: /^Join Game/ }).click();
  const row = guest.locator('.online-room').filter({ hasText: await listedGameName(host) });
  await expect(row).toHaveCount(1, { timeout: 20_000 });
  await row.getByRole('button', { name: /^Join/ }).click();
  await guest.getByRole('row').nth(2).getByRole('button', { name: 'Take seat', exact: true }).click();
  await guest.getByLabel('Your name', { exact: true }).fill('Alice');
  await guest.getByRole('button', { name: /^Ready Lock/ }).click();

  const start = host.getByRole('button', { name: /^Start game/ });
  await expect(start).toBeEnabled();
  await start.click();
  for (const page of [host, guest]) {
    await expect(page.getByTestId('turn-number')).toHaveText('1');
    const gotIt = page.getByRole('button', { name: 'Got it', exact: true });
    if (await gotIt.count()) await gotIt.click();
  }
}

// advisorDiscovery.ts's DISCOVERY_IDS (importing it here pulls the app's assets into the test runner).
const DISCOVERY_IDS = ['cityAutomation', 'autoExplore', 'tileImprovements', 'productionQueue', 'heal', 'autoFire', 'modernize', 'airOperations', 'teamPing', 'siege', 'projects', 'mapYields', 'cities', 'diplomacy', 'deals', 'quickTrade', 'egyptGrow', 'pillage', 'promotion', 'renameVeteran', 'rivers', 'breachWalls', 'harrying', 'coalition', 'waypoints'];

const pingCount = (page: Page) => page.evaluate(() => (window as unknown as { legatum: { getState(): { pings: unknown[] } } }).legatum.getState().pings.length);

for (const [w, h] of [[1000, 600], [1440, 900]]) {
  test(`a ping reaches the teammate's browser at ${w}x${h}`, async ({ page: host, guestPage: guest, relay: _relay }) => {
    test.setTimeout(150_000);
    await host.setViewportSize({ width: w, height: h });
    await guest.setViewportSize({ width: w, height: h });
    await startOnline(host, guest);

    const control = host.getByTestId('ping-control');
    await expect(control).toBeInViewport({ ratio: 1 });
    const button = host.getByTestId('ping-button');
    await expect(button).toHaveText(/^Ping\s*P$/);
    if (SHOTS) await host.screenshot({ path: `${SHOTS}/ping-control-${w}x${h}.png` });
    await button.click();
    await expect(button).toHaveText(/^Cancel ping\s*Esc$/);
    await expect(host.getByTestId('ping-hint')).toHaveText('Click a tile to ping it');
    await expect(button).toHaveAttribute('aria-pressed', 'true');
    // Click the map a little off centre: the tile there is the ping.
    const map = host.locator('[data-game-map]');
    const box = (await map.boundingBox())!;
    await host.mouse.click(box.x + box.width * 0.45, box.y + box.height * 0.5);
    await expect(button).toHaveText(/^Ping\s*P$/);
    expect(await pingCount(host)).toBe(1);
    if (SHOTS) await host.screenshot({ path: `${SHOTS}/ping-live-${w}x${h}.png` });

    // The teammate's browser shows who pinged and a way to it.
    await expect(guest.getByTestId('ping-go')).toHaveText(/Ada pinged · Go to ping$/, { timeout: 20_000 });
    await expect(guest.getByTestId('ping-go')).toBeInViewport({ ratio: 1 });
    if (SHOTS) await guest.screenshot({ path: `${SHOTS}/ping-teammate-${w}x${h}.png` });
  });
}

// A phone gets the shell (2026-12-17, #2178): the game starts at the desktop size, then the host's window narrows
// (the host's page has no touch screen, so it clicks).
async function narrowHost(host: Page) {
  await host.setViewportSize({ width: 320, height: 568 });
  await expect(host.locator('.m-shell')).toBeVisible();
  await host.evaluate(() => (window as unknown as { legatum: { getState(): { select(s: null): void } } }).legatum.getState().select(null));
}

/** The centre of a control is the control itself, not something drawn over it. */
const uncovered = (button: import('@playwright/test').Locator) => button.evaluate((el) => {
  const b = el.getBoundingClientRect();
  return el.contains(document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2));
});

/** A map point clear of the shell's top row and tools: the middle of the window, a little high. */
async function clearMapPoint(host: Page) {
  const at = await host.evaluate(() => ({ x: Math.round(innerWidth / 2), y: Math.round(innerHeight * .4) }));
  expect(await host.evaluate(({ x, y }) => !!document.elementFromPoint(x, y)?.closest('[data-game-map]'), at)).toBe(true);
  return at;
}

test('on a phone, Ping is a map tool over the map uncovered and a ping reaches the teammate', async ({ page: host, guestPage: guest, relay: _relay }) => {
  test.setTimeout(150_000);
  await host.setViewportSize({ width: 1000, height: 600 });
  await guest.setViewportSize({ width: 1000, height: 600 });
  await startOnline(host, guest);
  await narrowHost(host);
  const button = host.getByTestId('ping-button');
  await expect(button).toBeInViewport({ ratio: 1 });
  expect(await uncovered(button)).toBe(true);
  await button.click();
  await expect(button).toHaveAttribute('aria-pressed', 'true');
  const at = await clearMapPoint(host);
  await host.mouse.click(at.x, at.y);
  await expect.poll(() => pingCount(host)).toBe(1);
  await expect(guest.getByTestId('ping-go')).toHaveText(/Ada pinged · Go to ping$/, { timeout: 20_000 });
});

test('on a short phone the Ping lesson keeps Ping reachable over the This Turn sheet', async ({ page: host, guestPage: guest, relay: _relay }) => {
  test.setTimeout(150_000);
  // The advisor on with every other lesson learned (advisorDiscovery.ts's DISCOVERY_IDS), so Ping's lesson is next.
  await host.addInitScript((seen) => {
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: true, seen }));
  }, ['welcome', 'report', 'howToWin', ...DISCOVERY_IDS.filter((id) => id !== 'teamPing')]);
  await host.setViewportSize({ width: 1000, height: 600 });
  await guest.setViewportSize({ width: 1000, height: 600 });
  await startOnline(host, guest);
  await narrowHost(host);
  // The lesson starts from turn 3 with nothing selected.
  await host.evaluate(() => {
    const store = (window as unknown as { legatum: { getState(): { views: { turn: number }[] | null; seat: number; select(s: null): void }; setState(p: object): void } }).legatum;
    const s = store.getState();
    store.setState({ views: s.views!.map((v, i) => (i === s.seat ? { ...v, turn: 3 } : v)) });
    s.select(null);
  });
  const card = host.getByTestId('advisor');
  await expect(card).toHaveAttribute('data-advisor-id', 'teamPing', { timeout: 15_000 });
  await host.getByRole('button', { name: /^This Turn: turn/ }).click();
  await expect(host.getByTestId('this-turn-sheet')).toBeVisible();
  // The tools column steps back under a sheet, but the lesson keeps Ping, uncovered.
  await expect(card).toHaveAttribute('data-advisor-id', 'teamPing');
  const button = host.getByTestId('ping-button');
  await expect(button).toBeInViewport({ ratio: 1 });
  expect(await uncovered(button)).toBe(true);
  await button.click();
  await expect(button).toHaveAttribute('aria-pressed', 'true');
});

test('a solo game has no Ping control', async ({ page }) => {
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1');
  await expect(page.getByTestId('ping-control')).toHaveCount(0);
});
