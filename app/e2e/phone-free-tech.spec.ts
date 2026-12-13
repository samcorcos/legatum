import { test, expect } from './fixtures';
import { loadFixture, type GameWindow } from './tour/helpers';
import { freeTechsCoreSave } from '../src/test/goalActionsFixture';

test.use({ hasTouch: true, viewport: { width: 390, height: 664 } });

test('free technology choices leave room for the count, names and prices with or without a portrait', async ({ page }) => {
  await loadFixture(page, freeTechsCoreSave(), 91);
  const picker = page.getByTestId('free-tech-picker');
  for (const met of [false, true]) {
    await page.evaluate((met) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const views = structuredClone(s.views!);
      const view = views[s.seat];
      view.diplomacy.met = met ? view.players.map((p) => p.team) : [];
      view.actions!.free_techs!.pending = 2;
      // Exercise long, selectable names with the full cost visible.
      for (const option of view.research.catalog) {
        if (option.tech === 'Industrialization' || option.tech === 'MilitaryEngineering') {
          option.researchable = true;
          option.cost.total = 202;
        }
      }
      s.set({ views, freeTechsOpen: true });
    }, met);
    await expect(picker.locator('.ftp-head p')).toContainText(met ? 'Athens' : 'unknown empire');
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    for (const [width, height] of [[390, 664], [375, 667], [320, 568]]) {
      await page.setViewportSize({ width, height });
      const tech = picker.locator('[data-tech="Industrialization"]');
      await tech.scrollIntoViewIfNeeded();
      expect((await tech.boundingBox())!.width).toBeGreaterThan(width / 2);
      const count = (await picker.locator('.ftp-count b').boundingBox())!;
      expect(count.x + count.width).toBeLessThanOrEqual(width - 8);
      for (const id of ['Industrialization', 'MilitaryEngineering']) {
        const row = picker.locator(`[data-tech="${id}"]`);
        await expect(row).toHaveAttribute('data-state', 'open');
        expect((await row.boundingBox())!.height).toBeGreaterThanOrEqual(44);
        expect(await row.locator('.ftp-name').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
      }
    }
    await picker.locator('[data-tech="Industrialization"]').tap();
    await expect(picker.locator('.ftp-count b')).toHaveText('1 of 2');
    await picker.getByRole('button', { name: /^Later/ }).tap();
  }
});
