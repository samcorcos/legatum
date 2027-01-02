// The Empire view before and after the Industrial Age opens it (issue 4798, #5368): locked, just opened, and introduced with the advisor's tips off.
// `empireUnlock.test.tsx` runs everywhere; this needs a graphics card.
import { test, expect } from '../fixtures';
import { beginIndustrialAge, changeView, MAP_ARGS, needsTheMap, openMap, share, zoom } from './empireMap';
import { parkMouse, shot, SIZES, type GameWindow } from './helpers';

needsTheMap();
test.use({ channel: 'chromium', launchOptions: { args: MAP_ARGS } });

for (const size of SIZES) test.describe(`the Empire view opens ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(180_000);
  test.use({ empireIntro: 'show' });

  test('locked, opened and introduced with tips off', async ({ page }) => {
    await openMap(page, 'p892-alliance-loop-t20', 20);
    // The offer this save waits with would come first.
    await changeView(page, (v) => { v.world_age = 2; v.diplomacy.proposals = []; });
    const locked = page.locator('.empire-locked'), empire = page.getByRole('button', { name: 'Empire', exact: true }), talk = page.getByTestId('advisor-talk');
    await locked.hover();
    await expect(page.getByText('Opens for everyone when the Industrial Age begins.')).toBeVisible();
    await shot(page, size, 'empire-locked');
    await parkMouse(page);

    // All the way out is where it is without the view. A selected unit would hide the small map at this size.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await page.mouse.move(size.width / 2, size.height / 2);
    for (let i = 0; i < 30; i++) await page.mouse.wheel(0, 300);
    await page.waitForTimeout(1500);
    expect(await share(page)).toBe(0);
    await expect(page.locator('.minimap')).toBeVisible();
    const out = await zoom(page);

    // It opens under a player who is zoomed out, and the map stays as it is.
    await beginIndustrialAge(page);
    await expect(empire).toBeVisible();
    await shot(page, size, 'empire-just-opened');
    await expect(talk).toBeVisible();
    await expect(talk).toContainText('You can now use the Empire view');
    expect([await zoom(page), await share(page)]).toEqual([out, 0]);
    // He stands clear of the button he speaks of.
    const [words, button] = [(await talk.boundingBox())!, (await empire.boundingBox())!];
    expect(words.y + words.height <= button.y || words.x + words.width <= button.x).toBe(true);
    // He covers the small map at 1000x600, so none of it shows.
    await expect(page.locator('.minimap')).toBeVisible({ visible: size.width > 1000 });
    // The mouse still rests on the map. The card of the tile under it is gone.
    await expect(page.locator('.tilecard')).toHaveCount(0);
    await page.waitForTimeout(700);
    await shot(page, size, 'empire-introduced');

    await talk.getByRole('option', { name: 'Go to the Empire view' }).click();
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(1);
    await expect(talk).toHaveCount(0);
    await page.getByRole('button', { name: 'Tactical', exact: true }).click();
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(0);
    await page.waitForTimeout(1500);
    await expect(talk).toHaveCount(0);
  });

  test('waits while a city is open, and comes once it is closed', async ({ page }) => {
    await openMap(page, 'p892-alliance-loop-t20', 20);
    await changeView(page, (v) => { v.world_age = 2; v.diplomacy.proposals = []; });
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
      s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id });
    });
    const panel = page.locator('.city-panel'), talk = page.getByTestId('advisor-talk');
    await expect(panel).toBeVisible();
    await parkMouse(page);
    await beginIndustrialAge(page);
    await expect(page.getByRole('button', { name: 'Empire', exact: true })).toBeVisible();
    await page.waitForTimeout(2500);
    await expect(talk).toHaveCount(0);
    await expect(panel).toBeVisible();
    await shot(page, size, 'empire-waits-for-city');
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await expect(talk).toContainText('You can now use the Empire view');
  });
});
