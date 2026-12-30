import { newestAutosave } from './autosave';
import { revealSidebar } from './sidebarAssertions';
import { dismissInterstitials, endPlanning } from './turnActions';
import { chooseCapitalProduction } from './opening';
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { listedGameName } from './listedName';
import { setMapSeed } from './mapSeed';

test.describe.configure({ mode: 'parallel' });

async function configureLobby(page: Page, seed: string) {
  const small = page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ });
  await small.click();
  await expect(small).toBeChecked();
  // Choosing Small trims to four empires, which keeps the real AI/WASM turns quick.
  const hard = page.getByRole('radiogroup', { name: 'AI level', exact: true }).getByRole('radio', { name: /^Hard Ruthless/ });
  await hard.click();
  await expect(hard).toBeChecked();
  await expect(page.getByRole('combobox', { name: /^Seat \d+ AI level$/ })).toHaveCount(0);
  await setMapSeed(page, seed);
}

async function expectTurn(page: Page, turn: number) {
  const counter = page.getByTestId('turn-number');
  await expect(counter).toBeVisible();
  await expect(counter).toHaveText(String(turn));
}

/** `people` keeps an opening a test was written for: where you start, and so what you find first, depends on the people. */
async function startSolo(page: Page, seed: string, people?: string) {
  await page.goto('/?client=wasm');
  await expect(page.getByRole('heading', { name: 'Legatum', exact: true })).toBeVisible();
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await expect(page.getByRole('heading', { name: 'Single Player', exact: true })).toBeVisible();
  await configureLobby(page, seed);
  if (people) {
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    await page.locator('dialog[data-testid="faction-stage"][open]').getByRole('option', { name: new RegExp(people) }).click();
    await page.keyboard.press('Escape');
  }
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expectTurn(page, 1);
}

async function endTurn(page: Page, nextTurn: number) {
  // This is the UI's explicit way to leave optional unit/research choices idle.
  await dismissInterstitials(page);
  await endPlanning(page);
  await expectTurn(page, nextTurn);
  await dismissInterstitials(page);
}

/** Celebrations hold the report until they end; a player's Escape skips them, as here. */
async function skipCelebrations(page: Page) {
  if (await page.locator('.moment-card, [data-celebrate-delta]').count()) await page.keyboard.press('Escape');
}

function turnReport(page: Page) {
  return page.getByRole('complementary').filter({ has: page.getByRole('heading', { name: 'Turn report', exact: true }) });
}

async function autosave(page: Page): Promise<{ client: string; turn: number; game: string; savedAt: string }> {
  // Read the actual persisted artifact; never seed or drive the game via its store.
  return (await newestAutosave(page))!;
}

