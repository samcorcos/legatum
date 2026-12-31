// Screen tour, online co-op in the browser: the Multiplayer menu, the game list in every network state,
// the host's game room as the host and a guest see it, and both players on turn one (top bar, seat bar,
// game menu). Run it alone with `npx playwright test e2e/tour/online`. Needs app/dist built for the
// e2e relay (LEGATUM_RELAY_URL=http://127.0.0.1:8787 scripts/build-web.sh --skip-wasm); the host and
// guest test starts the real relay under wrangler dev (fixtures.ts). Shots land in
// test-results/screen-tour/<size>/online/.
import type { Page, Route } from '@playwright/test';
import { readFileSync, writeFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import type { SaveFile } from '../../src/store';
import { E2E_RELAY, expect, testWithFailingRequests } from '../fixtures';
import { dismissInterstitials, endPlanning } from '../turnActions';
import { chooseCapitalProduction } from '../opening';
import { SIZES, shot, type GameWindow } from './helpers';
import { setMapSeed } from '../mapSeed';

const noHints = (p: Page) => p.addInitScript(() => {
  if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
});

/** The people's introduction opens on a new game's first turn (PR 135); Begin closes it. */
async function begin(page: Page) {
  const intro = page.getByTestId('people-intro');
  // A new game opens with its film, then the people's introduction.
  const film = page.getByTestId('opening-cinematic');
  if (await film.isVisible().catch(() => false)) {
    await film.getByRole('button', { name: /^Skip/ }).click();
    await expect(film).toHaveCount(0);
    await expect(intro).toBeVisible();
  }
  if (await intro.isVisible().catch(() => false)) await intro.getByRole('button', { name: /^Begin/ }).click();
  await expect(intro).toHaveCount(0);
}

async function multiplayer(page: Page) {
  await page.goto('/');
  await page.getByRole('button', { name: /^Multiplayer/ }).click();
}

const cors = { 'access-control-allow-origin': '*' };

for (const size of SIZES) testWithFailingRequests.describe(`online screens ${size.name}`, () => {
  testWithFailingRequests.use({ viewport: { width: size.width, height: size.height } });

  testWithFailingRequests('multiplayer menu: normal, no relay, opening, failed', async ({ page }) => {
    await noHints(page);
    await multiplayer(page);
    await expect(page.getByRole('button', { name: /^Host Game/ })).toBeVisible();
    await page.mouse.move(5, 5);
    await shot(page, size, '20-online-menu');

    // A build with no relay disables Multiplayer with a reason.
    await page.getByRole('button', { name: /Back/ }).click();
    await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum; s.setState({ online: { ...s.getState().online!, relay: null } }); });
    await expect(page.getByRole('button', { name: /^Multiplayer/ })).toBeDisabled();
    await shot(page, size, '21-online-menu-no-relay');

    // Opening: the relay never answers the room request.
    const slow = await page.context().newPage();
    await slow.route(`${E2E_RELAY}/rooms`, () => { /* hang */ });
    await multiplayer(slow);
    await slow.getByRole('button', { name: /^Host Game/ }).click();
    await expect(slow.getByText('Opening your game…')).toBeVisible();
    await slow.mouse.move(5, 5);
    await shot(slow, size, '22-online-menu-opening');

    // Failed: the relay refuses.
    const bad = await page.context().newPage();
    await bad.route(`${E2E_RELAY}/rooms`, (r: Route) => r.abort());
    await multiplayer(bad);
    await bad.getByRole('button', { name: /^Host Game/ }).click();
    await expect(bad.getByText(/Could not open your game/)).toBeVisible();
    await bad.mouse.move(5, 5);
    await shot(bad, size, '23-online-menu-failed');
  });

  // Every refusal the relay can give to a new game, as the Multiplayer menu shows it. The relay's real answers are
  // staged, with Retry-After readable only where the relay exposes it (a cross-origin page sees no other header).
  const REFUSALS = [
    { id: '24a-refused-too-fast', status: 429, error: 'You are opening games too quickly. Try again in a few minutes.', headers: { 'retry-after': '300', 'access-control-expose-headers': 'Retry-After' }, sub: 'Try again in 5 minutes', retry: false },
    { id: '24b-refused-too-many', status: 429, error: 'You already have 2 games open. Close one before hosting another.', headers: {}, sub: 'Close one of your games first', retry: false },
    { id: '24c-refused-full', status: 503, error: 'This lobby is full. Try again in a few minutes.', headers: {}, sub: 'Try again', retry: true },
    { id: '24d-refused-closed', status: 503, error: 'Hosting new games is paused. Try again later.', headers: {}, sub: 'Paused for now', retry: false },
    { id: '24f-refused-network', status: 429, error: 'Too many games are open from your network. Try again later.', headers: {}, sub: 'Too many from your network', retry: false },
  ] as const;
  const refuse = (page: Page, r: { status: number; error: string; headers: Record<string, string> }) =>
    page.route(`${E2E_RELAY}/rooms`, (route: Route) => route.request().method() === 'OPTIONS'
      ? route.fulfill({ status: 204, headers: { ...cors, 'access-control-allow-headers': 'content-type', 'access-control-allow-methods': 'POST, OPTIONS' } })
      : route.fulfill({ status: r.status, contentType: 'application/json', headers: { ...cors, ...r.headers }, body: JSON.stringify({ error: r.error }) }));
  /** The menu stays inside the window and above the title footer, whatever lines are showing. */
  const expectMenuAboveFooter = async (page: Page, what: string) => {
    const box = await page.evaluate(() => ({
      menu: document.querySelector('.title-menu')!.getBoundingClientRect().bottom,
      foot: document.querySelector('.title-foot')!.getBoundingClientRect().top,
      height: window.innerHeight,
    }));
    console.log(`[tour] ${what}: menu bottom ${Math.round(box.menu)}, footer top ${Math.round(box.foot)}, window ${box.height}`);
    expect(box.menu, `${what}: the menu ends above the title footer`).toBeLessThanOrEqual(box.foot);
    expect(box.menu, `${what}: the menu is inside the window`).toBeLessThanOrEqual(box.height);
  };

  testWithFailingRequests('multiplayer menu: five host refusals, and the worst case with a game open', async ({ page }) => {
    await noHints(page);
    for (const r of REFUSALS) {
      const p = await page.context().newPage();
      await refuse(p, r);
      await multiplayer(p);
      await p.getByRole('button', { name: /^Host Game/ }).click();
      await expect(p.locator('.title-notice')).toHaveText(r.error.includes('2 games') ? 'Your internet connection already has 2 games open. Close one before hosting another.' : /.+/);
      expect(await p.getByRole('button', { name: /^Host Game/ }).evaluate((b) => b.classList.contains('primary'))).toBe(r.retry);
      expect(await p.getByRole('button', { name: /^Join Game/ }).evaluate((b) => b.classList.contains('primary'))).toBe(!r.retry);
      await expect(p.getByRole('button', { name: /^Host Game/ })).toContainText(r.sub);
      await p.mouse.move(5, 5);
      await expectMenuAboveFooter(p, r.id);
      await shot(p, size, r.id);
    }
    // The relay is unreachable: Try again is true, and Host Game stays the primary.
    const off = await page.context().newPage();
    await off.route(`${E2E_RELAY}/rooms`, (r: Route) => r.abort());
    await multiplayer(off);
    await off.getByRole('button', { name: /^Host Game/ }).click();
    await expect(off.getByRole('button', { name: /^Host Game/ })).toContainText('Try again');
    await off.mouse.move(5, 5);
    await shot(off, size, '24e-refused-offline');

    // Worst case: a game is open (Resume row) and a two-line notice, at once. The name field has no note: the public
    // game list never shows a typed name.
    const worst = await page.context().newPage();
    await refuse(worst, REFUSALS[0]);
    await multiplayer(worst);
    await worst.evaluate(() => { (window as unknown as GameWindow).legatum.setState({ views: [{ turn: 14, players: [{ id: 0, is_human: true, faction: 'Rome' }] }] as never }); });
    // The worst case lists two hosted games in the Join door too.
    const mine = await worst.evaluate(() => (window as unknown as GameWindow).legatum.getState().online as { build: string; rules_version: number; protocol: number });
    await worst.route(`${E2E_RELAY}/lobby`, (route: Route) => route.fulfill({ contentType: 'application/json', headers: cors, body: JSON.stringify({ rooms: [
      { room: 'gh42', name: 'Golden Harbour 42', locked: false, players: 2, humans: 1, open_seats: 1 },
      { room: 'sg15', name: 'Scarlet Garden 15', locked: true, players: 3, humans: 2, open_seats: 2 },
    ].map((r) => ({ ...r, build: mine.build, rules_version: mine.rules_version, protocol: mine.protocol, phase: 'staging', turn: 0, updated_ms: 0 })) }) }));
    await expect(worst.locator('.open-games .online-room')).toHaveCount(2, { timeout: 10_000 });
    await worst.getByLabel('Your name', { exact: true }).fill('Ada \u{1F600}');
    await worst.getByRole('button', { name: /^Host Game/ }).click();
    await expect(worst.locator('.title-notice')).toBeVisible();
    await worst.mouse.move(5, 5);
    await expect(worst.locator('.host-name .host-name-note')).toHaveCount(0);
    await shot(worst, size, '25a-menu-worst-case');
    await expectMenuAboveFooter(worst, '25a worst case (Resume + notice)');
  });

  // The two ways a guest's connection can be stopped, on the Join screen with six seats: the notice sits under the
  // header at scroll 0, never below the seats.
  for (const [id, message] of [
    ['26a-join-too-many', 'Too many people on your internet connection have joined this game. Close any extra windows, then join again.'],
    ['26b-join-still-too-fast', 'You are still sending too much, too fast. Wait a minute, then join again.'],
  ] as const) testWithFailingRequests(`join screen, six seats: ${id}`, async ({ page }) => {
    await noHints(page);
    await page.goto('/');
    // Wait for boot: a state set before it finishes is replaced by the title screen.
    await expect(page.getByRole('button', { name: /^Multiplayer/ })).toBeVisible();
    await page.evaluate((error) => {
      const factions = ['Athens', 'Byzantium', 'Celts', 'Mongols', 'India', 'Germany'] as const;
      const seats = factions.map((faction, i) => ({ seat: i, player: i, name: `Player ${i + 1}`, faction, connected: i === 1, reserved: false, ready: false, orders: 0 }));
      (window as unknown as GameWindow).legatum.setState({
        screen: 'join', error,
        net: { status: { mode: 'server', has_game: true, turn: 1, seats, is_local: false }, mySeat: null, seats, conn: 'closed' },
      } as never);
    }, message);
    await expect(page.getByRole('heading', { name: 'Choose your seat' })).toBeVisible();
    await page.mouse.move(5, 5);
    const alert = page.getByRole('alert').filter({ hasText: message });
    await expect(alert).toBeVisible();
    const box = (await alert.boundingBox())!;
    const first = (await page.locator('.join-seat').first().boundingBox())!;
    expect(box.y + box.height, 'the notice is in the window at scroll 0').toBeLessThanOrEqual(size.height);
    expect(box.y + box.height, 'the notice sits above the seats').toBeLessThanOrEqual(first.y);
    await shot(page, size, id);
  });

  testWithFailingRequests('game list: loading, empty, error, with rooms', async ({ page }) => {
    let rooms: unknown[] = [];
    let mode: 'ok' | 'fail' | 'hang' = 'hang';
    await page.route(`${E2E_RELAY}/lobby`, (route: Route) => {
      if (mode === 'hang') return; // loading
      return route.fulfill(mode === 'fail'
        ? { status: 500, contentType: 'application/json', headers: cors, body: '{"error":"down"}' }
        : { status: 200, contentType: 'application/json', headers: cors, body: JSON.stringify({ rooms }) });
    });
    await multiplayer(page);
    const mine = await page.evaluate(() => {
      const info = (window as unknown as GameWindow).legatum.getState().online!;
      return { build: info.build, rules_version: info.rules_version, protocol: info.protocol };
    });
    const room = (over: Record<string, unknown> = {}) => ({
      room: 'room-aaaaaaaa', name: 'Amber Harbour 07', ...mine, players: 2, humans: 2, open_seats: 1, phase: 'staging', turn: 0, updated_ms: 1, ...over,
    });
    await page.getByRole('button', { name: /^Join Game/ }).click();
    await page.mouse.move(5, 5);
    await shot(page, size, '30-list-loading');

    // Back leads to the Multiplayer menu.
    mode = 'ok';
    await page.getByRole('button', { name: /Back/ }).click();
    await page.getByRole('button', { name: /^Join Game/ }).click();
    await expect(page.getByText('No games are being hosted right now.')).toBeVisible();
    await page.mouse.move(5, 5);
    await shot(page, size, '31-list-empty');

    mode = 'fail';
    await page.getByRole('button', { name: /Back/ }).click();
    await page.getByRole('button', { name: /^Join Game/ }).click();
    await expect(page.getByText('The list of games could not be loaded.')).toBeVisible();
    await page.mouse.move(5, 5);
    await shot(page, size, '32-list-error');

    mode = 'ok';
    rooms = [
      room(),
      room({ room: 'room-a2', name: 'Cobalt Steppe 41' }),
      room({ room: 'room-a3', name: 'Saffron Citadel 93' }),
      room({ room: 'room-bbbbbbbb', name: 'Ivory Highland 12', build: '8.9.70', phase: 'playing', turn: 14, players: 3 }),
      room({ room: 'room-cccccccc', name: 'Granite Lantern 60', phase: 'playing', turn: 31, players: 4, open_seats: 0 }),
      room({ room: 'room-dddddddd', name: 'Scarlet Meadow 28', rules_version: mine.rules_version - 1 }),
    ];
    await page.getByRole('button', { name: /Back/ }).click();
    await page.getByRole('button', { name: /^Join Game/ }).click();
    await expect(page.locator('.online-room')).toHaveCount(6, { timeout: 8000 });
    await page.mouse.move(5, 5);
    await shot(page, size, '33-list-rooms');

    // Join a room with no host behind it: the failure shows in its row.
    await page.locator('.online-room').first().getByRole('button', { name: /^Join/ }).click();
    await expect(page.locator('.online-room').first().getByRole('alert')).toBeVisible({ timeout: 15_000 });
    await page.mouse.move(5, 5);
    await shot(page, size, '34-list-join-error');
  });
});

