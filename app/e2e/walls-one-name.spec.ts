// One build, one name (#2152) and the tile card's Walls row (#2148), on the user's turn-203 save (Swiss seat): the Swiss
// Walls upgrade reads "Upgrade Alpine Redoubt" on the phone strip card, the tray's now row, the build detail and the
// desktop status line, never "Upgrade Walls" beside it; the tile card names the owner's Walls and stays on one line.
import type { Page } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { test, expect } from './fixtures';
import type { GameWindow } from './tour/helpers';

const save = () => gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-race-panel-t203.current.legatum.gz', import.meta.url)))).toString('utf8');
const shots = path.resolve('../.progress/ui/walls-one-name');

async function open(page: Page, mobile: boolean) {
  await page.addInitScript((save) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, save());
  await page.goto(`/?client=wasm${mobile ? '&mobile=1' : ''}`);
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('203', { timeout: 90_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await mkdir(shots, { recursive: true });
}

/** Bern: Upgrade Walls waits at the head of its plan, so it is the tray's now row and a "Queued" strip card at once. */
const bern = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
  const city = v.cities.find((c) => c.owner === v.me && c.name === 'Bern');
  return city ? { id: city.id, producing: city.detail?.producing?.kind === 'Building' && city.detail.producing.building === 'UpgradeWalls' } : null;
});

const select = (page: Page, id: number) => page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), id);

/** Make Upgrade Walls the city's build this turn, so the desktop panel says where its progress starts. */
const buildUpgrade = (page: Page, id: number) => page.evaluate((id) => {
  const s = (window as unknown as GameWindow).legatum.getState();
  s.editOrders((orders) => [...orders.filter((o) => !(o.type === 'SetProduction' && o.city === id)), { type: 'SetProduction', city: id, item: { kind: 'Building', building: 'UpgradeWalls' } }]);
}, id);

