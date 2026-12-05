import { test, expect } from './fixtures';
import { openLateRace } from './lateRaceSave';
import { expectSidebarGlance } from './sidebarAssertions';
for (const viewport of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`scored Age cards fold to one line and the full ledger stays one click away ${viewport.width}`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await openLateRace(page);
    await expectSidebarGlance(page);
    const hud = page.getByTestId('era-hud');
    // Every Age card so far is scored: no card face or tab is left, only the one line that names them.
    await expect(hud.getByTestId('age-card')).toHaveCount(0);
    await expect(hud.getByTestId('age-card-tab')).toHaveCount(0);
    await expect(hud.getByTestId('age-cards-scored')).toHaveText(/^Scored: Classical, .+ · \d+ VP$/);
    await expect(hud).not.toContainText('of 10 VP');
    await page.getByRole('region', { name: 'Victory race', exact: true }).getByRole('button', { name: 'Score ledger', exact: true }).click();
    await expect(page.getByTestId('objective-sheet')).toBeVisible();
    await page.keyboard.press('Escape');
    await expectSidebarGlance(page);
  });
}
