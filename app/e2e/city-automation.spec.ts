import type { useGame } from '../src/store';
import { AUTOMATION_NO_CHOICE } from '../src/automation';
import { coreFixture } from '../src/test/coreFixture';
import { wallsFixture } from '../src/test/wallsFixture';
import { test, expect } from './fixtures';
import { endPlanning } from './turnActions';

type GameWindow = Window & { legatum: typeof useGame };

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`two automated cities each pick an economic build at ${size.width}x${size.height}`, async ({ page }) => {
    const { fixture, own, walled } = wallsFixture();
    const second = fixture.cities.find((c) => c.id === walled)!;
    second.owner = 0;
    second.founder = 0;
    second.isCapital = false;
    second.producing = null;
    second.productionQueue = [];
    second.prod = 0;
    for (let i = 0; i < fixture.tileCity.length; i++) if (fixture.tileCity[i] === walled) fixture.owner[i] = 0;
    const first = fixture.cities.find((c) => c.id === own)!;
    first.producing = null;
    first.productionQueue = [];
    first.prod = 0;
    fixture.players[0].techs.push('Writing', 'Currency');
    for (const player of fixture.players.slice(1)) { player.isHuman = false; fixture.setup.players[player.id].is_human = false; }
    for (const relation of fixture.diplomacy!.relations) relation.state = 'Peace';
    const startingTurn = fixture.turn;
    await page.setViewportSize(size);
    await page.addInitScript(({ game, turn }) => {
      if (!location.protocol.startsWith('http')) return;
      localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn, names: ['Ada'], savedAt: new Date().toISOString(), game }));
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    }, { game: coreFixture(fixture), turn: startingTurn });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText(String(startingTurn));
    // One Automate toggle per city (no focus picker): automation develops the economy.
    for (const id of [own, walled]) {
      await page.evaluate((city) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id: city }, true), id);
      const toggle = page.getByRole('button', { name: /^Automate / });
      await toggle.click();
      await expect(toggle).toHaveAttribute('aria-pressed', 'true');
    }
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText(String(startingTurn + 1));
    const cities = await page.evaluate((ids) => {
      const state = (window as unknown as GameWindow).legatum.getState();
      return ids.map((id) => state.views![state.seat].cities.find((city) => city.id === id)?.detail);
    }, [own, walled]);
    expect(cities[0]?.build_automation).toBe('Economy');
    expect(cities[1]?.build_automation).toBe('Economy');
    expect(cities.every((city) => city?.producing)).toBe(true);
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText(String(startingTurn + 2));
    const queues = await page.evaluate((ids) => {
      const state = (window as unknown as GameWindow).legatum.getState();
      return ids.map((id) => state.views![state.seat].cities.find((city) => city.id === id)?.detail?.producing);
    }, [own, walled]);
    expect(queues.every(Boolean)).toBe(true);
  });
}

test('Ready returns an unchosen delegated city to Choose production', async ({ page }) => {
  const { fixture, own } = wallsFixture();
  const city = fixture.cities.find((c) => c.id === own)!;
  city.producing = null;
  city.productionQueue = [];
  city.prod = 0;
  for (const player of fixture.players.slice(1)) { player.isHuman = false; fixture.setup.players[player.id].is_human = false; }
  for (const relation of fixture.diplomacy!.relations) relation.state = 'Peace';
  await page.setViewportSize({ width: 1000, height: 600 });
  await page.addInitScript(({ game, turn }) => {
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn, names: ['Explorer'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, { game: coreFixture(fixture), turn: fixture.turn });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText(String(fixture.turn));
  await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), own);
  await page.getByRole('button', { name: /^Automate / }).click();
  await page.evaluate((id) => {
    const store = (window as unknown as GameWindow).legatum;
    const s = store.getState();
    const view = s.views![s.seat];
    store.setState({ views: [{ ...view, cities: view.cities.map((c) => c.id === id ? { ...c, detail: { ...c.detail!, options: c.detail!.options.filter((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman') } } : c) }] });
  }, own);
  await endPlanning(page);
  await expect(page.getByTestId('turn-number')).toHaveText(String(fixture.turn));
  await expect(page.locator('.seatbar .cta.todo')).toContainText('Choose production');
  await expect(page.locator('.seatbar .cta.todo')).toContainText(AUTOMATION_NO_CHOICE);
  await expect(page.locator('.city-panel .production-warning')).toContainText('Choose this turn');
  const state = await page.evaluate((id) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    return { ready: s.ready[0], focus: s.orders[0].flatMap((o) => o.type === 'SetCityAutomation' && o.city === id ? [o.focus] : [])[0] };
  }, own);
  expect(state).toEqual({ ready: false, focus: 'Economy' });
});