for (const size of [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const) {
  test.describe(`phone ${size.width}x${size.height}`, () => {
    test.use({ viewport: size, hasTouch: true, isMobile: true });

    test('the Swiss Walls upgrade has one name on the strip card, the now row and the detail', async ({ page }) => {
      await open(page, true);
      const city = await bern(page);
      expect(city, 'Bern, the Swiss city queueing a Walls upgrade').not.toBeNull();
      await select(page, city!.id);
      const tray = page.getByTestId('city-tray');
      await expect(tray).toBeVisible();
      await expect(tray).not.toContainText('Upgrade Walls');
      const card = page.locator('[data-testid="build-card"][data-item*="UpgradeWalls"]');
      await expect(page.getByTestId('city-now')).toContainText('Upgrade Alpine Redoubt');
      // Whole at 320 px too: neither the name nor its waiting line ends in an ellipsis.
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(300);
      for (const line of await page.locator('[data-testid="city-now"] .m-now-name > *').all())
        expect(await line.evaluate((el) => {
          // The text's own width, unrounded (scrollWidth rounds a fraction of a pixel away, and the ellipsis shows).
          const range = document.createRange(); range.selectNodeContents(el);
          return range.getBoundingClientRect().width <= el.getBoundingClientRect().width;
        }), await line.textContent() ?? '').toBe(true);
      // The waiting first build is the now row only, like a build in progress: no "Queued" strip card repeats it.
      await expect(card).toHaveCount(0);
      await page.screenshot({ path: `${shots}/tray-${size.width}.png` });
      // Two upgrades in the plan (#2176): the second has no strip card, so the now row's second line names it whole or
      // counts it ("1 more queued"); never "then Upgrade Alpine Red…".
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().editOrders((orders) => [
        ...orders.filter((o) => !((o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === id)),
        { type: 'SetProductionQueue', city: id, queue: [{ kind: 'Building', building: 'UpgradeWalls' }, { kind: 'Building', building: 'UpgradeWalls' }] },
      ]), city!.id);
      const nextLine = page.getByTestId('city-now-next');
      await expect(nextLine).toContainText(/then Upgrade Alpine Redoubt$|1 more queued$/);
      await page.waitForTimeout(100);
      expect(await nextLine.evaluate((el) => {
        const range = document.createRange(); range.selectNodeContents(el);
        return range.getBoundingClientRect().width <= el.getBoundingClientRect().width;
      }), await nextLine.textContent() ?? '').toBe(true);
      await expect(card).toHaveCount(0);
      await page.screenshot({ path: `${shots}/tray-two-upgrades-${size.width}.png` });
      // Queued behind a Forge, the upgrade has its strip card, under the same name, whole in two lines.
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().editOrders((orders) => [
        ...orders.filter((o) => !((o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === id)),
        { type: 'SetProductionQueue', city: id, queue: [{ kind: 'Building', building: 'Forge' }, { kind: 'Building', building: 'UpgradeWalls' }] },
      ]), city!.id);
      await expect(card.locator('b')).toHaveText('Upgrade Alpine Redoubt');
      expect(await card.locator('b').evaluate((el) => el.scrollHeight <= el.clientHeight + 1)).toBe(true);
      await expect(tray).not.toContainText('Upgrade Walls');
      // The upgrade is on its Queued card, so the now row's second line doesn't name it again (#2176).
      await expect(page.getByTestId('city-now-next')).not.toContainText('Alpine Redoubt');
      await card.scrollIntoViewIfNeeded();
      await page.screenshot({ path: `${shots}/tray-queued-${size.width}.png` });
      await card.first().click();
      const detail = page.locator('.m-build');
      await expect(detail.first()).toBeVisible();
      await expect(detail.first()).toContainText('Upgrade Alpine Redoubt');
      await expect(detail.first()).not.toContainText('Upgrade Walls');
      // The title is whole at 320 px: it wraps rather than cut "Upgrade Alpine Red…" (#2176), at 12 px or more.
      const title = detail.first().locator('.m-th h2');
      expect(await title.evaluate((el) => el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1 && parseFloat(getComputedStyle(el).fontSize) >= 12)).toBe(true);
      // The note names the bar the Swiss way too: "+10% Alpine Redoubt health".
      await expect(page.getByTestId('build-effect')).toContainText('Alpine Redoubt health');
      await page.screenshot({ path: `${shots}/detail-${size.width}.png` });
      // The city page's defence row names the bar the same way (#2176).
      await page.getByTestId('build-detail-back').click();
      await page.getByTestId('city-tray-page').click();
      await expect(page.getByTestId('city-defence-line')).toContainText(/^Alpine Redoubt \d+ · Health \d+/);
      await page.getByTestId('city-defence-line').scrollIntoViewIfNeeded();
      await page.screenshot({ path: `${shots}/page-defence-${size.width}.png` });
    });
  });
}

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }] as const) {
  test.describe(`desktop ${size.width}x${size.height}`, () => {
    test.use({ viewport: size });

    test('the city panel names the Swiss upgrade once, and the tile card names the Alpine Redoubt', async ({ page }) => {
      await open(page, false);
      const city = await bern(page);
      expect(city).not.toBeNull();
      await select(page, city!.id);
      // Switching to the upgrade makes the panel say where its progress starts ("Upgrade Alpine Redoubt starts at 164/240").
      if (!city!.producing) await buildUpgrade(page, city!.id);
      const panel = page.locator('.city-panel');
      await expect(panel).toContainText('Upgrade Alpine Redoubt');
      await expect(panel).not.toContainText('Upgrade Walls');
      await expect(panel).toContainText(/Upgrade Alpine Redoubt (starts|resumes) at \d+\/\d+/);
      // The stat row labels the bar with the Swiss name, as the tile card does (#2176).
      await expect(page.getByTestId('city-walls-label')).toHaveText('Alpine Redoubt');
      await page.screenshot({ path: `${shots}/panel-${size.width}.png` });
      // The tile card names the owner's own Walls (#2148), on one line.
      const at = await page.evaluate((id) => {
        const w = window as unknown as GameWindow, s = w.legatum.getState(), v = s.views![s.seat];
        return w.legatumMap.toScreen(v.cities.find((c) => c.id === id)!.pos);
      }, city!.id);
      await page.mouse.move(at.x, at.y);
      const walls = page.getByTestId('tile-walls');
      await expect(walls).toHaveText(/^Alpine Redoubt [IVX]+ · \d+ of \d+/);
      expect(await walls.evaluate((el) => el.getBoundingClientRect().height < parseFloat(getComputedStyle(el).lineHeight) * 1.5 + 4)).toBe(true);
      await page.screenshot({ path: `${shots}/tile-${size.width}.png` });
    });
  });
}
