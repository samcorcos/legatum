import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { improvementCity } from '../src/test/improvementsFixture';
import { loadFixture, type GameWindow } from './tour/helpers';

for (const [width, height] of [[1000, 600], [1440, 900]]) test.describe(`Wonder placement at ${width}×${height}`, () => {
  test.use({ viewport: { width, height }, reducedMotion: 'reduce' });

  test('the advisor stays in one row and map banners cannot show through the HUD', async ({ page }) => {
    const fixture = improvementCity({ techs: ['Masonry', 'IronWorking'] });
    // The advisor follows the Hard planner, which starts no wonder before turn 80 with fewer than five cities.
    fixture.turn = 85;
    await loadFixture(page, coreFixture(fixture), fixture.turn, true);
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const views = [...s.views!];
      const v = structuredClone(views[s.seat]);
      views[s.seat] = v;
      const city = v.cities.find((c) => c.detail)!;
      // Offer only the Marib Dam so the WASM advisor guides its tile choice.
      city.detail!.options = city.detail!.options.filter((o) => o.item.kind === 'Wonder' && o.item.building === 'MaribDam');
      s.set({ views, selection: { kind: 'city', id: city.id }, place: { city: city.id, intent: 'build', building: 'MaribDam', pick: null } });
      s.jumpTo(city.pos);
    });

    const strip = page.locator('.advisor-card.in-placement');
    const dismiss = strip.getByRole('button', { name: 'Not now' });
    await expect(strip).toContainText('Click the marked tile.');
    await page.evaluate(() => document.fonts.ready);
    const action = (await dismiss.boundingBox())!;
    for (const part of [strip.locator(':scope > .advisor-seal'), strip.locator('.advisor-step')]) {
      const box = (await part.boundingBox())!;
      expect(Math.abs(box.y + box.height / 2 - action.y - action.height / 2)).toBeLessThan(3);
      expect(box.x + box.width).toBeLessThanOrEqual(action.x);
    }
    const bars = [page.locator('.topbar'), page.locator('.right-sidebar')];
    for (const bar of bars) await expect(bar).toHaveCSS('opacity', '1');
    await expect.poll(() => page.getByTestId('advisor-ring').evaluate(el => {
      const r = el.getBoundingClientRect();
      return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)?.matches('[data-game-map]');
    })).toBe(true);
    await dismiss.click();
    await expect(strip).toHaveCount(0);
    await page.locator('.city-placement-cancel').click();
    await expect(page.getByTestId('city-placement')).toHaveCount(0);
    for (const bar of bars) await expect(bar).toHaveCSS('filter', 'none');
  });
});
