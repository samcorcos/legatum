// Screen tour, Byzantium's Buy a city and the fall of Constantinople (real engine): the Byzantine player's tile card and city
// panel on a city it can buy (price with every line, one primary "Buy <City>"), the queued purchase; the owner's view of
// Byzantium's price and the capital's public line; and the faction sheet.
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { besiegeConstantinople as siege, buyCityState } from '../../src/test/buyCityState';
import { SIZES, aim, loadFixture, parkMouse, primaries, selectThing, shot, type GameWindow } from './helpers';

test.describe.configure({ mode: 'parallel' });

type MapWindow = GameWindow & { legatumMap: { camera: { zoom: number }; redraw(): void } };
const cityPos = (page: import('@playwright/test').Page, id: number) => page.evaluate((id) => {
  const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat].cities.find((c) => c.id === id)!.pos;
}, id);
const zoom = (page: import('@playwright/test').Page, z: number) => page.evaluate((z) => { const w = window as unknown as MapWindow; w.legatumMap.camera.zoom = z; w.legatumMap.redraw(); }, z);

for (const size of SIZES) test.describe(`screen tour ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('Byzantium: the price on the tile card, Buy on the city panel, then queued', async ({ page }) => {
    test.setTimeout(120_000);
    const fx = buyCityState('buyer');
    await loadFixture(page, coreFixture(fx.state), fx.turn);
    await selectThing(page, 'city', fx.pylos);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await zoom(page, 1.3);
    const card = page.getByTestId('tile-city-buy');
    await aim(page, await cityPos(page, fx.pylos), card);
    await expect(card).toHaveText(/^ ?Buy for \d+ Gold\. Select the city to buy it\.$/);
    await shot(page, size, '01-byzantium-tile-card-buyable');
    // The capital's public line, from its own player's side.
    await selectThing(page, 'city', fx.constantinople);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    const fall = page.getByTestId('tile-capital-fall');
    await aim(page, await cityPos(page, fx.constantinople), fall);
    await expect(fall).toContainText('Lose this city and your empire falls');
    await shot(page, size, '02-byzantium-own-capital-tile-card');
    await selectThing(page, 'city', fx.pylos);
    await parkMouse(page);
    const offer = page.getByTestId('buy-city-offer');
    await expect(offer).toHaveText(/^Buy Pylos \(\d+ Gold\)$/);
    await shot(page, size, '03a-byzantium-city-panel-as-opened');
    await offer.scrollIntoViewIfNeeded();
    // Pillar 9: Buy is the one primary; the turn's call to action steps back.
    expect(await primaries(page)).toBe(1);
    await shot(page, size, '03-byzantium-city-panel-offer');
    await offer.click();
    await expect(page.getByTestId('buy-city-queued')).toContainText('Queued: Pylos becomes yours when the turn ends.');
    await parkMouse(page);
    await shot(page, size, '04-byzantium-offer-queued');
  });

  test('the owner: the price on its bordering city and the rival capital line', async ({ page }) => {
    test.setTimeout(120_000);
    const fx = buyCityState('seller');
    await loadFixture(page, coreFixture(fx.state), fx.turn);
    await selectThing(page, 'city', fx.pylos);
    await parkMouse(page);
    const owner = page.getByTestId('city-buy-owner');
    await owner.scrollIntoViewIfNeeded();
    await expect(owner).toContainText('Byzantium can buy this city for');
    await shot(page, size, '08-seller-city-panel');
    await selectThing(page, 'city', fx.constantinople);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    const fall = page.getByTestId('tile-capital-fall');
    await aim(page, await cityPos(page, fx.constantinople), fall);
    await expect(fall).toHaveText(/Take it and Byzantium falls/);
    await shot(page, size, '09-rival-byzantine-capital-tile-card');
  });

  test('Byzantium blocked: short of Gold, at War, and a capital', async ({ page }) => {
    test.setTimeout(120_000);
    const fx = buyCityState('buyer');
    fx.state.players[fx.byzantium].gold = 120;
    await loadFixture(page, coreFixture(fx.state), fx.turn);
    await selectThing(page, 'city', fx.pylos);
    await parkMouse(page);
    await page.getByTestId('city-buy').scrollIntoViewIfNeeded();
    await shot(page, size, '11-byzantium-city-panel-short-of-gold');
    await selectThing(page, 'city', fx.sparta);
    await parkMouse(page);
    await page.getByTestId('city-buy').scrollIntoViewIfNeeded().catch(() => {});
    await shot(page, size, '12-byzantium-rival-capital-not-for-sale');
  });

  test('Byzantium blocked: at War with the owner', async ({ page }) => {
    test.setTimeout(120_000);
    const fx = buyCityState('buyer');
    const r = fx.state.diplomacy!.relations.find((r) => r.a === Math.min(fx.byzantium, fx.seller) && r.b === Math.max(fx.byzantium, fx.seller))!;
    Object.assign(r, { state: 'War', effective_turn: 10, version: 1, war_id: 1, declarers: [fx.seller] });
    fx.state.diplomacy!.next_war_id = 2;
    await loadFixture(page, coreFixture(fx.state), fx.turn);
    await selectThing(page, 'city', fx.pylos);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await zoom(page, 1.3);
    const card = page.getByTestId('tile-city-buy');
    await aim(page, await cityPos(page, fx.pylos), card);
    await expect(card).toContainText('Make Peace with Sparta to buy it.');
    await shot(page, size, '13-byzantium-tile-card-at-war');
    await selectThing(page, 'city', fx.pylos);
    await parkMouse(page);
    await page.getByTestId('city-buy').scrollIntoViewIfNeeded();
    await shot(page, size, '14-byzantium-city-panel-at-war');
  });

  test('Constantinople under attack: the alarm says what its owner loses', async ({ page }) => {
    test.setTimeout(120_000);
    const own = buyCityState('buyer');
    siege(own);
    await loadFixture(page, coreFixture(own.state), own.turn);
    await parkMouse(page);
    await expect(page.locator('.siege-stake')).toHaveText('Lose this city and your empire falls.');
    await shot(page, size, '15-byzantium-siege-alarm');
  });

  test('the attack forecast on Constantinople', async ({ page }) => {
    test.setTimeout(120_000);
    const fx = buyCityState('seller');
    const unit = siege(fx);
    await loadFixture(page, coreFixture(fx.state), fx.turn);
    await selectThing(page, 'unit', unit);
    const warning = page.getByText('Hold Constantinople to the end of this turn and Byzantium falls. You keep it, but 1 other city becomes a barbarian camp and raids you.');
    await aim(page, await cityPos(page, fx.constantinople), warning);
    // #5269: the last line is cut off at 1000x600.
    await shot(page, size, '16-attack-forecast-constantinople', (i) => size.name === '1000x600'
      && ['clipped', 'offscreen'].includes(i.kind) && /div\.forecast-foot "Constantinople cannot fire back/.test(i.where));
  });

  test('the attack forecast on Constantinople with Nicaea already occupied', async ({ page }) => {
    test.setTimeout(120_000);
    const fx = buyCityState('seller');
    const unit = siege(fx);
    // Text edits: a round trip through JSON.parse would lose the save's 64-bit seeds.
    fx.state.cities.find((c) => c.id === fx.nicaea)!.owner = fx.seller;
    const save = coreFixture(fx.state)
      .replace('"name":"Nicaea",', `"name":"Nicaea","occupied_from":${fx.byzantium},`);
    await loadFixture(page, save, fx.turn);
    await selectThing(page, 'unit', unit);
    const warning = page.getByText('Hold Constantinople to the end of this turn and Byzantium falls. You keep it and the city you occupy.');
    await aim(page, await cityPos(page, fx.constantinople), warning);
    await expect(page.getByText('+1 VP while you hold Constantinople')).toBeVisible();
    await expect(page.getByText(/until Peace|Send relief/)).toHaveCount(0);
    await shot(page, size, '17-attack-forecast-town-occupied');
  });

  test('the advisor: buyer tip', async ({ page }) => {
    test.setTimeout(120_000);
    await page.addInitScript(() => {
      const set = Storage.prototype.setItem;
      Storage.prototype.setItem = function (k: string, v: string) {
        if (k === 'legatum.first-game-hints.v2') { const p = JSON.parse(v); p.seen = [...new Set([...(p.seen ?? []), 'welcome', 'report', 'race', 'howToWin'])]; v = JSON.stringify(p); }
        return set.call(this, k, v);
      };
    });
    const fx = buyCityState('buyer');
    // Fed, or the advisor speaks of its hunger first.
    fx.state.cities.find((c) => c.id === fx.constantinople)!.buildings = ['Granary'];
    await loadFixture(page, coreFixture(fx.state), fx.turn, true);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await parkMouse(page);
    const tip = page.getByTestId('advisor');
    await expect(tip).toHaveAttribute('data-advisor-id', 'tip:buy');
    await expect(tip).toContainText('You can buy Pylos');
    await shot(page, size, '18-advisor-buy-tip');
  });

  test('the faction sheet: Buy a city and the fall of Constantinople', async ({ page }) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    await page.getByRole('option', { name: /^Byzantium / }).click();
    const sheet = page.getByRole('dialog', { name: 'Choose your empire' }).getByTestId('faction-sheet');
    await expect(sheet).toContainText('Buy a bordering rival city with Gold.');
    await expect(sheet).toContainText('Lose your capital and your empire falls. Armies keep the cities they hold; the rest become barbarian camps that raid the conqueror.');
    await parkMouse(page);
    await shot(page, size, '10-byzantium-faction-sheet');
  });
});
