// Veterans: the third-perk popup offers the regimental name, and named veterans wear it on the map.
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { spawnUnit, refreshVision } from '../../src/test/fixtureEngine';
import { ring } from '../../src/hex';
import { defaultVeteranName } from '../../src/promotion';
import { SIZES, loadFixture, shot, type GameWindow } from './helpers';

const LONGEST = 'Guard of the Long Walls, Piraeus';

for (const size of SIZES) test.describe(`veteran names ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  function city() {
    const s = improvementCity({ techs: ['Mathematics', 'IronWorking'] });
    s.players[0].faction = 'Athens'; s.players[0].name = 'Athens'; s.cities[0].name = 'Athens';
    s.units = s.units.filter((u) => u.owner !== 0);
    return s;
  }

  test.describe('popup', () => {
    test.use({ promotions: 'show' });
    test('third perk names the veteran', async ({ page }) => {
      const s = city();
      const rising = spawnUnit(s, 0, 'Spearman', ring(s.cities[0].pos, 1)[1], false);
      rising.xp = 90; rising.promotions = ['Bulwark', 'HoldTheLine'];
      refreshVision(s);
      await loadFixture(page, coreFixture(s), s.turn);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));
      await expect(page.getByTestId('promotion-modal')).toBeVisible();
      await expect(page.getByTestId('promo-modal-name-input')).toHaveValue(defaultVeteranName('Athens', 'Melee', rising.id));
      await page.mouse.move(20, 25);
      await shot(page, size, '01-third-perk-name');
      await page.getByTestId('promo-modal-name-input').fill('The Iron Wall');
      await page.getByTestId('promo-modal-choice-Vanguard').click();
      const orders = await page.evaluate(() => { const st = (window as unknown as GameWindow).legatum.getState(); return st.orders[st.seat]; });
      expect(orders).toContainEqual({ type: 'RenameUnit', unit: rising.id, name: 'The Iron Wall' });
    });
  });

  test('named veterans on the map', async ({ page }) => {
    const s = city();
    // Two named veterans in neighbouring hexes, the second below-right of the first, in open ground: a default name and a full 32-character one.
    const at = ring(s.cities[0].pos, 2)[8];
    const named = spawnUnit(s, 0, 'Spearman', at, false);
    named.xp = 150; named.promotions = ['Shock', 'Breacher', 'Vanguard'];
    named.name = defaultVeteranName('Athens', 'Melee', named.id);
    const long = spawnUnit(s, 0, 'Spearman', { q: at.q, r: at.r + 1 }, false);
    long.xp = 90; long.promotions = ['Bulwark', 'HoldTheLine', 'Stalwart']; long.hp = 62; long.name = LONGEST;
    refreshVision(s);
    await loadFixture(page, coreFixture(s), s.turn);
    await page.evaluate((pos) => { const st = (window as unknown as GameWindow).legatum.getState(); st.set({ techOpen: false }); st.select(null); st.jumpTo(pos); }, at);
    await page.waitForTimeout(500);
    await page.mouse.move(20, 25);
    await shot(page, size, '02-named-on-map');
    // The upper ribbon would cover its neighbour, so it waits; selecting that veteran shows its name.
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), named.id);
    await page.waitForTimeout(400);
    await page.mouse.move(20, 25);
    await shot(page, size, '02b-named-selected');
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await page.evaluate(() => { const w = window as unknown as GameWindow & { legatumMap: { camera: { zoom: number }; redraw(): void } }; w.legatumMap.camera.zoom *= 1.8; w.legatumMap.redraw(); });
    await page.waitForTimeout(500);
    await shot(page, size, '03-named-close');
  });
});
