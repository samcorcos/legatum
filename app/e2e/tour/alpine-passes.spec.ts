// The same peak attack on the desktop forecast and phone strip.
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { promotionFixture } from '../../src/test/promotionFixture';
import { tileIndex } from '../../src/hex';
import { aim, hexPoint, loadFixture, shot, SIZES, type GameWindow } from './helpers';

for (const size of [...SIZES, { width: 390, height: 664 }, { width: 320, height: 568 }]) {
  const phone = !('name' in size);
  test.describe(`Alpine Passes at ${size.width}`, () => {
    test.use({ viewport: { width: size.width, height: size.height }, hasTouch: phone, isMobile: phone });
    test('a melee win on a peak leaves the attacker beside it', async ({ page }) => {
      test.setTimeout(120_000);
      const { fixture, pikeman, enemy } = promotionFixture();
      const foe = fixture.units.find((u) => u.id === enemy)!;
      fixture.players[1].faction = fixture.setup.players[1].faction = 'Switzerland';
      fixture.players[1].isHuman = fixture.setup.players[1].is_human = false;
      fixture.terrain[tileIndex(foe.pos, fixture.width, fixture.height)] = 'Mountains';
      foe.kind = 'Archer';
      foe.hp = 5;
      fixture.units.find((u) => u.id === pikeman)!.xp = 0;
      await loadFixture(page, coreFixture(fixture), 2);
      await page.evaluate(({ pikeman, target }) => {
        const s = (window as unknown as GameWindow).legatum.getState();
        s.set({ techOpen: false });
        s.select({ kind: 'unit', id: pikeman }, true);
        s.jumpTo(target);
      }, { pikeman, target: foe.pos });
      if ('name' in size) {
        const note = page.getByTestId('forecast-peak');
        await aim(page, foe.pos, note);
        await expect(note).toContainText('stays beside the Mountain');
        await shot(page, size, 'melee');
        await page.evaluate(() => {
          const map = (window as unknown as GameWindow & { legatumMap: { camera: { zoom: number }; redraw(): void } }).legatumMap;
          map.camera.zoom = 1.8;
          map.redraw();
        });
        await aim(page, foe.pos, note);
        await shot(page, size, 'melee-close');
      } else {
        const p = await hexPoint(page, foe.pos);
        await page.touchscreen.tap(p.x, p.y);
        await expect(page.getByTestId('strip-line')).toContainText('stays beside the Mountain');
        await expect(page.getByTestId('strip-order')).toBeEnabled();
        await page.screenshot({ path: `test-results/phone-tour/alpine-passes-${size.width}.png`, animations: 'disabled' });
      }
    });
  });
}
