// Mission trees (#3430) at the four window sizes: the whole tree is there, a mission is begun in a city chosen on the
// map, a rival's tree is read only, and the turn can still end. No mission's name is written here: the engine owns them.
import type { Page } from '@playwright/test';
import type { Order } from '../src/types';
import { expect, test } from './fixtures';
import { openMissionGame } from './missionSave';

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
    await expect(page.locator('.ms-node')).toHaveCount(16);
    expect(await cut(page)).toEqual([]);
    // The bar is one row: the mission under way by name, one button for those that can begin, and the finish.
    expect((await page.getByTestId('mission-todo').boundingBox())!.height).toBeLessThan(60);
    await expect(page.getByTestId('mission-todo').getByRole('button')).toHaveCount(3);
    await expect(page.getByTestId('mission-todo-ready')).toHaveText(/^\d missions can begin$/);
    // It opens on a mission you can begin, whole.
    await expect(page.getByTestId('mission-3-2')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.getByTestId('mission-3-2')).toBeInViewport({ ratio: 1 });
    // Under way: stopping is one labelled button, and can be taken back.
    await page.getByTestId('mission-2-2').click();
    await page.getByTestId('mission-stop').click();
    expect(await orders(page)).toMatchObject([{ chapter: 2, route: 2, city: null }]);
    await page.getByTestId('mission-cancel').click();
    expect(await orders(page)).toEqual([]);
    // Open: one click on a city over the map gives it the mission, and the sidebar shows it under way.
    await page.getByTestId('mission-3-2').click();
    await page.getByTestId('mission-choose').click();
    await expect(page.getByTestId('mission-picker')).toBeVisible();
    await page.locator('.ms-cities button[aria-disabled="false"]').first().click();
    expect(await orders(page)).toMatchObject([{ chapter: 3, route: 2 }]);
    await expect(page.getByTestId('mission-picker')).toHaveCount(0);
    await page.getByTestId('side-mission-3-2').click();
    await expect(page.getByTestId('mission-3-2')).toHaveAttribute('data-state', 'active');
    await page.getByTestId('mission-cancel').click();
    expect(await orders(page)).toEqual([]);
    // A rival's tree has no button to act with.
    await page.getByTestId('mission-owner-2').click();
    await expect(page.getByTestId('mission-2-1')).toBeVisible();
    await expect(page.getByTestId('mission-choose')).toHaveCount(0);
    await page.getByTestId('missions-tab-ledger').click();
    await expect(page.getByRole('heading', { name: 'Score ledger' })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.locator('.seatbar .cta')).toBeEnabled();
  });
});

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`Switzerland’s tree ${size.width}x${size.height}`, () => {
  test.use({ viewport: size });
  test('leads to its finish, shows its prizes, and the arrow keys walk it', async ({ page }) => {
    await openMissionGame(page, { faction: 'Switzerland' });
    await page.getByTestId('open-missions').click();
    await expect(page.locator('.ms-node')).toHaveCount(16);
    await expect(page.locator('.ms-chip .ms-prize-art')).toHaveCount(16);
    expect(await cut(page)).toEqual([]);
    // The bar goes to the last mission of all, however far down it is.
    await page.getByTestId('mission-todo').locator('.ms-goal').click();
    const finish = page.getByTestId('mission-8-2'), partner = page.getByTestId('mission-8-1');
    await expect(finish).toBeInViewport({ ratio: 0.9 });
    await expect(finish).toHaveAttribute('aria-pressed', 'true');
    // It stands alone, centred and largest, under its partner.
    const [f, p, tree] = await Promise.all([finish, partner, page.locator('.ms-row.last')].map(async (l) => (await l.boundingBox())!));
    expect(f!.y).toBeGreaterThan(p!.y + p!.height);
    expect(f!.width).toBeGreaterThan(p!.width);
    expect(Math.abs(f!.x + f!.width / 2 - (tree!.x + tree!.width / 2))).toBeLessThan(3);
    await page.getByTestId('mission-7-1').click();
    await expect(page.getByTestId('mission-prize')).toBeVisible();
    await page.keyboard.press('ArrowDown');
    await expect(page.getByTestId('mission-8-1')).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(finish).toBeFocused();
    await page.keyboard.press('ArrowUp');
    await expect(partner).toBeFocused();
  });
});

for (const size of [{ width: 390, height: 844 }, { width: 320, height: 568 }]) test.describe(`phone ${size.width}x${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true });
  test('from This turn to the tree, a card and its city', async ({ page }) => {
    await openMissionGame(page, { phone: true });
    await page.locator('.m-turn').tap();
    await page.getByTestId('turn-missions').tap();
    await expect(page.locator('.ms-node')).toHaveCount(16);
    expect(await cut(page)).toEqual([]);
    expect(await sideways(page)).toBeLessThanOrEqual(0);
    // Every rival's tree can be reached, whatever the number of empires met.
    const owners = await page.locator('[data-testid^="mission-owner-"]').evaluateAll((all) => all.map((o) => o.getBoundingClientRect().right));
    expect(owners.length).toBeGreaterThan(5);
    expect(Math.max(...owners)).toBeLessThanOrEqual(size.width);
    await page.getByTestId('mission-3-2').tap();
    const go = page.getByTestId('mission-choose');
    expect((await go.boundingBox())!.height).toBeGreaterThanOrEqual(44);
    await go.tap();
    // The tray leaves the map in view above it, and its button is reached without scrolling.
    const tray = (await page.getByTestId('mission-picker').boundingBox())!;
    expect(tray.y).toBeGreaterThan(size.height * 0.35);
    await page.locator('.ms-cities button[aria-disabled="false"]').first().tap();
    expect(await orders(page)).toMatchObject([{ chapter: 3, route: 2 }]);
    await expect(page.locator('.m-turn')).toBeVisible();
  });
});
