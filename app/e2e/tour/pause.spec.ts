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

    // The phone shell carries the same banner and menu row.
    for (const phone of [{ width: 390, height: 664 }, { width: 320, height: 568 }]) {
      await guest.setViewportSize(phone);
      await expect(guest.getByTestId('paused-banner').getByRole('button', { name: 'Resume' })).toBeInViewport({ ratio: 1 });
      await guest.waitForTimeout(400);
      await guest.screenshot({ path: `test-results/pause-phone-${phone.width}-${size.name}.png` });
      // An open unit tray takes the turn medallion's place.
      await guest.evaluate(() => (window as unknown as { legatum: { setState(s: object): void } }).legatum.setState({ selection: null }));
      await expect(guest.locator('.m-turn [role="timer"]')).toHaveText('Paused');
      // Play goes on, so who is away and the supply coins stay clear of the banner. Staged in the store, render only.
      await guest.evaluate(() => {
        type Seat = { seat: number }; type View = { supply: unknown };
        const store = (window as unknown as { legatum: { getState(): { net: { seats: Seat[] }; views: View[] }; setState(s: object): void } }).legatum;
        const { net, views } = store.getState();
        (window as unknown as { before: object }).before = { net, views };
        const coin = (resource: string) => ({ resource, revealed: true, revealed_by: 'IronWorking', supplied: { total: 2, parts: [['Deposit', 2]] }, used: { total: 1, parts: [['Spearman', 1]] }, idle: [], held: [], spare: 1 });
        store.setState({
          net: { ...net, seats: net.seats.map((x) => x.seat === 0 ? { ...x, connected: false, reserved: true, stand_in: true } : x) },
          views: [{ ...views[0], supply: ['Horses', 'Iron', 'Coal', 'Oil'].map(coin) }],
        });
      });
      const banner = (await guest.getByTestId('paused-banner').boundingBox())!;
      for (const mark of [guest.getByTestId('away-plaque'), guest.locator('.m-coins')]) {
        await expect(mark).toBeVisible();
        expect((await mark.boundingBox())!.y).toBeGreaterThanOrEqual(banner.y + banner.height);
      }
      await guest.screenshot({ path: `test-results/pause-phone-away-${phone.width}-${size.name}.png` });
      await guest.evaluate(() => {
        const w = window as unknown as { before: object; legatum: { setState(s: object): void } };
        w.legatum.setState(w.before);
      });
      // A long name leaves Resume beside the words, so the banner costs the map one row less (#3457).
      await guest.evaluate(() => {
        const store = (window as unknown as { legatum: { getState(): { net: object }; setState(s: object): void } }).legatum;
        const { net } = store.getState();
        (window as unknown as { before: object }).before = { net };
        store.setState({ net: { ...net, pausedBy: 'W'.repeat(24) } });
      });
      const paused = guest.getByTestId('paused-banner');
      const why = (await paused.locator('.closed-why').boundingBox())!, resume = (await paused.getByRole('button', { name: 'Resume' }).boundingBox())!;
      expect(resume.x, 'Resume is beside the words').toBeGreaterThanOrEqual(why.x + why.width);
      expect(await paused.locator('.closed-why').evaluate((el) => el.scrollWidth - el.clientWidth), 'the name breaks').toBeLessThanOrEqual(1);
      await guest.screenshot({ path: `test-results/pause-phone-long-name-${phone.width}-${size.name}.png` });
      await guest.evaluate(() => {
        const w = window as unknown as { before: object; legatum: { setState(s: object): void } };
        w.legatum.setState(w.before);
      });
      await guest.locator('.m-turn').click();
      await expect(guest.getByText(/Paused with (9|10):\d\d left/)).toBeVisible();
      await guest.waitForTimeout(400);
      await guest.screenshot({ path: `test-results/pause-phone-turn-${phone.width}-${size.name}.png` });
      await guest.keyboard.press('Escape');
      await guest.getByTestId('menu-medallion').click();
      await expect(guest.getByTestId('menu-pause')).toContainText('Resume the game');
      await guest.waitForTimeout(400);
      await guest.screenshot({ path: `test-results/pause-phone-menu-${phone.width}-${size.name}.png` });
      await guest.getByRole('button', { name: 'Close menu' }).click();
    }
    await guest.getByTestId('paused-banner').getByRole('button', { name: 'Resume' }).click();
    await expect(host.getByTestId('paused-banner')).toHaveCount(0);
    await expect(host.getByTestId('turn-number')).toHaveText('2', { timeout: 45_000 });
  } finally { await guestContext.close(); }
});
