// Egypt's Royal Tomb count in the phone top bar: while the work is on, no Egyptian city builds, so Gold is the only
// way to get a defender. The long "Royal Tomb · 6 of 15 turns" label ran over the Gold figure at 390 px; phones show
// the short "6/15" with its progress underline (under 360 px the icon and underline alone), and Gold, the count and Science each keep their own room.
import { devices } from '@playwright/test';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { goalCitiesFixture } from '../src/test/goalCitiesFixture';
import { dismissCelebrations, loadFixture } from './tour/helpers';

for (const name of ['iPhone SE', 'iPhone 13'] as const) test.describe(name, () => {
  const { defaultBrowserType: _, ...device } = devices[name];
  test.use(device);
  // Gold banks up while nothing can be built, so check a 5-digit treasury as well as a small one. Under 360 px a
  // 4-digit treasury does not fit beside the tomb cell yet (#1585), so the SE checks 300 only.
  for (const gold of name === 'iPhone SE' ? [300] : [300, 12345]) test(`the tomb count sits between Gold and Science without covering either (${gold} Gold)`, async ({ page }, info) => {
    const f = goalCitiesFixture('egyptWork');
    f.fixture.players[0].gold = gold;
    await loadFixture(page, coreFixture(f.fixture), f.fixture.turn);
    await dismissCelebrations(page);
    const tomb = page.getByTestId('tomb-readout');
    // Under 360 px (iPhone SE) only the icon and its progress underline fit; the count is in the tap tip.
    if (page.viewportSize()!.width >= 360) await expect(tomb.locator('.tomb-short')).toHaveText('6/15');
    else await expect(tomb.locator('.tomb-short')).toBeHidden();
    await expect(tomb.locator('.tomb-long')).toBeHidden();
    const box = async (sel: string) => (await page.locator(sel).first().boundingBox())!;
    const goldFigure = await box('.topbar .gold-stat b'), count = await tomb.boundingBox(), science = await box('.topbar .science-stat');
    expect(count!.x, 'tomb count starts after the Gold figure').toBeGreaterThanOrEqual(goldFigure.x + goldFigure.width);
    expect(count!.x + count!.width, 'tomb count ends before Science').toBeLessThanOrEqual(science.x);
    // Research keeps room for its label: the bar's cells fit without overflowing one another.
    // Every cell keeps its content: nothing in the bar overflows into a neighbour.
    for (const cell of ['.gold-stat', '.tomb-stat', '.science-stat', '.research-slot']) {
      expect(await page.locator(`.topbar ${cell}`).first().evaluate((e) => e.scrollWidth - e.clientWidth), `${cell} fits its cell`).toBeLessThanOrEqual(1);
    }
    expect((await box('.topbar .gold-stat')).x, 'Gold cell starts on screen').toBeGreaterThanOrEqual(0);
    await page.locator('.topbar').screenshot({ path: info.outputPath(`topbar-${name.replace(/ /g, '-')}-${gold}.png`) });
  });
});
