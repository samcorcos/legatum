import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { setMapSeed } from './mapSeed';
import { dismissInterstitials } from './turnActions';
import type { useGame } from '../src/store';
type GameWindow = Window & { legatum: typeof useGame };

/** The maps are random, so an empire at war may offer peace over the panel being read. */
async function setPeaceOffersAside(page: Page) {
  const talks = page.getByTestId('peace-talks');
  await page.addLocatorHandler(talks, () => talks.getByRole('button', { name: 'Decide later' }).click());
}

// The setup option "New rules for peoples" (#5298, #5296): chosen in the setup, then read on the city panels.
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`New rules for peoples reach the game and the city panels at ${size.width}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await setPeaceOffersAside(page);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await setMapSeed(page, '424242');
    const toggle = page.getByTestId('beta-toggle-peoples').locator('input');
    await expect(toggle).not.toBeChecked();
    await toggle.check();
    await expect(toggle).toBeChecked();
    await page.getByTestId('beta-toggle-peoples').scrollIntoViewIfNeeded();
    await page.screenshot({ path: info.outputPath('setup.png') });

    await page.locator('.faction-current').first().click();
    for (const people of ['Byzantium', 'Celts', 'Russia']) {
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

// Russia's Conscript (#5308): two for one price, read on the faction sheet, the city panel, the unit's card and the Guide.
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`Russia trains Conscripts two at a time at ${size.width}`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await setPeaceOffersAside(page);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.locator('details.lobby-advanced summary').click();
    await page.getByTestId('beta-toggle-peoples').locator('input').check();
    await page.locator('.faction-current').first().click();
    await page.locator('dialog[open] button[data-faction="Russia"]').click();
    const sheet = page.locator('dialog[open]').getByTestId('faction-sheet');
    await expect(sheet).toHaveAttribute('data-faction', 'Russia');
    await expect(sheet).toContainText('Conscript');
    await expect(sheet).not.toContainText('Cossack');
    await sheet.locator('.fs-pieces-band').scrollIntoViewIfNeeded();
    await page.screenshot({ path: info.outputPath('conscript-sheet.png') });
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: /^Start game/ }).click();
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().views?.[0]?.rule_experiments?.peoples_test)).toBe(true);
    await dismissInterstitials(page);

    // The same game with Pike and Shot, a city of 6, Gold and materials for two lots of two.
    const { save, turn, capital } = await page.evaluate(() => {
      const client = (window as unknown as GameWindow).legatum.getState().client!;
      const raw = client.save().replace(/([:,[]\s*)(-?\d{16,})(?=\s*[,\]}])/g, '$1"__n$2"');
      const state = JSON.parse(raw);
      delete state.archive;
      const me = state.players[0], home = client.view(0).cities.find((c) => c.is_capital && c.owner === 0)!;
      me.techs = [...new Set([...me.techs, 'PikeAndShot'])].sort();
      me.gold = 2000;
      me.stock = { ...me.stock, Munitions: 60, Niter: 60 };
      state.cities[home.id].population = 6;
      return { save: JSON.stringify(state).replace(/"__n(-?\d+)"/g, '$1'), turn: client.view(0).turn, capital: home.id };
    });
    await openGame(page, save, { turn, waitTurn: false });
    await dismissInterstitials(page);
    const select = (kind: 'city' | 'unit', id: number) => page.evaluate(([kind, id]) => {
      const game = (window as unknown as GameWindow).legatum.getState();
      game.set({ techOpen: false });
      game.select({ kind, id }, true);
    }, [kind, id] as const);
    await select('city', capital);
    const row = page.locator('.production-choice[data-item="u:Musketman"]');
    await expect(row).toContainText('Conscript');
    await expect(row).toContainText('One build or purchase gives two');
    await expect(row.getByTestId('conscription-pop-cost')).toContainText('−2 pop');
    await row.scrollIntoViewIfNeeded();
    await page.screenshot({ path: info.outputPath('conscript-row.png') });
    await row.locator('button.prod').hover();
    await page.waitForTimeout(700);
    await page.screenshot({ path: info.outputPath('conscript-row-details.png') });
    await row.locator('.btn-buy').hover();
    await page.waitForTimeout(700);
    await page.screenshot({ path: info.outputPath('conscript-buy.png') });
    await row.locator('.btn-buy').click();
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().toggleReady(0));
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().views?.[0]?.turn)).toBe(turn + 1);
    await page.waitForTimeout(1500);
    await page.screenshot({ path: info.outputPath('conscript-bought.png') });
    await dismissInterstitials(page);
    const soldiers = await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().views![0]!.units.filter((u) => u.owner === 0 && u.kind === 'Musketman').map((u) => u.id));
    expect(soldiers).toHaveLength(2);
    await select('unit', soldiers[0]!);
    await expect(async () => {
      await dismissInterstitials(page);
      const first = page.getByRole('button', { name: /^Continue/ });
      if (await first.isVisible()) await first.click();
      await expect(first).toHaveCount(0);
    }).toPass();
    await expect(page.locator('body')).toContainText('Conscript');
    await page.screenshot({ path: info.outputPath('conscript-unit.png') });
  });
}