// Without the console-error watch: the last shot closes the host's tab, and the guest's status checks
// then get the relay's 503 (host away) on purpose.
for (const size of SIZES) testWithFailingRequests.describe(`online co-op ${size.name}`, () => {
  testWithFailingRequests.use({ viewport: { width: size.width, height: size.height } });

  testWithFailingRequests('host and guest play, then Continue hosts the save and the guest rejoins', async ({ page: host, browser, baseURL, relay }) => {
    testWithFailingRequests.setTimeout(420_000);
    const guestContext = await browser.newContext({ baseURL, viewport: { width: size.width, height: size.height } });
    let guest = await guestContext.newPage();
    expect(relay).toBeTruthy();
    const hostName = `Ada ${String(Date.now()).slice(-5)}`;
    await noHints(host);
    await noHints(guest);
    await multiplayer(host);
    await host.getByLabel('Your name', { exact: true }).fill(hostName);
    // The game list names a room from its id, never the typed name: the relay's answer says which name it got.
    const created = host.waitForResponse((r) => r.url().endsWith('/rooms') && r.request().method() === 'POST');
    await host.getByRole('button', { name: /^Host Game/ }).click();
    const listedName = ((await (await created).json()) as { name: string }).name;
    await expect(host.getByRole('heading', { name: 'Game room', exact: true })).toBeVisible();
    await expect(host.locator('.invite-name')).toHaveText(listedName);
    await expect(host.getByText('Waiting for every online seat to be taken and Ready.', { exact: true })).toBeVisible();
    await host.mouse.move(5, 5);
    await shot(host, size, '40-host-room-waiting');
    const small = host.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ });
    await small.click();
    await setMapSeed(host, '20240926');
    await expect(host.getByLabel('Seat 2 team', { exact: true })).toHaveValue('1');
    await host.getByLabel('Seat 2 team', { exact: true }).selectOption('0');
    await host.evaluate(() => { (document.activeElement as HTMLElement | null)?.blur(); for (const el of document.querySelectorAll('*')) if (el.scrollTop) el.scrollTop = 0; });

    await multiplayer(guest);
    await guest.getByRole('button', { name: /^Join Game/ }).click();
    const row = guest.locator('.online-room').filter({ hasText: listedName });
    await expect(row).toHaveCount(1, { timeout: 20_000 });
    await guest.mouse.move(5, 5);
    await shot(guest, size, '41-guest-list-live');
    await row.getByRole('button', { name: /^Join/ }).click();
    await expect(guest.getByRole('heading', { name: 'Game room', exact: true })).toBeVisible();
    await expect(guest.getByLabel('Your name', { exact: true })).toBeVisible();
    await guest.mouse.move(5, 5);
    await shot(guest, size, '42-guest-room-arrived');
    await guest.getByLabel('Your name', { exact: true }).fill('Alice');
    await guest.mouse.move(5, 5);
    await shot(guest, size, '43-guest-room-seated');
    await guest.getByRole('button', { name: /^Ready Lock/ }).click();
    const start = host.getByRole('button', { name: /^Start game/ });
    await expect(start).toBeEnabled();
    await guest.mouse.move(5, 5);
    await shot(guest, size, '44-guest-room-ready');
    await host.mouse.move(5, 5);
    await shot(host, size, '45-host-room-ready');

    await start.click();
    for (const p of [host, guest]) {
      await expect(p.getByTestId('turn-number')).toHaveText('1', { timeout: 90_000 });
      await expect(p.locator('.loading-screen')).toHaveCount(0);
      await p.waitForTimeout(800);
      await begin(p);
      await dismissInterstitials(p);
    }
    await host.mouse.move(size.width / 2, size.height - 4);
    await shot(host, size, '50-host-turn-one');
    await guest.mouse.move(size.width / 2, size.height - 4);
    await shot(guest, size, '51-guest-turn-one');

    // Team ping controls and the arriving teammate ping, each in its own browser.
    await expect(host.getByTestId('ping-button')).toHaveText(/^Ping\s*P$/);
    await host.mouse.move(5, size.height / 2);
    await shot(host, size, '51a-ping-idle');
    await host.getByTestId('ping-button').click();
    await expect(host.getByTestId('ping-hint')).toHaveText('Click a tile to ping it');
    const map = (await host.locator('[data-game-map]').boundingBox())!;
    await host.mouse.move(map.x + map.width * 0.5, map.y + map.height * 0.68);
    await shot(host, size, '51b-ping-armed');
    expect(await host.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const v = s.views![s.seat];
      return s.sendPing(v.cities.find((city) => city.owner === v.me)!.pos);
    })).toBe(true);
    await expect(guest.getByTestId('ping-go')).toContainText(`Go to ${hostName}’s ping`);
    await guest.mouse.move(5, size.height / 2);
    await shot(guest, size, '51c-ping-from-teammate');

    // The connection chip's tooltip, as each side sees it.
    await host.locator('.topbar .net').hover();
    await host.waitForTimeout(500);
    await shot(host, size, '52-host-net-tip');
    await guest.locator('.topbar .net').hover();
    await guest.waitForTimeout(500);
    await shot(guest, size, '53-guest-net-tip');

    // The game menu.
    for (const [p, name] of [[host, '54-host-game-menu'], [guest, '55-guest-game-menu']] as const) {
      await p.getByRole('button', { name: 'Menu', exact: true }).click();
      await p.waitForTimeout(300);
      await shot(p, size, name);
      await p.keyboard.press('Escape');
      await p.waitForTimeout(300);
      if (await p.locator('#game-menu').isVisible()) {
        console.log(`[tour] ${name}: Escape left the game menu open`);
        await p.mouse.click(size.width / 2, size.height / 2 + 120);
      }
      await expect(p.locator('#game-menu')).toHaveCount(0);
    }

    // The seat list (Turn details) as each side sees it.
    for (const [p, name] of [[host, '55b-host-seats'], [guest, '55c-guest-seats']] as const) {
      const details = p.locator('details.sidebar-turn-more').first();
      if (!(await details.evaluate((d) => (d as HTMLDetailsElement).open))) await details.locator(':scope > summary').click();
      await p.mouse.move(size.width / 2, size.height - 4);
      await shot(p, size, name);
    }

    // The guest's computer restarts (the tab is gone; the device keeps its seat): the host is told, and
    // Ready asks before ending the turn without them. Then the guest takes the seat back from the game list.
    await guest.close();
    await expect(host.getByTestId('away-banner')).toContainText('Alice is not connected', { timeout: 30_000 });
    await host.mouse.move(size.width / 2, size.height - 4);
    await shot(host, size, '55d-host-guest-away');
    await host.locator('.seatbar').getByRole('button', { name: /^(Ready anyway|Ready\b)/ }).first().click();
    await expect(host.locator('dialog.end-turn-confirmation')).toContainText('Alice is not connected, so');
    await shot(host, size, '55e-host-ready-without-guest');
    await host.keyboard.press('Escape');
    guest = await guestContext.newPage();
    await multiplayer(guest);
    await guest.getByRole('button', { name: /^Join Game/ }).click({ timeout: 15_000 });
    const again = guest.locator('.online-room').filter({ hasText: listedName });
    await expect(again).toHaveCount(1, { timeout: 20_000 });
    await expect(again).toContainText('Your seat is here');
    await guest.mouse.move(5, 5);
    await shot(guest, size, '55f-guest-list-your-seat');
    // One click: the game list's Rejoin takes this device's seat straight back.
    await again.getByRole('button', { name: /^Rejoin/ }).click({ timeout: 15_000 });
    await expect(guest.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    await guest.waitForTimeout(800);
    await begin(guest);
    await dismissInterstitials(guest);
    await expect(host.getByTestId('away-banner')).toHaveCount(0);

    // The host is Ready, waiting on the guest.
    await chooseCapitalProduction(host);
    await endPlanning(host);
    await expect(host.getByRole('button', { name: /^Waiting for Alice/ })).toBeVisible();
    await host.mouse.move(size.width / 2, size.height - 4);
    await shot(host, size, '56-host-waiting-for-guest');
    await guest.mouse.move(size.width / 2, size.height - 4);
    await shot(guest, size, '57-guest-host-ready');

    // Save after both players advance, so resuming a fresh turn-one game cannot pass.
    await chooseCapitalProduction(guest);
    await endPlanning(guest);
    for (const p of [host, guest]) await expect(p.getByTestId('turn-number')).toHaveText('2', { timeout: 90_000 });
    await dismissInterstitials(host);
    await host.getByRole('button', { name: 'Menu', exact: true }).click();
    const download = host.waitForEvent('download');
    await host.getByRole('button', { name: 'Save to file…', exact: true }).click();
    const done = await download;
    expect(done.suggestedFilename()).toBe('legatum-turn-2.legatum');
    const savePath = testWithFailingRequests.info().outputPath('online-save.legatum');
    await done.saveAs(savePath);
    const raw = readFileSync(savePath);
    expect(raw[0]).toBe(0x1f);
    expect(raw[1]).toBe(0x8b);
    const saveJson = gunzipSync(raw).toString('utf8');
    const { turn: savedTurn } = JSON.parse(saveJson) as SaveFile;
    expect(savedTurn).toBe(2);

    // The host closes the tab: what the guest sees.
    await host.close();
    await guest.waitForTimeout(8000);
    await guest.mouse.move(size.width / 2, size.height - 4);
    await shot(guest, size, '58-guest-host-gone');

    // Keep the standalone file-hosting path covered separately from Continue.
    const host2Context = await browser.newContext({ baseURL, viewport: { width: size.width, height: size.height } });
    const host2 = await host2Context.newPage();
    await noHints(host2);
    // A save with several human players opened with Load Game: Multiplayer opens with Host this save as the primary.
    await host2.goto('/');
    const loadChooser = host2.waitForEvent('filechooser');
    await host2.getByRole('button', { name: /^Load Game/ }).click();
    await (await loadChooser).setFiles(savePath);
    await host2.waitForTimeout(1500);
    await host2.mouse.move(5, 5);
    await shot(host2, size, '59-load-multi-human-save');
    await multiplayer(host2);
    await host2.getByLabel('Your name', { exact: true }).fill(hostName);
    // A file that is not a save first: the refusal.
    const junkPath = testWithFailingRequests.info().outputPath('junk.json');
    writeFileSync(junkPath, '{"hello":1}');
    let chooser = host2.waitForEvent('filechooser');
    await host2.getByRole('button', { name: /^Host a saved game/ }).click();
    await (await chooser).setFiles(junkPath);
    await host2.waitForTimeout(800);
    await host2.mouse.move(5, 5);
    await shot(host2, size, '60-host-from-save-bad-file');
    chooser = host2.waitForEvent('filechooser');
    await host2.getByRole('button', { name: /^Host a saved game/ }).click();
    await (await chooser).setFiles(savePath);
    await expect(host2.getByTestId('turn-number')).toHaveText(String(savedTurn), { timeout: 90_000 });
    await host2.waitForTimeout(1500);
    await begin(host2);
    await dismissInterstitials(host2);
    await host2.mouse.move(size.width / 2, size.height - 4);
    await shot(host2, size, '61-host-from-save-turn');
    await host2.getByRole('button', { name: 'Menu', exact: true }).click();
    await host2.waitForTimeout(300);
    await shot(host2, size, '62-host-from-save-menu');
    await host2Context.close();

    const resumedContext = await browser.newContext({ baseURL, viewport: { width: size.width, height: size.height } });
    const resumedHost = await resumedContext.newPage();
    await noHints(resumedHost);
    await resumedHost.goto('/');
    // Let the app migrate the seeded legacy slot, then reload with only the IndexedDB copy.
    await resumedHost.evaluate((s) => localStorage.setItem('legatum.autosave.v1', s), saveJson);
    await resumedHost.reload();
    const continueSave = resumedHost.getByRole('button', { name: /^Continue/ });
    await expect(continueSave).toBeEnabled();
    await resumedHost.evaluate(() => localStorage.removeItem('legatum.autosave.v1'));
    await resumedHost.reload();
    await expect(continueSave).toContainText(`Turn ${savedTurn}`);
    await shot(resumedHost, size, '59b-continue-multi-human-save');
    let openedFileChooser = false;
    resumedHost.on('filechooser', () => { openedFileChooser = true; });
    await continueSave.click();
    const hostSave = resumedHost.getByRole('button', { name: /^Host this save/ });
    await expect(hostSave).toBeVisible();
    await resumedHost.mouse.move(5, 5);
    await shot(resumedHost, size, '59c-continue-multi-human-to-host');
    const resumedRoom = resumedHost.waitForResponse((r) => r.url().endsWith('/rooms') && r.request().method() === 'POST');
    await hostSave.click();
    const { name: resumedName } = (await (await resumedRoom).json()) as { name: string };
    await expect(resumedHost.getByTestId('turn-number')).toHaveText(String(savedTurn), { timeout: 90_000 });
    expect(openedFileChooser).toBe(false);
    await dismissInterstitials(resumedHost);

    const guest2Context = await browser.newContext({ baseURL, viewport: { width: size.width, height: size.height } });
    const guest2 = await guest2Context.newPage();
    await noHints(guest2);
    await multiplayer(guest2);
    await guest2.getByRole('button', { name: /^Join Game/ }).click();
    const row2 = guest2.locator('.online-room').filter({ hasText: resumedName });
    await expect(row2).toBeVisible({ timeout: 20_000 });
    await guest2.mouse.move(5, 5);
    await shot(guest2, size, '63-guest-list-resumed');
    await row2.getByRole('button', { name: /^Join/ }).click();
    const rejoin = guest2.getByRole('button', { name: /Play as Alice/ });
    await expect(rejoin).toBeEnabled();
    await guest2.mouse.move(5, 5);
    await shot(guest2, size, '64-guest-resumed-arrived');
    await rejoin.click();
    await expect(guest2.getByTestId('turn-number')).toHaveText(String(savedTurn), { timeout: 60_000 });
    const guestSeat = guest2.getByTestId('online-seat-1');
    await expect(guestSeat).toContainText('You');
    await expect(guestSeat).toContainText('Alice');
    await expect(resumedHost.getByTestId('online-seat-1')).toContainText('online');
    await expect(resumedHost.getByTestId('turn-number')).toHaveText(String(savedTurn));
    await guest2.waitForTimeout(1500);
    await begin(guest2);
    await dismissInterstitials(guest2);
    await guest2.mouse.move(size.width / 2, size.height - 4);
    await shot(guest2, size, '65-guest-resumed-seated');
    await resumedHost.mouse.move(size.width / 2, size.height - 4);
    await shot(resumedHost, size, '66-host-resumed-guest-back');
    await guest2Context.close();
    await resumedContext.close();
    await guestContext.close();
  });
});
