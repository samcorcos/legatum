// The original trapped-panel save stays a regression case alongside the staged T199 holds.
import { test } from './fixtures';
import { openLateRace } from './lateRaceSave';
import { expectSidebarGlance, expectSidebarReachable } from './sidebarAssertions';
for (const viewport of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`late race stays reachable ${viewport.width}`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await openLateRace(page);
    // Sparta's 7 VP is below the hold target. The reachability check opens Rivals even without a race headline.
    await expectSidebarGlance(page);
    await expectSidebarReachable(page);
  });
}
