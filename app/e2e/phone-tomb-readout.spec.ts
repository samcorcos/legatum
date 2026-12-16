// Egypt's Royal Tomb count in the phone top bar: while the work is on, no Egyptian city builds, so Gold is the only
// way to get a defender. The long "Royal Tomb · 6 of 15 turns" label ran over the Gold figure at 390 px; phones show
// the short "6/15" with its progress underline (under 360 px the icon and underline alone), and Gold, the count and Science each keep their own room.
import { devices } from '@playwright/test';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { goalCitiesFixture } from '../src/test/goalCitiesFixture';
import { dismissCelebrations, loadFixture, type GameWindow } from './tour/helpers';

for (const name of ['iPhone SE', 'iPhone 13'] as const) test.describe(name, () => {
  const { defaultBrowserType: _, ...device } = devices[name];
  test.use(device);
  // Gold banks up while nothing can be built, so check 4- and 5-digit treasuries as well as a small one. Phones group
  // the figure ("1,234", "12k"); under 360 px beside the tomb cell it shortens from 1,000 ("1.2k", #1585).
  for (const gold of [300, 1234, 12345]) test(`the tomb count sits between Gold and Science without covering either (${gold} Gold)`, async ({ page }, info) => {
    const f = goalCitiesFixture('egyptWork');
    f.fixture.players[0].gold = gold;
    await loadFixture(page, coreFixture(f.fixture), f.fixture.turn);
    await dismissCelebrations(page);
    const tomb = page.getByTestId('tomb-readout');
    // Under 360 px (iPhone SE) only the icon and its progress underline fit; the count is in the tap tip.
    if (page.viewportSize()!.width >= 360) await expect(tomb.locator('.tomb-short')).toHaveText('6/15');
    else await expect(tomb.locator('.tomb-short')).toBeHidden();
    await expect(tomb.locator('.tomb-long')).toBeHidden();
    const narrow = page.viewportSize()!.width < 360;
    const shown = { 300: '300', 1234: narrow ? '1.2k' : '1,234', 12345: '12k' }[gold];
    await expect(page.locator('.topbar .gold-stat :is(.gold-full, .gold-tiny):visible')).toHaveText(shown!);
    const box = async (sel: string) => (await page.locator(sel).first().boundingBox())!;
    const goldFigure = await box('.topbar .gold-stat b'), count = await tomb.boundingBox(), science = await box('.topbar .science-stat');
    expect(count!.x, 'tomb count starts after the Gold figure').toBeGreaterThanOrEqual(goldFigure.x + goldFigure.width);
    expect(count!.x + count!.width, 'tomb count ends before Science').toBeLessThanOrEqual(science.x);
    await expect(page.locator('.topbar .phone-vp-pill')).toBeVisible();
    expect((await box('.topbar .phone-vp-pill')).height).toBeGreaterThanOrEqual(44);
    for (const hold of [false, true]) {
      await page.evaluate((hold) => {
        const store = (window as unknown as GameWindow).legatum;
        const { views, seat } = store.getState();
        const view = structuredClone(views![seat]);
        const rival = view.standings.find((row) => row.team !== view.team)!;
        rival.vp = hold ? rival.target : rival.target - 1;
        if (hold) rival.victory_hold = { turns_held: 6, turns_needed: 10 };
        store.setState({ views: views!.map((v, i) => i === seat ? view : v) });
      }, hold);
      const pill = page.locator('.topbar .phone-vp-pill');
      if (hold) await expect(pill).toHaveText('4t');
      else await expect(pill.locator('.race-target')).toHaveCount(1);
      const cells = page.locator('.topbar :is(.gold-stat, .tomb-stat, .science-stat, .research-slot, .phone-vp-pill, .turn, .menu)');
      const bounds = await cells.evaluateAll((els) => els.map((el) => {
        const { left, right } = el.getBoundingClientRect();
        return { left, right, overflow: el.scrollWidth - el.clientWidth, name: el.className };
      }));
      expect(bounds).toHaveLength(7);
      let edge = 0;
      for (const cell of bounds) {
        expect(cell.left, cell.name).toBeGreaterThanOrEqual(edge);
        expect(cell.overflow, cell.name).toBeLessThanOrEqual(1);
        edge = cell.right;
      }
      expect(edge).toBeLessThanOrEqual(page.viewportSize()!.width);
      await page.locator('.topbar').screenshot({ path: info.outputPath(`topbar-${name.replace(/ /g, '-')}-${gold}-${hold}.png`) });
    }
  });
});
