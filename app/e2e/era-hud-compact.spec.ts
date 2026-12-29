import { test, expect } from './fixtures';
import { openLateRace } from './lateRaceSave';
import { expectSidebarGlance } from './sidebarAssertions';
for (const viewport of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`late in a game the sidebar stays glanceable, and the ledger one click away ${viewport.width}`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await openLateRace(page);
    await expectSidebarGlance(page);
    await page.getByRole('region', { name: 'Victory race', exact: true }).getByRole('button', { name: 'Score ledger', exact: true }).click();
    await expect(page.getByTestId('objective-sheet')).toBeVisible();
    await page.keyboard.press('Escape');
    await expectSidebarGlance(page);
  });
}
