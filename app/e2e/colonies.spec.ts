import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { dismissInterstitials } from './turnActions';
import type { useGame } from '../src/store';
type GameWindow = Window & {
  legatum: typeof useGame;
  legatumMap: { terrain: { renders: number; missing: number }; camera: { zoom: number }; redraw(): void };
};

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`Colonies beta opens the eastern frontier and keeps production automatic at ${size.width}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await page.emulateMedia({ reducedMotion: 'reduce' });
    const terrainReady = () => page.waitForFunction(() => {
      const stats = (window as unknown as GameWindow).legatumMap?.terrain;
      return stats?.renders > 0 && stats.missing === 0;
    });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.locator('details.lobby-advanced summary').click();
    const toggle = page.getByTestId('beta-toggle-colonies').locator('input');
    await expect(toggle).not.toBeChecked();
    await toggle.check();
    await expect(toggle).toBeChecked();
    await page.screenshot({ path: info.outputPath('setup.png') });
    await page.getByRole('button', { name: /^Start game/ }).click();
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().views?.[0]?.research.ocean_tech)).toBe('Banking');
    await dismissInterstitials(page);
    await terrainReady();
    await page.screenshot({ path: info.outputPath('home.png') });

    await page.locator('.topbar .research-chip').click();
    const card = page.locator('.tree-node[data-tech="Banking"]');
    await card.scrollIntoViewIfNeeded();
    await card.click();
    await expect(page.locator('.tree-inspector')).toContainText('cross Ocean');
    await page.screenshot({ path: info.outputPath('research.png') });

    // Move a starting unit into the deep-water gap on this generated map.
    const save = await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().client!.save());
    const state = JSON.parse(save.replace(/([:,[]\s*)(-?\d{16,})(?=\s*[,\]}])/g, '$1"__n$2"'));
    delete state.archive;
    const scout = Object.values(state.units as Record<string, { id: number; owner: number; pos: { q: number; r: number } }>).find(u => u.owner === 0)!;
    const r = Math.floor(state.map.height / 2);
    scout.pos = { q: state.map.width - 19 - Math.floor(r / 2), r };
    state.players[0].techs.push('Sailing', 'Banking');
    await openGame(page, JSON.stringify(state).replace(/"__n(-?\d+)"/g, '$1'), { turn: state.turn, waitTurn: false });
    await dismissInterstitials(page);
    await page.evaluate(id => {
      const game = (window as unknown as GameWindow).legatum.getState();
      game.set({ techOpen: false });
      game.select({ kind: 'unit', id }, true);
    }, scout.id);
    await expect(page.getByTestId('embarked-note')).toContainText('Embarked on Ocean');
    await terrainReady();
    await page.screenshot({ path: info.outputPath('ocean.png') });

    // Place a regular Settler on the generated landmass, then let the live
    // engine resolve founding and select a build before inspecting the card.
    const unit = ++state.next_unit_id;
    const pos = { q: state.map.width - 10 - Math.floor(r / 2), r };
    state.units[unit] = { ...scout, id: unit, kind: 'Settler', pos };
    const gameSave = JSON.stringify(state).replace(/"__n(-?\d+)"/g, '$1');
    const town = await page.evaluate(({ gameSave, unit }) => {
      const client = (window as unknown as GameWindow).legatum.getState().client!;
      client.load(gameSave);
      client.endTurn({ 0: [{ type: 'FoundCity', unit }] });
      const town = client.view(0).cities.find(c => c.detail?.colony);
      return { id: town?.id, save: client.save() };
    }, { gameSave, unit });
    expect(town.id).toBeDefined();
    await openGame(page, town.save, { turn: 2, waitTurn: false });
    await dismissInterstitials(page);
    await page.evaluate((id) => {
      const game = (window as unknown as GameWindow).legatum.getState();
      game.set({ techOpen: false });
      game.select({ kind: 'city', id }, true);
    }, town.id!);
    await expect(page.getByTestId('colony-status')).toContainText('Automatic development');
    await expect(page.getByTestId('production-queue')).toHaveCount(0);
    await expect(page.locator('.cp-now-name')).toBeVisible();
    await terrainReady();
    await page.screenshot({ path: info.outputPath('colony.png') });
    await page.evaluate(() => {
      const map = (window as unknown as GameWindow).legatumMap;
      map.camera.zoom = 0.6;
      map.redraw();
    });
    await terrainReady();
    await page.screenshot({ path: info.outputPath('frontier.png') });
  });
}
