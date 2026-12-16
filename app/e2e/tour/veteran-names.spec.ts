// Veterans: the third perk earns a name drawn from the unit's battle record; the naming ceremony announces it the next
// turn, and named veterans wear it on the map.
import { mkdir, writeFile } from 'node:fs/promises';
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { keepAliveCity, spawnUnit, refreshVision } from '../../src/test/fixtureEngine';
import { ring, tileIndex } from '../../src/hex';
import { endPlanning } from '../turnActions';
import { SIZES, loadFixture, shot, type GameWindow, type Size } from './helpers';

const PHONE = { name: '390x844', width: 390, height: 844 } as const;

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
    test('third perk promises a name', async ({ page }) => {
      const s = city();
      const rising = spawnUnit(s, 0, 'Spearman', ring(s.cities[0].pos, 1)[1], false);
      rising.xp = 90; rising.promotions = ['Bulwark', 'HoldTheLine'];
      refreshVision(s);
      await loadFixture(page, coreFixture(s), s.turn);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));
      await expect(page.getByTestId('promotion-modal')).toBeVisible();
      await expect(page.getByTestId('promo-modal-name')).toContainText('names the unit after its battles');
      await page.mouse.move(20, 25);
      await shot(page, size, '01-third-perk-name');
      await page.getByTestId('promo-modal-choice-Vanguard').click();
      const orders = await page.evaluate(() => { const st = (window as unknown as GameWindow).legatum.getState(); return st.orders[st.seat]; });
      expect(orders.some((o) => o.type === 'RenameUnit')).toBe(false);
    });
  });

  test('named veterans on the map', async ({ page }) => {
    const s = city();
    // Two named veterans in neighbouring hexes, the second below-right of the first, in open ground: a default name and a full 32-character one.
    const at = ring(s.cities[0].pos, 2)[8];
    const named = spawnUnit(s, 0, 'Spearman', at, false);
    named.xp = 150; named.promotions = ['Shock', 'Breacher', 'Vanguard'];
    named.name = 'Tridents of Amyclae';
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

  // A veteran that just earned its name: the ribbon opens from the middle once, then stays still.
  test('a new name unfurls once', async ({ page }) => {
    const s = city();
    const at = ring(s.cities[0].pos, 2)[8];
    const vet = spawnUnit(s, 0, 'Spearman', at, false);
    vet.xp = 150; vet.promotions = ['Shock', 'Breacher', 'Vanguard'];
    refreshVision(s);
    await loadFixture(page, coreFixture(s), s.turn);
    await page.evaluate((pos) => {
      const w = window as unknown as GameWindow & { legatumMap: { camera: { zoom: number }; redraw(): void } };
      const st = w.legatum.getState(); st.set({ techOpen: false }); st.select(null); st.jumpTo(pos);
      w.legatumMap.camera.zoom *= 1.8; w.legatumMap.redraw();
    }, at);
    await page.mouse.move(20, 25);
    await page.waitForTimeout(500);
    // The next view names it (as the turn that granted its third perk would).
    const name = 'Marathon Guard of Athens';
    // Mid-unfurl, straight from the map canvas about 150 ms in (`shot` waits for transitions to finish).
    const frames = await page.evaluate(({ id, name }) => {
      const st = (window as unknown as GameWindow).legatum.getState();
      const views = st.views!.map((v, i) => i !== st.seat ? v : { ...v, units: v.units.map((u) => u.id === id ? { ...u, name } : u) });
      st.set({ views });
      const canvas = document.querySelector('canvas[data-game-map]') as HTMLCanvasElement;
      const t0 = performance.now(), out: string[] = [];
      return new Promise<string[]>((done) => {
        const tick = () => {
          const ms = performance.now() - t0;
          if (ms > 150 && !out.length) out.push(canvas.toDataURL('image/png'));
          if (ms < 160) requestAnimationFrame(tick); else done(out);
        };
        requestAnimationFrame(tick);
      });
    }, { id: vet.id, name });
    const dir = `test-results/screen-tour/${size.name}/veteran-names`;
    await mkdir(dir, { recursive: true });
    await writeFile(`${dir}/04-unfurling.png`, Buffer.from(frames[0].split(',')[1], 'base64'));
    await shot(page, size, '05-unfurled');
  });
});

