import { test, expect } from './fixtures';
import { openLateRace } from './lateRaceSave';
import { expectSidebarGlance } from './sidebarAssertions';
for (const viewport of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`with every Age card scored the sidebar has no Age cards section, and the ledger stays one click away ${viewport.width}`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await openLateRace(page);
    await expectSidebarGlance(page);
    // Nothing is left to pay in this save and no Levy runs (#2184).
    await expect(page.getByTestId('era-hud')).toHaveCount(0);
    await page.getByRole('region', { name: 'Victory race', exact: true }).getByRole('button', { name: 'Score ledger', exact: true }).click();
    await expect(page.getByTestId('objective-sheet')).toBeVisible();
    await page.keyboard.press('Escape');
    await expectSidebarGlance(page);
  });
}