// Longest test first so parallel workers overlap it with shorter specs instead of stranding one worker.
test('Research: an ordered queue advances through saved turns', async ({ page }, testInfo) => {
  test.setTimeout(120_000);
  // Use the ordinary six-turn opening below. A wonder granting 50 Science would skip the queue's first saved turn: Athens finds one on turn 2 from this seed.
  await startSolo(page, '424242', 'Switzerland');
  await chooseCapitalProduction(page);
  await endTurn(page, 2);
  if (await page.getByRole('button', { name: 'Close report', exact: true }).isVisible()) await page.getByRole('button', { name: 'Close report', exact: true }).click();
  await page.locator('.topbar .research-chip').click();
  const dialog = page.getByRole('dialog', { name: 'Research', exact: true });
  await dialog.locator('.tree-node[data-tech="BronzeWorking"]').click();
  await dialog.locator('.tree-node[data-tech="Writing"]').click({ modifiers: ['Shift'] });
  await expect(dialog.locator('.tree-node[data-tech="BronzeWorking"] [role="progressbar"]')).toBeVisible();
  await expect(dialog.locator('.tree-node[data-tech="Writing"] [data-testid="tree-order-badge"]')).toHaveText('2');
  await dialog.locator('.tree-plan summary').click();
  await expect(dialog.locator('.tree-plan')).toContainText('Writing');
  // A third tech queued via the card's + button, then dropped again from its card.
  await dialog.locator('.tree-node[data-tech="Irrigation"]').hover();
  await dialog.locator('[data-tech-add="Irrigation"]').click();
  await expect(dialog.locator('.tree-node[data-tech="Irrigation"] [data-testid="tree-order-badge"]')).toHaveText('3');
  await dialog.getByRole('button', { name: 'Remove Irrigation from the queue' }).click();
  await expect(dialog.getByTestId('tree-order-badge')).toHaveCount(2);
  // The population-1 capital already produces +2 Science, so the queue has a finite ETA.
  await expect(dialog.locator('.tree-node[data-tech="Writing"] .tn-meta')).toContainText(/Done turn \d+/);
  await page.screenshot({ path: testInfo.outputPath('research-queue.png') });
  await dialog.getByRole('button', { name: 'Close research', exact: true }).click();
  await expect(page.locator('.research-slot')).toContainText('Writing');
  await endTurn(page, 3);
  await expect.poll(async () => JSON.parse((await autosave(page)).game).players[0].research_queue).toEqual(['BronzeWorking', 'Writing']);
  await page.reload();
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expectTurn(page, 3);
  let turn = 3;
  while (turn < 45 && JSON.parse((await autosave(page)).game).players[0].researching !== 'Writing') {
    await endTurn(page, ++turn);
    await expect.poll(async () => (await autosave(page)).turn).toBe(turn);
  }
  expect(JSON.parse((await autosave(page)).game).players[0].researching).toBe('Writing');
  await page.locator('.topbar .research-chip').click();
  await expect(dialog.locator('.tree-node.known[data-tech="BronzeWorking"]')).toBeVisible();
  await expect(dialog.locator('.tree-node[data-tech="Writing"] [role="progressbar"]')).toBeVisible();
  await expect(dialog.locator('.tree-node[data-tech="Writing"]')).toHaveAttribute('data-state', 'researching');
  await expect(dialog.getByTestId('tree-order-badge')).toHaveCount(1);
  await dialog.getByRole('button', { name: 'Close research', exact: true }).click();
  while (turn < 65 && JSON.parse((await autosave(page)).game).players[0].researching !== null) {
    await endTurn(page, ++turn);
    await expect.poll(async () => (await autosave(page)).turn).toBe(turn);
  }
  await skipCelebrations(page);
  await expect(turnReport(page)).toContainText('Research queue finished: choose next');
  expect(JSON.parse((await autosave(page)).game).players[0].research_queue).toEqual([]);
});

test('Single Player: choose capital production and play six turns with VP visible', async ({ page }) => {
  test.setTimeout(90_000);
  await startSolo(page, '424242', 'Switzerland');
  const first = await chooseCapitalProduction(page);
  await revealSidebar(page, 'turn-more');
  await expect(page.getByRole('button', { name: /^Pending orders/ })).toContainText('1');
  await page.getByRole('button', { name: /^Pending orders/ }).click();
  await expect(page.getByText(new RegExp(`: 1\\. ${first}$`))).toBeVisible();
  await page.getByRole('button', { name: /^Pending orders/ }).click();
  await endTurn(page, 2);
  if (await page.getByRole('button', { name: 'Close report', exact: true }).isVisible()) await page.getByRole('button', { name: 'Close report', exact: true }).click();

  await page.getByRole('button', { name: /^Research/ }).click();
  await page.locator('.tree-node[data-tech="Irrigation"]').click();
  await expect(page.locator('.tree-node[data-tech="Irrigation"][data-state="researching"]')).toHaveCount(1);
  await page.getByRole('button', { name: 'Close research', exact: true }).click();
  const city = page.locator('.city-list-items button').first();
  await revealSidebar(page, 'turn-more');
  if (!await city.isVisible()) await page.locator('.city-list summary').click();
  await city.click();
  await expect(page.getByRole('button', { name: `Build ${first}`, exact: true })).toHaveAttribute('aria-pressed', 'true');

  const vp = page.getByRole('region', { name: 'Victory race', exact: true });
  for (let turn = 3; turn <= 7; turn++) {
    await endTurn(page, turn);
    await expect(vp).toBeVisible();
    await expect(vp.getByTestId('leader-ribbon-mine')).toBeVisible();
    await expect(vp.getByTestId('leader-ribbon-mine').getByRole('img', { name: /^\d+ of 10 VP$/ })).toBeVisible();
    if (turn === 3) await expect(page.getByRole('button', { name: `Build ${first}`, exact: true })).toHaveAttribute('aria-pressed', 'true');
  }
  await expect.poll(() => autosave(page)).toMatchObject({ client: 'wasm', turn: 7 });
});

