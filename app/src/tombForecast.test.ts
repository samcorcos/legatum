import { expect, it } from 'vitest';
import { cityAfterTombOrder } from './tombForecast';
import { FixtureClient } from './test/fixtureEngine';
import type { CityView, Order, ProductionItem } from './types';

const order = (build: boolean): Order => ({ type: 'Action', action: { action: 'Tomb', build } });
const numbers = (c: CityView) => {
  const d = c.detail!;
  return {
    yields: d.yields, idle: d.idle_yields, grow: d.turns_to_grow, starve: d.turns_to_starve, complete: d.turns_to_complete, rate: d.building_rate,
    options: d.options.map((o) => [JSON.stringify(o.item), o.yields, o.turns]),
  };
};
const BUILDS: (ProductionItem | null)[] = [
  null, { kind: 'Building', building: 'Granary' }, { kind: 'Unit', unit: 'Settler' }, { kind: 'Unit', unit: 'Scout' }, { kind: 'Project', project: 'Grow' },
];

it('matches the engine\'s own forecast for a Build and a Pause, whatever the city makes', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Egypt', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const state = client.debugState(), city = state.cities.find((c) => c.owner === 0)!;
  const at = (work: boolean) => {
    state.players[0].tombWork = work;
    const view = client.view(0);
    return { view, city: view.cities.find((c) => c.id === city.id)! };
  };
  for (const producing of BUILDS) for (const population of [1, 3]) for (const food of [0, 500]) for (const resistance of [0, 2]) {
    Object.assign(city, { producing, population, food, resistance });
    const off = at(false), on = at(true);
    const label = JSON.stringify({ producing, population, food, resistance });
    expect(numbers(cityAfterTombOrder(off.view, off.city, [order(true)])), `Build ${label}`).toEqual(numbers(on.city));
    expect(numbers(cityAfterTombOrder(on.view, on.city, [order(false)])), `Pause ${label}`).toEqual(numbers(off.city));
    expect(cityAfterTombOrder(on.view, on.city, [])).toBe(on.city);
  }
}, 30_000);
