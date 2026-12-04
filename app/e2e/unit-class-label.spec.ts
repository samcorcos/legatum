import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { researchFixture } from '../src/test/researchFixture';
import { TECHS } from '../src/data';
import { loadFixture, selectThing } from './tour/helpers';

const SIZES = [{ width: 1000, height: 600 }, { width: 1440, height: 900 }] as const;
const SHOTS = path.resolve('test-results/unit-class-label');

// A unit's name alone does not say what it does (an Arquebusier is ranged): every build card names its class.
// The Renaissance fixture has no Niter, so the Gunpowder units sit on "needs Niter" lines; the older ranged line stands in.
for (const size of SIZES) {
  test(`production list names each unit's class at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    const state = researchFixture('India');
    const city = state.cities.find((c) => c.owner === 0 && c.isCapital)!;
    city.buildings = [];
    state.players[0].techs = TECHS.slice(0, TECHS.indexOf('Gunpowder') + 1);
    await loadFixture(page, coreFixture(state), 2);
    await selectThing(page, 'city', city.id);
    const panel = page.locator('.city-panel');
    const units = panel.locator('.production-choice').first();
    await expect(units).toBeVisible();
    await panel.evaluate((el) => {
      const target = el.querySelector('.cp-choose-title')!.getBoundingClientRect();
      const head = el.querySelector('.cp-head')!.getBoundingClientRect();
      el.scrollTop += target.top - head.bottom - 8;
    });
    const label = (unit: string) => panel.locator(`.production-choice[data-item="u:${unit}"] [data-testid="class-label"]`);
    await expect(label('Spearman')).toHaveText('Melee line');
    await expect(label('Horseman')).toHaveText('Mounted');
    const ranged = panel.locator('.production-choice[data-item^="u:"]').filter({ has: page.locator('[data-testid="class-label"]', { hasText: /^Ranged$/ }) }).first();
    await expect(ranged).toBeVisible();
    // The newer unit held back by its resource ("Arquebusier needs Niter") names its class too.
    await expect(panel.locator('[data-better="u:Arquebusier"] [data-testid="class-label"]')).toHaveText('Ranged');
    await expect(panel.locator('.production-choice[data-item="u:Scout"] [data-testid="class-label"]')).toHaveCount(0);
    // The label sits inside the card: never past its edge.
    for (const el of await panel.locator('[data-testid="class-label"]').all()) {
      const fits = await el.evaluate((n) => { const card = n.closest('.prod, .upgrade-line')!.getBoundingClientRect(), r = n.getBoundingClientRect(); return r.right <= card.right + 1 && r.left >= card.left - 1; });
      expect(fits).toBe(true);
    }
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await page.mouse.move(1, 330);
    await page.waitForTimeout(300);
    mkdirSync(SHOTS, { recursive: true });
    await page.screenshot({ path: path.join(SHOTS, `list-${size.width}x${size.height}.png`), animations: 'disabled' });
    await ranged.locator('.prod').hover();
    const tip = page.locator('[role="tooltip"]:not([hidden])');
    await expect(tip).toContainText('Ranged. Beats the melee line; weak to mounted units.');
    await page.waitForTimeout(300);
    await page.screenshot({ path: path.join(SHOTS, `tooltip-${size.width}x${size.height}.png`), animations: 'disabled' });
  });
}