test('Single Player: the turn-one capital build is reachable at 1000×600', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 600 });
  await startSolo(page, '424242');
  const build = page.locator('.city-panel .production-choice:not(.unavailable) .prod').first();
  await expect(build).toBeInViewport();
  await expect.poll(() => build.evaluate((button) => {
    const box = button.getBoundingClientRect();
    return button.contains(document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2));
  })).toBe(true);
  await chooseCapitalProduction(page);
  await revealSidebar(page, 'turn-more');
  await expect(page.getByRole('button', { name: /^Pending orders/ })).toContainText('1');
});

test('Autosave: reload and Continue restore the same turn and exact game state', async ({ page }) => {
  // This path runs in pull request CI, including the ordinary 2D-only build.
  const gpuRequests: string[] = [];
  page.on('request', request => {
    const path = new URL(request.url()).pathname;
    if (/\/(mapSurface|legatum_map)/.test(path)) gpuRequests.push(path);
  });
  await startSolo(page, '131313');
  await chooseCapitalProduction(page);
  await endTurn(page, 2);
  await endTurn(page, 3);
  // The app saves just after it draws the new turn: wait for that save before reading it.
  await expect.poll(async () => (await autosave(page)).turn).toBe(3);
  const before = await autosave(page);
  expect(before).toMatchObject({ client: 'wasm', turn: 3 });
  expect(before.game.length).toBeGreaterThan(0);

  await page.reload();
  const resume = page.getByRole('button', { name: /^Continue/ });
  await expect(resume).toBeEnabled();
  await expect(resume).toContainText('Turn 3');
  await resume.click();
  await expectTurn(page, before.turn);

  // Continue writes a fresh autosave after loading. Wait for that ownership
  // handoff, then compare engine JSON as a string to preserve its u64 values.
  await expect.poll(async () => (await autosave(page)).savedAt).not.toBe(before.savedAt);
  const resumed = await autosave(page);
  expect(resumed.game).toBe(before.game);
  expect(resumed.turn).toBe(before.turn);
  await endTurn(page, 4);
  await expect.poll(() => autosave(page)).toMatchObject({ client: 'wasm', turn: 4 });
  expect(gpuRequests).toEqual([]);
});

