// Mission trees (#3430) at the four window sizes: the whole tree is there, a mission is begun in a city chosen on the
// map, a rival's tree is read only, and the turn can still end. No mission's name is written here: the engine owns them.
import type { Page } from '@playwright/test';
import type { Order } from '../src/types';
import { expect, test } from './fixtures';
import { openMissionGame, TOTALS } from './missionSave';

const orders = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as { legatum: { getState(): { orders: Order[][]; seat: number } } }).legatum.getState();
  return (s.orders[s.seat] ?? []).filter((o) => o.type === 'PursueMission');
});
const sideways = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
/** Nothing in the tree is cut off: every name shows whole, and no node leaves the window. */
const cut = (page: Page) => page.locator('.ms-node').evaluateAll((nodes) => nodes.filter((n) => {
  const r = n.getBoundingClientRect(), b = n.querySelector('b')!;
  return r.left < 0 || r.right > innerWidth || b.scrollWidth > b.clientWidth + 1;
}).map((n) => n.textContent));

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`desktop ${size.width}x${size.height}`, () => {
  test.use({ viewport: size });
  test('plan on the tree, begin in a city, read a rival’s tree', async ({ page }) => {
    await openMissionGame(page);
    await page.getByTestId('open-missions').click();
    await expect(page.locator('.ms-node')).toHaveCount(12);
    expect(await cut(page)).toEqual([]);
    // The whole tree fits without scrolling.
    expect(await page.locator('.ms-scroll').evaluate((e) => e.scrollHeight - e.clientHeight)).toBeLessThanOrEqual(1);
    // Under way: stopping asks first and gives no order by itself.
    await page.getByTestId('mission-2-2').click();
    await page.getByTestId('mission-stop').click();
    await expect(page.getByTestId('mission-stop-sure')).toBeVisible();
    expect(await orders(page)).toEqual([]);
    // Open: choose its city over the map.
    await page.getByTestId('mission-3-1').click();
    await page.getByTestId('mission-choose').click();
    await expect(page.getByTestId('mission-picker')).toBeVisible();
    await page.getByTestId('mission-begin').click();
    expect(await orders(page)).toMatchObject([{ chapter: 3, route: 1 }]);
    await expect(page.getByTestId('side-mission-3-1')).toBeVisible();
    // The order can be taken back from the page.
    await page.getByTestId('side-mission-3-1').click();
    await page.getByTestId('mission-queued').getByRole('button').click();
    expect(await orders(page)).toEqual([]);
    // A rival's tree has no button to act with.
    await page.getByTestId('mission-owner-2').click();
    await expect(page.getByTestId('mission-1-2')).toBeVisible();
    await expect(page.getByTestId('mission-choose')).toHaveCount(0);
    await page.getByTestId('missions-tab-ledger').click();
    await expect(page.getByRole('heading', { name: 'Score ledger' })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.locator('.seatbar .cta')).toBeEnabled();
  });
});

for (const size of [{ width: 390, height: 844 }, { width: 320, height: 568 }]) test.describe(`phone ${size.width}x${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true });
  test('from This turn to the tree, a card and its city', async ({ page }) => {
    await openMissionGame(page, { phone: true });
    await page.locator('.m-turn').tap();
    await page.getByTestId('turn-missions').tap();
    await expect(page.locator('.ms-node')).toHaveCount(12);
    expect(await cut(page)).toEqual([]);
    expect(await sideways(page)).toBeLessThanOrEqual(0);
    // Every rival's tree can be reached, whatever the number of empires met.
    const owners = await page.locator('[data-testid^="mission-owner-"]').evaluateAll((all) => all.map((o) => o.getBoundingClientRect().right));
    expect(owners.length).toBeGreaterThan(5);
    expect(Math.max(...owners)).toBeLessThanOrEqual(size.width);
    await page.getByTestId('mission-3-1').tap();
    const go = page.getByTestId('mission-choose');
    expect((await go.boundingBox())!.height).toBeGreaterThanOrEqual(44);
    await go.tap();
    // The tray leaves the map in view above it, and its button is reached without scrolling.
    const tray = (await page.getByTestId('mission-picker').boundingBox())!;
    expect(tray.y).toBeGreaterThan(size.height * 0.35);
    await page.getByTestId('mission-begin').tap();
    expect(await orders(page)).toMatchObject([{ chapter: 3, route: 1 }]);
    await expect(page.locator('.m-turn')).toBeVisible();
  });
});

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }, { width: 390, height: 844 }, { width: 320, height: 568 }]) test.describe(`totals ${size.width}x${size.height}`, () => {
  const phone = size.width < 700;
  test.use({ viewport: size, hasTouch: phone, isMobile: phone });
  test('a mission under way names the Gold and the population to reach', async ({ page }) => {
    await openMissionGame(page, { phone, faction: 'Germany', missions: TOTALS });
    if (phone) { await page.locator('.m-turn').tap(); await page.getByTestId('turn-missions').tap(); } else await page.getByTestId('open-missions').click();
    const deeds = page.locator('.ms-deeds');
    await page.getByTestId('mission-1-2').click();
    await expect(deeds).toContainText('Have 100,150 Gold in your treasury');
    await expect(deeds).toContainText('/100,150');
    expect(await sideways(page)).toBeLessThanOrEqual(0);
    await deeds.scrollIntoViewIfNeeded();
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/gold-${size.width}.png` });
    if (phone) await page.keyboard.press('Escape');
    await page.getByTestId('mission-3-1').click();
    await expect(deeds).toContainText('Grow the city to 94 population');
    await expect(deeds.locator('li').first()).toContainText(/\d+\/\d+$/);
    await deeds.scrollIntoViewIfNeeded();
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/grow-${size.width}.png` });
  });
});
