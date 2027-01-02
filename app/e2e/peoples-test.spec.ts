import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { dismissInterstitials } from './turnActions';
import type { useGame } from '../src/store';
type GameWindow = Window & { legatum: typeof useGame };

// The setup option "New rules for peoples" (#5298, #5296): chosen in the setup, then read on the city panels.
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`New rules for peoples reach the game and the city panels at ${size.width}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.locator('details.lobby-advanced summary').click();
    const toggle = page.getByTestId('beta-toggle-peoples').locator('input');
    await expect(toggle).not.toBeChecked();
    await toggle.check();
    await expect(toggle).toBeChecked();
    await page.getByTestId('beta-toggle-peoples').scrollIntoViewIfNeeded();
    await page.screenshot({ path: info.outputPath('setup.png') });

    await page.locator('.faction-current').first().click();
    for (const people of ['Byzantium', 'Russia']) {
      await page.locator(`dialog[open] button[data-faction="${people}"]`).click();
      await expect(page.locator('dialog[open]').getByTestId('faction-sheet')).toHaveAttribute('data-faction', people);
      await page.screenshot({ path: info.outputPath(`sheet-${people}.png`) });
    }
    await page.locator('dialog[open] button[data-faction="Byzantium"]').click();
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: /^Start game/ }).click();
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().views?.[0]?.rule_experiments?.peoples_test)).toBe(true);
    await dismissInterstitials(page);

    // A second and a third city beside the capital, founded by the engine.
    const { far, save, turn, towns, capital } = await page.evaluate(() => {
      const client = (window as unknown as GameWindow).legatum.getState().client!;
      const raw = client.save().replace(/([:,[]\s*)(-?\d{16,})(?=\s*[,\]}])/g, '$1"__n$2"');
      const state = JSON.parse(raw);
      delete state.archive;
      const view = client.view(0);
      const home = view.cities.find((c) => c.is_capital && c.owner === 0)!;
      const scout = Object.values(state.units as Record<string, { owner: number; kind: string }>).find((u) => u.owner === 0)!;
      const far = (a: { q: number; r: number }, b: { q: number; r: number }) => (Math.abs(a.q - b.q) + Math.abs(a.r - b.r) + Math.abs(a.q + a.r - b.q - b.r)) / 2;
      const sites: { q: number; r: number }[] = [];
      for (let dq = -6; dq <= 6; dq++) for (let dr = -6; dr <= 6; dr++) {
        const pos = { q: home.pos.q + dq, r: home.pos.r + dr };
        if (sites.length === 2 || far(pos, home.pos) < 4 || far(pos, home.pos) > 6 || sites.some((s) => far(s, pos) < 4)) continue;
        const tile = state.map.tiles[pos.r * state.map.width + pos.q + Math.floor(pos.r / 2)];
        if (!tile || !['Grassland', 'Plains'].includes(tile.terrain) || tile.resource || tile.landmark || tile.owner_city) continue;
        sites.push(pos);
      }
      const pack = () => JSON.stringify(state).replace(/"__n(-?\d+)"/g, '$1');
      // A strip of land out to five tiles from the capital, on whichever side is free.
      const along = (q: number, r: number, n: number) => ({ q: home.pos.q + q * n, r: home.pos.r + r * n });
      const tileAt = (pos: { q: number; r: number }) => state.map.tiles[pos.r * state.map.width + pos.q + Math.floor(pos.r / 2)];
      const strip = [[1, 0], [-1, 0], [0, 1], [0, -1], [1, -1], [-1, 1]].map(([q, r]) => [2, 3, 4, 5].map((n) => along(q!, r!, n)))
        .find((hexes) => hexes.every((h) => tileAt(h) && tileAt(h).owner == null && !sites.some((s) => far(s, h) < 2)))!;
      for (const h of strip) Object.assign(tileAt(h), { owner: 0, city: home.id });
      const settlers = sites.map((pos) => {
        const id = ++state.next_unit_id;
        state.units[id] = { ...scout, id, kind: 'Settler', pos };
        return id;
      });
      client.load(pack());
      client.endTurn({ 0: settlers.map((unit) => ({ type: 'FoundCity', unit })) });
      for (let i = 0; i < 12; i++) client.endTurn({ 0: [] });
      const mine = client.view(0).cities.filter((c) => c.owner === 0);
      return { far: strip[3]!, save: client.save(), turn: client.view(0).turn, capital: home.id, towns: mine.filter((c) => c.id !== home.id).map((c) => c.id) };
    });
    expect(towns.length).toBeGreaterThan(0);
    await openGame(page, save, { turn, waitTurn: false });
    await dismissInterstitials(page);
    const open = (id: number) => page.evaluate((id) => {
      const game = (window as unknown as GameWindow).legatum.getState();
      game.set({ techOpen: false });
      game.select({ kind: 'city', id }, true);
    }, id);
    await open(towns[0]!);
    await expect(page.getByTestId('city-supply')).toContainText(/^Sends \d+ Production and \d+ Food to /);
    await page.screenshot({ path: info.outputPath('town.png') });
    await open(capital);
    await expect(page.getByTestId('city-supply')).toContainText(/^Receives \d+ Production and \d+ Food from /);
    await page.screenshot({ path: info.outputPath('capital.png') });
    // It works the tile five away, and says so.
    const works = await page.evaluate(([id, far]) => {
      const city = (window as unknown as GameWindow).legatum.getState().views![0]!.cities.find((c) => c.id === id)!;
      return city.detail!.yields.worked.some((h) => h.q === far.q && h.r === far.r);
    }, [capital, far] as const);
    expect(works).toBe(true);
    await page.getByTestId('city-tiles').click();
    await expect(page.locator('.cp-territory')).toContainText('within 5 tiles');
    await page.locator('.cp-territory').scrollIntoViewIfNeeded();
    await page.screenshot({ path: info.outputPath('reach.png') });
  });
}