// Online co-op end to end: the host's tab runs the game (the WASM host) and reaches the guest's browser
// through the real relay under wrangler dev. No game server anywhere.
test('Online: host in one browser, a guest joins from the game list, both Ready reach turn 2', async ({ page: host, guestPage: guest, relay }) => {
  test.setTimeout(150_000);
  const tunnel: string[] = [];
  host.on('websocket', (ws) => tunnel.push(ws.url()));
  await host.goto('/');
  await host.getByRole('button', { name: /^Multiplayer/ }).click();
  await host.getByLabel('Your name', { exact: true }).fill('Ada');
  await host.getByRole('button', { name: /^Host Game/ }).click();
  await expect(host.getByRole('heading', { name: 'Game room', exact: true })).toBeVisible();
  // The host holds one tunnel to the relay, and plays its own seat inside the tab. The heading can show
  // before the socket opens (a cold relay under wrangler dev), so wait for it rather than read it once.
  await expect.poll(() => tunnel.filter((u) => u.startsWith(relay.replace(/^http/, 'ws'))))
    .toEqual([expect.stringMatching(/\/rooms\/[^/]+\/host\?key=/)]);
  await configureLobby(host, '20240926');
  // Host Game defaults every seat to its own team; ally Seat 2 onto Team 1 so the teammate ping test below exercises shared-team pings.
  await expect(host.getByLabel('Seat 2 team', { exact: true })).toHaveValue('1');
  await host.getByLabel('Seat 2 team', { exact: true }).selectOption('0');
  const start = host.getByRole('button', { name: /^Start game/ });
  // The room is open and synced, but the open online seat blocks the start.
  await expect(host.getByText('Waiting for every online seat to be taken and Ready.', { exact: true })).toBeVisible();
  await expect(start).toBeDisabled();

  await guest.goto('/');
  await guest.getByRole('button', { name: /^Multiplayer/ }).click();
  await guest.getByRole('button', { name: /^Join Game/ }).click();
  const row = guest.locator('.online-room').filter({ hasText: await listedGameName(host) });
  await expect(row).toHaveCount(1, { timeout: 20_000 });
  await row.getByRole('button', { name: /^Join/ }).click();
  await expect(guest.getByRole('heading', { name: 'Game room', exact: true })).toBeVisible();

  // The guest sees the host's settings and automatically takes the open Seat 2.
  await expect(guest.getByLabel('Map seed', { exact: true })).toHaveCount(0);
  await guest.getByLabel('Your name', { exact: true }).fill('Alice');
  await guest.getByRole('button', { name: /^Ready Lock/ }).click();
  await expect(guest.getByRole('button', { name: /^Ready/ })).toBeVisible();
  await expect(start).toBeEnabled();
  await start.click();
  await expectTurn(host, 1);
  await expectTurn(guest, 1);
  await expect(host.getByTestId('online-seat-1')).toContainText('Alice');
  await expect(host.getByTestId('online-seat-1')).toContainText('online');
  await expect(guest.getByTestId('online-seat-0')).toContainText('online');
  expect(await host.evaluate(() => {
    const s = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.getState();
    return s.views?.[s.seat]?.ai_alliances ?? false;
  })).toBe(false); // Teams set in the lobby are the only starting partnerships.
  expect(await guest.evaluate(() => {
    const s = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.getState();
    return s.views?.[s.seat]?.ai_alliances ?? false;
  })).toBe(false);

  // Team pings travel through the host to the other browser.
  expect(await host.evaluate(() => {
    const s = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.getState();
    const v = s.views![s.seat];
    return s.sendPing(v.cities.find((city) => city.owner === v.me)!.pos);
  })).toBe(true);
  await expect(guest.getByTestId('ping-go')).toContainText('Ada pinged');
  expect(await guest.evaluate(() => {
    const s = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.getState();
    const v = s.views![s.seat];
    return s.sendPing(v.cities.find((city) => city.owner === v.me)!.pos);
  })).toBe(true);
  await expect(host.getByTestId('ping-go')).toContainText('Alice pinged');

  await chooseCapitalProduction(host);
  await chooseCapitalProduction(guest);
  await endPlanning(host);
  await expect(host.getByRole('button', { name: /^Waiting for Alice/ })).toBeVisible();
  await expect(guest.getByTestId('online-seat-0')).toContainText('Ready');
  await expectTurn(host, 1);
  await expectTurn(guest, 1);
  await endPlanning(guest);
  await expectTurn(host, 2);
  await expectTurn(guest, 2);
  for (const page of [host, guest]) {
    await dismissInterstitials(page);
    await skipCelebrations(page);
    // Both team capitals remain visible; each page sees its own build in progress.
    await expect(page.locator('.city-list-items button')).toHaveCount(2);
    expect(await page.evaluate(() => {
      const s = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.getState();
      const v = s.views![s.seat];
      return v.cities.find((c) => c.owner === v.me)?.detail?.producing ?? null;
    })).toEqual(expect.any(Object));
    await expect(page.getByTestId('online-seat-0')).toContainText('Planning');
    await expect(page.getByTestId('online-seat-1')).toContainText('Planning');
    await expect(page.getByRole('region', { name: 'Victory race', exact: true })).toBeVisible();
  }
});
