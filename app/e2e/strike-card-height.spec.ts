// The tallest strike forecast (#2539): a hurt Jet Bomber on a hurt, walled, garrisoned city with a long name. The card
// clips what does not fit, so its last line must still be inside it at 1000x600.
import { mkdir } from 'node:fs/promises';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { refreshVision, spawnUnit } from '../src/test/fixtureEngine';
import { siegeFixture } from '../src/test/siegeFixture';
import type { GameWindow } from './tour/helpers';

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`a Jet Bomber's forecast on a walled, garrisoned city fits at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    const setup = siegeFixture({ approach: true });
    const f = setup.fixture;
    f.players[0].techs.push('Flight', 'AirPower', 'JetEngines');
    const foe = f.cities.find((c) => c.id === setup.walled)!;
    foe.name = 'Thessalonica';
    foe.hp = 150;
    spawnUnit(f, foe.owner, 'Spearman', foe.pos, false);
    refreshVision(f);
    // The save holds u64 bitsets that JSON.parse would round, so the hangar is added as text.
    const aircraft = JSON.stringify([{ id: 900, kind: 'JetBomber', city: setup.own, hp: 60 }]);
    const game = coreFixture(f).replace(/"next_unit_id":\d+/, '"next_unit_id":910').replace(/^\{/, `{"aircraft":${aircraft},`);
    await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
    await page.addInitScript((g) => {
      if (!location.protocol.startsWith('http')) return;
      localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 2, names: ['Ada'], savedAt: new Date().toISOString(), game: g }));
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    }, game);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.locator('.loading-screen')).toHaveCount(0);
    await expect(page.getByTestId('turn-number')).toHaveText('2');

    await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); s.set({ techOpen: false }); s.select({ kind: 'air', id: 900 }, true); });
    await page.getByTestId('air-wing').getByRole('button', { name: /^Strike/ }).click();
    const card = page.locator('.forecast');
    // The pointer can land while the camera still glides, so aim again until the card shows.
    await expect.poll(async () => {
      const at = await page.evaluate((id) => {
        const w = window as unknown as GameWindow & { legatumMap: { toScreen(h: { q: number; r: number }): { x: number; y: number } } };
        const s = w.legatum.getState();
        const p = w.legatumMap.toScreen(s.views![s.seat].cities.find((c) => c.id === id)!.pos);
        const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        return { x: p.x + b.left, y: p.y + b.top };
      }, foe.id);
      await page.mouse.move(at.x + 3, at.y + 3);
      await page.mouse.move(at.x, at.y, { steps: 3 });
      return card.isVisible();
    }, { intervals: [500, 1000, 1000, 2000] }).toBe(true);

    await expect(card).toContainText('Spearman garrison');
    await expect(card).toContainText("Thessalonica's Walls lose");
    await page.waitForTimeout(200);
    const out = 'test-results/strike-card-height';
    await mkdir(out, { recursive: true });
    await page.screenshot({ path: `${out}/${size.width}.png` });
    const fit = await card.evaluate((el) => ({ content: el.scrollHeight, room: el.clientHeight }));
    expect(fit.content).toBeLessThanOrEqual(fit.room + 1);
  });
}
