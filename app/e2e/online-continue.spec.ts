import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { listedGameName } from './listedName';
import { setMapSeed } from './mapSeed';

// "One more turn" in an online game: the host continues a game a guest won, and the guest's browser resumes play
// by itself. Host and guest are two browser contexts joined through the real relay under wrangler dev. The won game
// is made by marking the host tab's kept save as won and reloading that tab, which resumes the room from that save.
const SHOTS = process.env.LEGATUM_SHOTS;
const snap = async (page: Page, name: string) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };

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

for (const [w, h] of [[1000, 600], [1440, 900]]) test(`the online host continues a game the guest won, and the guest resumes at ${w}x${h}`, async ({ page: host, guestPage: guest, relay: _relay }) => {
  test.setTimeout(180_000);
  for (const p of [host, guest]) {
    await p.setViewportSize({ width: w, height: h });
    // The outcome films stream from the cinematics host; this check is about the buttons.
    await p.emulateMedia({ reducedMotion: 'reduce' });
  }
  await startOnline(host, guest);

  // The guest's empire wins: mark the host tab's kept save as won, then reload the host tab. The guest steps away
  // meanwhile (a guest polling a host that is reloading logs the relay's 503).
  await guest.goto('about:blank');
  await host.evaluate(() => {
    const save = JSON.parse(sessionStorage.getItem('legatum.online.save')!);
    delete save.archive;
    save.finished = true;
    save.winner = save.players[1].team;
    sessionStorage.setItem('legatum.online.save', JSON.stringify(save));
  });
  await host.reload();
  // A reloaded host's seats are locked: the host reclaims its own and sees the outcome, with One more turn.
  await host.getByRole('button', { name: 'Reclaim my seat', exact: true }).click();
  const hostOutcome = host.getByRole('dialog');
  await expect(hostOutcome.getByRole('heading', { name: 'Defeat' })).toBeVisible({ timeout: 20_000 });
  await expect(hostOutcome.getByRole('button', { name: 'One more turn', exact: true })).toBeVisible();
  await snap(host, `${w}x${h}-continue-01-host-outcome`);

  // The host opens the guest's seat from the map, and the guest takes it again: a guest's outcome has no
  // One more turn (only the host continues the game).
  await hostOutcome.getByRole('button', { name: 'View the map', exact: true }).click();
  host.once('dialog', (d) => void d.accept());
  await host.getByTestId('online-seat-1').getByRole('button', { name: 'Open seat', exact: true }).click();
  await guest.goto('/?client=wasm');
  // Its old seat credential died with the reload: it takes the opened seat afresh.
  const seat = guest.locator('.join-seat').filter({ hasText: 'Alice' });
  await expect(seat).toBeVisible({ timeout: 20_000 });
  await guest.evaluate(() => sessionStorage.removeItem('legatum.lan.seat'));
  await seat.click();
  const guestOutcome = guest.getByRole('dialog');
  await expect(guestOutcome.getByRole('heading', { name: 'Victory' })).toBeVisible({ timeout: 20_000 });
  await expect(guestOutcome.getByRole('button', { name: 'One more turn', exact: true })).toHaveCount(0);
  await snap(guest, `${w}x${h}-continue-02-guest-outcome`);

  // The host continues from the game report; the guest's outcome closes by itself and both play turn 2.
  await host.getByRole('button', { name: /Game over/ }).click();
  await host.getByRole('dialog').getByRole('button', { name: 'One more turn', exact: true }).click();
  await expect(host.getByRole('dialog')).toHaveCount(0);
  await expect(guestOutcome).toHaveCount(0, { timeout: 20_000 });
  await snap(host, `${w}x${h}-continue-03-host-playing`);
  await snap(guest, `${w}x${h}-continue-03-guest-playing`);
  for (const page of [host, guest]) {
    await expect(page.getByTestId('turn-number')).toHaveText('1');
    await page.locator('.seatbar').getByRole('button', { name: /^(Ready anyway|End turn|Ready\b)/ }).click();
    await page.getByRole('dialog', { name: 'End turn with decisions pending?' }).getByRole('button', { name: 'End turn anyway', exact: true }).click();
  }
  for (const page of [host, guest]) await expect(page.getByTestId('turn-number')).toHaveText('2', { timeout: 60_000 });
  await snap(guest, `${w}x${h}-continue-04-guest-turn-2`);
});
