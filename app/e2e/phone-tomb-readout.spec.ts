// Egypt's Royal Tomb count in the phone top bar: while the work is on, no Egyptian city builds, so Gold is the only
// way to get a defender. The long "Royal Tomb · 6 of 15 turns" label ran over the Gold figure at 390 px; phones show
// the short "6/15" with its progress underline (the icon and underline alone under 360 px), and Gold, the count and Science each keep their own room.
import { devices } from '@playwright/test';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { goalCitiesFixture } from '../src/test/goalCitiesFixture';
import { dismissCelebrations, loadFixture } from './tour/helpers';

for (const name of ['iPhone SE', 'iPhone 13'] as const) test.describe(name, () => {
  const { defaultBrowserType: _, ...device } = devices[name];
  test.use(device);
  test('the tomb count sits between Gold and Science without covering either', async ({ page }, info) => {
    const f = goalCitiesFixture('egyptWork');
    await loadFixture(page, coreFixture(f.fixture), f.fixture.turn);
    await dismissCelebrations(page);
    const tomb = page.getByTestId('tomb-readout');
    // Under 360 px (iPhone SE) only the icon and its progress underline fit; the count is in the tap tip.
    if (page.viewportSize()!.width >= 360) await expect(tomb.locator('.tomb-short')).toHaveText('6/15');
    else await expect(tomb.locator('.tomb-short')).toBeHidden();
    await expect(tomb.locator('.tomb-long')).toBeHidden();
    const box = async (sel: string) => (await page.locator(sel).first().boundingBox())!;
    const gold = await box('.topbar .gold-stat b'), count = await tomb.boundingBox(), science = await box('.topbar .science-stat');
    expect(count!.x, 'tomb count starts after the Gold figure').toBeGreaterThanOrEqual(gold.x + gold.width);
    expect(count!.x + count!.width, 'tomb count ends before Science').toBeLessThanOrEqual(science.x);
    // Research keeps room for its label: the bar's cells fit without overflowing one another.
    const research = page.locator('.topbar .research-slot');
    expect(await research.evaluate((e) => e.scrollWidth - e.clientWidth), 'Research label fits its cell').toBeLessThanOrEqual(1);
    await page.locator('.topbar').screenshot({ path: info.outputPath(`topbar-${name.replace(/ /g, '-')}.png`) });
  });
});
