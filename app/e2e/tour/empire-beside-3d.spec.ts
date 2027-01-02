// The sections on the 3D map (issue 5068, #5368): beside the close map before the Industrial Age, in the Empire view after it, and kept when the map changes.
// `empire-beside.spec.ts` has the 2D map. This needs a graphics card.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { everyday } from './empireEveryday';
import { beginIndustrialAge, changeView, MAP_ARGS, needsTheMap, openMap, share, zoom } from './empireMap';
import { parkMouse, shot, SIZES, type GameWindow } from './helpers';

needsTheMap();
test.use({ channel: 'chromium', launchOptions: { args: MAP_ARGS } });
const panel = (page: Page) => page.locator('.empire-panel'), tabs = (page: Page) => page.locator('.ep-nav > [data-section]');
const open = (page: Page) => page.locator('.ep-nav > [aria-current]');
const nothingSelected = (page: Page) => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
/** From the top bar: the material's chip, then Buy. */
async function steel(page: Page) {
  await page.getByTestId('supply-Steel').click();
  await page.getByTestId('stockpile-buy-Steel').click();
}
async function mapView(page: Page, mode: '2D' | '3D') {
  await page.getByRole('button', { name: 'Menu', exact: true }).click();
  await page.getByRole('button', { name: /^Settings/ }).click();
  await page.getByRole('group', { name: 'Map view' }).getByRole('button', { name: mode }).click();
  // One Escape: it closes Settings, and a second would close the panel beside the map.
  await page.keyboard.press('Escape');
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  await expect(page.locator('canvas.map-canvas')).toHaveAttribute('data-map-mode', mode.toLowerCase(), { timeout: 60_000 });
}

