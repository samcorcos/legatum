import { testWithFailingRequests as test, expect } from '../fixtures';
import { startOnline } from '../startOnline';
import { SIZES, shot } from './helpers';

// One player pauses from the menu, both read who did, nobody's Ready ends the turn, and the other player resumes.
for (const size of SIZES) test(`pause an online game ${size.name}`, async ({ page: host, browser, baseURL, relay }) => {
  test.setTimeout(150_000);
  expect(relay).toBeTruthy();
  await host.setViewportSize(size);
  const guestContext = await browser.newContext({ baseURL, viewport: size });
  const guest = await guestContext.newPage();
  try {
    for (const p of [host, guest]) await p.addInitScript(() => {
      localStorage.setItem('legatum.intro.v1', 'off');
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    });
    // The guest plays in the opt-in desktop frame, so both frames are covered.
    await guest.addInitScript(() => localStorage.setItem('legatum.desk-shell', '1'));
    await startOnline(host, guest, '600');
    await host.getByRole('button', { name: 'Menu', exact: true }).click();
    await shot(host, size, '01-pause-menu');
    await host.getByRole('button', { name: 'Pause the game' }).click();
    await expect(host.getByTestId('paused-banner')).toContainText('Ada paused the game.');
    await expect(guest.getByTestId('paused-banner')).toContainText('Ada paused the game.');
    await shot(host, size, '02-paused-host');
    const block = guest.getByTestId('desk-turn-block');
    await expect(block.getByRole('timer')).toHaveText('Paused');
    // The date stays on one line: a second line clips the label above it.
    expect(await block.locator('b').evaluate((e) => e.scrollHeight - e.clientHeight)).toBeLessThanOrEqual(1);
    await shot(guest, size, '03-paused-guest');

    // The clock says it is stopped, and the turn button names the pause rather than the player who isn't Ready.
    await expect(host.getByText(/^Paused with (9|10):\d\d left$/)).toBeVisible();
    await host.evaluate(() => (window as unknown as { legatum: { getState(): { client: { setReady(r: boolean): boolean } } } }).legatum.getState().client.setReady(true));
    await expect(host.getByText('Game paused', { exact: true })).toBeVisible();

    // Everyone Ready does not end the turn while it is paused.
    type W = { legatum: { getState(): { client: { setReady(r: boolean): boolean }; net: { seats: { connected: boolean; ready: boolean }[] } } } };
    for (const p of [host, guest]) await p.evaluate(() => (window as unknown as W).legatum.getState().client.setReady(true));
    for (const p of [host, guest]) await expect.poll(() => p.evaluate(() => (window as unknown as W).legatum.getState().net.seats.filter((x) => x.connected).map((x) => x.ready))).toEqual([true, true]);
    await expect(host.getByText('Game paused', { exact: true })).toBeVisible();
    await shot(host, size, '04-paused-all-ready');
    await expect(host.getByTestId('turn-number')).toHaveText('1');
    await guest.getByTestId('paused-banner').getByRole('button', { name: 'Resume' }).click();
    await expect(host.getByTestId('paused-banner')).toHaveCount(0);
    await expect(host.getByTestId('turn-number')).toHaveText('2', { timeout: 45_000 });
  } finally { await guestContext.close(); }
});