// The ceremony, played for real: pick the third perk, end the turn, and the next turn opens on the unit's new name.
for (const size of [...SIZES, PHONE]) test.describe(`naming ceremony ${size.name}`, () => {
  test.use(size.name === PHONE.name
    ? { viewport: { width: size.width, height: size.height }, hasTouch: true, isMobile: true, promotions: 'show' }
    : { viewport: { width: size.width, height: size.height }, promotions: 'show' });

  test('a veteran earns its name', async ({ page }) => {
    const s = improvementCity({ techs: ['Mathematics', 'IronWorking'] });
    s.players[0].faction = 'Athens'; s.players[0].name = 'Athens'; s.cities[0].name = 'Athens';
    s.units = s.units.filter((u) => u.owner !== 0);
    // A rival city a few tiles off: the veteran's battles were fought near it.
    const rival = keepAliveCity(s, 1, ring(s.cities[0].pos, 6)[4]);
    rival.name = 'Amyclae';
    // Both empires keep an original capital, so the turn ends with no capitals victory.
    s.cities[0].originalCapital = true;
    const vet = spawnUnit(s, 0, 'Spearman', ring(s.cities[0].pos, 1)[1], false);
    vet.xp = 90; vet.promotions = ['Bulwark', 'HoldTheLine'];
    vet.record = { battles: 6, kills: 3, site: ring(rival.pos, 1)[0] };
    refreshVision(s);
    // Its battles were fought in sight of Amyclae: the empire has seen the city (a name only uses cities it knows).
    const at = tileIndex(rival.pos, s.width, s.height);
    s.players[0].explored[at] = 1;
    s.knownCities = { ...s.knownCities, [s.players[0].team]: { ...s.knownCities?.[s.players[0].team], [rival.id]: rival } };
    await loadFixture(page, coreFixture(s), s.turn);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));
    await expect(page.getByTestId('promotion-modal')).toBeVisible();
    await page.getByTestId('promo-modal-choice-Stalwart').click();
    if (size.name === PHONE.name) {
      // While a unit still needs orders the phone turn bar offers only "Next"; ending early lives in the This Turn sheet.
      // The promoted unit's tray stands in the turn dock's place: × brings the dock, and This Turn, back.
      await page.locator('.left-dock .phone-sheet-close').click();
      await page.getByRole('button', { name: 'This Turn', exact: true }).click();
      await page.getByTestId('phone-end-anyway').click();
      const dialog = page.getByRole('dialog', { name: 'End turn with decisions pending?' });
      if (await dialog.isVisible().catch(() => false)) await dialog.getByRole('button', { name: 'End turn anyway', exact: true }).click();
    } else await endPlanning(page);
    await expect.poll(async () => {
      const d = page.getByRole('dialog', { name: 'End turn with decisions pending?' });
      if (await d.isVisible().catch(() => false)) await d.getByRole('button', { name: 'End turn anyway', exact: true }).click();
      return page.getByTestId('turn-number').textContent();
    }, { timeout: 30_000 }).toBe(String(s.turn + 1));

    const ceremony = page.getByTestId('naming-ceremony');
    await expect(ceremony).toBeVisible({ timeout: 15_000 });
    await expect(page.getByTestId('naming-name')).toHaveText('Tridents of Amyclae');
    await expect(page.getByTestId('naming-story')).toHaveText('Named for the enemies it destroyed near Amyclae.');
    await page.waitForTimeout(900);
    await shot(page, size as unknown as Size, '06-naming-ceremony');

    // Keyboard: Return on Rename opens the form (never closes the ceremony); Esc cancels it.
    await expect(page.getByTestId('naming-continue')).toBeFocused();
    await page.keyboard.press('Shift+Tab');
    await expect(page.getByTestId('naming-rename')).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(page.getByTestId('naming-rename-input')).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(ceremony).toBeVisible();
    await expect(page.getByTestId('naming-name')).toHaveText('Tridents of Amyclae');
    await page.getByTestId('naming-rename').click();
    await page.getByTestId('naming-rename-input').fill('The Iron Wall');
    await shot(page, size as unknown as Size, '07-naming-rename');
    // Return on Save name saves the name and keeps the ceremony open.
    await page.getByTestId('naming-rename-save').focus();
    await page.keyboard.press('Enter');
    await expect(ceremony).toBeVisible();
    await expect(page.getByTestId('naming-name')).toHaveText('The Iron Wall');
    const orders = await page.evaluate(() => { const st = (window as unknown as GameWindow).legatum.getState(); return st.orders[st.seat]; });
    expect(orders).toContainEqual({ type: 'RenameUnit', unit: vet.id, name: 'The Iron Wall' });

    await page.getByTestId('naming-continue').click();
    await expect(ceremony).toHaveCount(0);
    // gate-allow: PhoneSheet still renders the peek grip for manual expansion. Only the advisor stopped clicking it.
    if (size.name === PHONE.name) await page.locator('.phone-sheet[data-peek] .phone-sheet-grip').click();
    await expect(page.getByTestId('unit-battle-record')).toContainText('6 battles');
    await expect(page.getByTestId('unit-battle-record')).toContainText('3 enemies destroyed');
    await page.waitForTimeout(600);
    await page.mouse.move(20, 25);
    await shot(page, size as unknown as Size, '08-named-unit-card');
  });
});
