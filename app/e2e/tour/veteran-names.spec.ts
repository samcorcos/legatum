// Veterans: the third-perk popup offers the regimental name, and named veterans wear it on the map.
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { spawnUnit, refreshVision } from '../../src/test/fixtureEngine';
import { ring } from '../../src/hex';
import { SIZES, loadFixture, shot, type GameWindow } from './helpers';

for (const size of SIZES) test.describe(`veteran names ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  function veterans() {
    const s = improvementCity({ techs: ['Mathematics', 'IronWorking'] });
    s.players[0].faction = 'Rome'; s.players[0].name = 'Rome'; s.cities[0].name = 'Roma';
    s.units = s.units.filter((u) => u.owner !== 0);
    const around = ring(s.cities[0].pos, 1);
    // Level 3 with two perks picked: the popup asks for the third, with the name.
    const rising = spawnUnit(s, 0, 'Spearman', around[1], false);
    rising.xp = 90; rising.promotions = ['Bulwark', 'HoldTheLine'];
    // Named veterans on the map: one whole, one hurt with a long name.
    const named = spawnUnit(s, 0, 'Spearman', around[3], false);
    named.xp = 150; named.promotions = ['Shock', 'Breacher', 'Vanguard']; named.name = '3rd Cohort';
    const hurt = spawnUnit(s, 0, 'Spearman', ring(s.cities[0].pos, 2)[7], false);
    hurt.xp = 90; hurt.promotions = ['Bulwark', 'HoldTheLine', 'Stalwart']; hurt.hp = 62; hurt.name = 'Praetorian Guard of the Danube';
    return { s, rising, named, hurt };
  }

  test.describe('popup', () => {
  test.use({ promotions: 'show' });
  test('third perk names the veteran', async ({ page }) => {
    const { s, rising } = veterans();
    s.units = s.units.filter((u) => u.id === rising.id || u.owner !== 0);
    refreshVision(s);
    await loadFixture(page, coreFixture(s), s.turn);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));
    const modal = page.getByTestId('promotion-modal');
    await expect(modal).toBeVisible();
    await expect(page.getByTestId('promo-modal-name-input')).toHaveValue(/^\d+(st|nd|rd|th) /);
    await page.mouse.move(20, 25);
    await shot(page, size, '01-third-perk-name');
    await page.getByTestId('promo-modal-name-input').fill('The Iron Wall');
    await page.getByTestId('promo-modal-choice-Vanguard').click();
    const orders = await page.evaluate(() => { const st = (window as unknown as GameWindow).legatum.getState(); return st.orders[st.seat]; });
    expect(orders).toContainEqual({ type: 'RenameUnit', unit: rising.id, name: 'The Iron Wall' });
  });
  });

  test('named veterans on the map', async ({ page }) => {
    const { s, rising } = veterans();
    s.units = s.units.filter((u) => u.id !== rising.id);
    refreshVision(s);
    await loadFixture(page, coreFixture(s), s.turn);
    await page.evaluate((pos) => { const st = (window as unknown as GameWindow).legatum.getState(); st.set({ techOpen: false }); st.jumpTo(pos); }, s.cities[0].pos);
    await page.mouse.move(20, 25);
    await shot(page, size, '02-named-on-map');
    await page.evaluate(() => { const w = window as unknown as GameWindow & { legatumMap: { camera: { zoom: number }; redraw(): void } }; w.legatumMap.camera.zoom *= 1.8; w.legatumMap.redraw(); });
    await page.waitForTimeout(500);
    await shot(page, size, '03-named-close');
  });
});
