import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { improvementCity } from '../src/test/improvementsFixture';
import { loadFixture, type GameWindow } from './tour/helpers';

for (const [width, height] of [[390, 664], [375, 667], [1000, 600], [1440, 900]]) test.describe(`Wonder placement at ${width}×${height}`, () => {
  const phone = width < 700;
  test.use({ viewport: { width, height }, hasTouch: phone, reducedMotion: 'reduce' });

  test('the advisor stays in one row and map banners cannot show through the HUD', async ({ page }) => {
    const fixture = improvementCity({ techs: ['Masonry', 'IronWorking'] });
    await loadFixture(page, coreFixture(fixture), fixture.turn, true);
    if (phone) {
      // Phones skip Welcome, so the report and victory lessons precede city guidance on this turn.
      const advisor = page.getByTestId('advisor');
      await expect(advisor).toHaveAttribute('data-advisor-id', 'report');
      await advisor.getByRole('button', { name: 'Got it' }).tap();
      await expect(advisor).toHaveAttribute('data-advisor-id', 'howToWin');
      await expect.poll(() => page.getByTestId('advisor-ring').evaluate((el) => {
        const r = el.getBoundingClientRect();
        return !!document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)?.closest('.phone-vp-pill');
      })).toBe(true);
      await advisor.getByRole('button', { name: 'Got it' }).tap();
    }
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
    await expect(strip).toContainText(phone ? 'Tap the marked tile.' : 'Click the marked tile.');
    await page.evaluate(() => document.fonts.ready);
    const action = (await dismiss.boundingBox())!;
    for (const part of [strip.locator(':scope > .advisor-seal'), strip.locator('.advisor-step')]) {
      const box = (await part.boundingBox())!;
      expect(Math.abs(box.y + box.height / 2 - action.y - action.height / 2)).toBeLessThan(3);
      expect(box.x + box.width).toBeLessThanOrEqual(action.x);
    }
    const bars = [page.locator('.topbar'), page.locator('.right-sidebar')];
    for (const bar of bars) await expect(bar).toHaveCSS('opacity', '1');
    // The city's tray stands in the turn dock's place and carries its primary, clear of the placement text.
    if (phone) for (const selector of ['.supplies', '.phone-vp-strip', '.phone-sheet .phone-turn-main']) await expect(page.locator(selector)).toBeVisible();
    if (phone) expect(await page.evaluate(() => {
      const head = document.querySelector('.phone-sheet-head')!.getBoundingClientRect();
      return [...document.querySelectorAll('[data-testid="city-placement"] > *')].map((el) => el.getBoundingClientRect())
        .every((r) => r.top >= head.bottom || r.bottom <= head.top);
    }), 'Next and × do not cover the placement text').toBe(true);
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