for (const size of SIZES) test.describe(`the sections on the 3D map ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(180_000);

  test('beside the close map first, in the Empire view from the Industrial Age', async ({ page }) => {
    await openMap(page, 'trade-t120', 120);
    await changeView(page, (v) => { v.world_age = 2; });
    await nothingSelected(page);
    const near = await zoom(page);
    await page.getByTestId('cities-button').click();
    await expect(tabs(page)).toHaveText([/^Cities/, /^Army/]);
    await expect(panel(page)).toHaveCSS('transform', 'matrix(1, 0, 0, 1, 0, 0)');
    expect([await share(page), await zoom(page)]).toEqual([0, near]);
    await expect(page.locator('.minimap')).toBeHidden();
    await parkMouse(page);
    await shot(page, size, 'beside-cities-3d');
    // The parked mouse opens the Gold chip's tip, and Escape closes a tip before the panel.
    await panel(page).locator('.ep-body').hover();
    await expect(page.getByRole('tooltip')).toHaveCount(0);
    await page.keyboard.press('Escape');
    await expect(panel(page)).toBeHidden();
    await expect(page.locator('.minimap')).toBeVisible();
    await steel(page);
    await expect(tabs(page)).toHaveText([/^Diplomacy/, /^Trade/]);
    await parkMouse(page);
    await shot(page, size, 'beside-material-3d');
    await page.getByRole('button', { name: 'Close', exact: true }).click();

    // From the Industrial Age, Trade stays beside the close map without zooming out, while C goes to the Empire view.
    await beginIndustrialAge(page);
    await steel(page);
    expect(await share(page)).toBe(0);
    await expect(tabs(page)).toHaveCount(5);
    await expect(open(page)).toHaveText('Trade');
    await expect(panel(page)).toHaveAttribute('data-beside', 'true');
    await expect(page.locator('.ep-close')).toHaveCount(1);
    await parkMouse(page);
    await shot(page, size, 'beside-material-after-unlock-3d');
    await page.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(panel(page)).toBeHidden();

    // Pressing C while Trade is open beside the close map still zooms out to the Empire view, and a second C goes back.
    await steel(page);
    expect(await share(page)).toBe(0);
    await page.keyboard.press('c');
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(1);
    await expect(open(page)).toHaveText(/^Cities/);
    await expect(panel(page)).not.toHaveAttribute('data-beside');
    await page.keyboard.press('c');
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(0);
    await expect(panel(page)).toBeHidden();
    await parkMouse(page);
    await shot(page, size, 'close-map-after-a-second-c');
    await page.getByRole('button', { name: 'Empire', exact: true }).click();
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(1);
    await steel(page);
    expect(await share(page)).toBe(1);
    await expect(open(page)).toHaveText('Trade');
    await expect(page.locator('.ep-close')).toHaveCount(0);
    await parkMouse(page);
    await shot(page, size, 'empire-from-a-material');

    // The 2D map keeps what is open, beside it. Back on the 3D map it stays there.
    await mapView(page, '2D');
    await expect(open(page)).toHaveText('Trade');
    await expect(panel(page)).toContainText('Steel');
    await expect(panel(page)).toHaveAttribute('data-beside', 'true');
    await parkMouse(page);
    await shot(page, size, 'beside-after-2d');
    await mapView(page, '3D');
    await expect(open(page)).toHaveText('Trade');
    await expect(panel(page)).toContainText('Steel');
    await page.getByRole('button', { name: 'Empire', exact: true }).click();
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(1);
    await expect(panel(page)).not.toHaveAttribute('data-beside');
    await expect(panel(page)).toContainText('Steel');
    await page.getByRole('button', { name: 'Tactical', exact: true }).click();
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(0);
    await expect(panel(page)).toBeHidden();
  });

  test('before the Empire view opens, the advisor’s card keeps clear of Tactical and Empire', async ({ page }) => {
    await openMap(page, 'trade-t120', 120, undefined, true);
    await changeView(page, (v) => { v.world_age = 2; v.diplomacy.proposals = []; });
    await nothingSelected(page);
    await page.keyboard.press('c');
    await tabs(page).filter({ hasText: 'Army' }).click();
    const card = page.getByTestId('advisor'), buttons = page.locator('.empire-switch');
    await expect(card).toBeVisible({ timeout: 20_000 });
    await expect(buttons).toBeVisible();
    // Wherever the city it is about stands, in the card's usual place too.
    for (const [q, r] of [[0, 0], [1, 1], [0, 2], [-1, 2], [2, 0], [0, -1]] as const) {
      await page.evaluate(([q, r]) => {
        const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!, at = v.cities.find((c) => c.owner === v.me)!.pos;
        s.jumpTo({ q: at.q + q, r: at.r + r });
      }, [q, r] as const);
      await page.waitForTimeout(1500);
      await expect.poll(async () => {
        const a = (await card.boundingBox())!, b = (await buttons.boundingBox())!;
        return a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y;
      }, { message: 'the card leaves the map buttons in view' }).toBe(true);
    }
    await shot(page, size, 'beside-advisor-and-map-buttons');
  });

  test('Rivals in the command bar leads from the Empire view to the table beside the close map', async ({ page }) => {
    await openMap(page, 'trade-t120', 120);
    await beginIndustrialAge(page);
    await nothingSelected(page);
    for (const from of ['Army', 'Overview']) {
      await page.getByRole('button', { name: 'Empire', exact: true }).click();
      await expect.poll(() => share(page), { timeout: 20_000 }).toBe(1);
      await page.locator(`.ep-nav > [data-section="${from}"]`).click();
      await page.locator('[data-game-map]').focus();
      await page.keyboard.press('Control+k');
      await page.getByRole('combobox', { name: 'Ask a question, or find anything in the game' }).fill('Rivals');
      await page.keyboard.press('Enter');
      const table = page.getByTestId('leader-ribbon-popover');
      await expect(table).toBeVisible({ timeout: 10_000 });
      await expect.poll(() => share(page), { timeout: 20_000 }).toBe(0);
      await expect(table.getByRole('button', { name: 'Score ledger' })).toBeVisible();
      if (from === 'Army') await shot(page, size, 'rivals-from-the-empire-view');
      await table.getByRole('button', { name: 'Close Rivals table' }).click();
      await expect(table).toBeHidden();
    }
  });

  for (const age of ['Classical', 'Industrial'] as const) test(`an ordinary turn in the ${age} Age: Gold given, Iron bought, cities compared, a unit upgraded`, async ({ page }) => {
    await openMap(page, 'trade-t120', 120);
    await everyday(page, age, (name) => shot(page, size, `${name}-${age.toLowerCase()}`));
  });

  test('M goes there and back for someone who watches a game between AI empires', async ({ page }) => {
    await openMap(page, 'trade-t120', 120);
    await beginIndustrialAge(page);
    await nothingSelected(page);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.setState((s) => ({ observer: { ...s.observer, active: true } })));
    // The view is open once its button says so: before that, M still shows the whole map.
    await expect(page.getByRole('button', { name: 'Empire', exact: true })).toHaveAttribute('aria-keyshortcuts', 'M');
    await page.locator('[data-game-map]').focus();
    for (const to of [1, 0]) {
      await page.keyboard.press('m');
      await expect.poll(() => share(page), { timeout: 20_000 }).toBe(to);
    }
  });

  test.describe('on a touch screen', () => {
    test.use({ hasTouch: true, empireIntro: 'show' });
    test('the advisor introduces the Empire view clear of the card of a tapped tile', async ({ page }) => {
      await openMap(page, 'p892-alliance-loop-t20', 20);
      await changeView(page, (v) => { v.world_age = 2; v.diplomacy.proposals = []; });
      await nothingSelected(page);
      const card = page.locator('.map-touch-card'), talk = page.getByTestId('advisor-talk');
      await page.touchscreen.tap(size.width * 0.4, size.height * 0.4);
      await expect(card).toBeVisible();
      await beginIndustrialAge(page);
      await expect(talk).toBeVisible();
      await page.waitForTimeout(700);
      await shot(page, size, 'introduced-after-a-tap');
      // The tile's card waits while he talks, and he ends short of the missions.
      const clear = async () => {
        await expect(card).toBeHidden();
        const him = (await talk.boundingBox())!, side = (await page.locator('.game .ms-side').boundingBox())!;
        expect(him.x + him.width <= side.x || him.y >= side.y + side.height).toBe(true);
      };
      await clear();
      await page.touchscreen.tap(size.width * 0.4, size.height * 0.3);
      await page.waitForTimeout(700);
      await shot(page, size, 'introduced-then-a-tap');
      await clear();
      const close = talk.getByRole('option', { name: 'Go to the Empire view' });
      const at = (await close.boundingBox())!;
      expect(await page.evaluate(([x, y]) => !!document.elementFromPoint(x!, y!)?.closest('[data-testid="advisor-talk"]'), [at.x + at.width / 2, at.y + at.height / 2])).toBe(true);
      await page.keyboard.press('Escape');
      await expect(talk).toHaveCount(0);
      await expect(card).toBeVisible();
    });
  });
});
