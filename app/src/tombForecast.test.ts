import { expect, it } from 'vitest';
import { cityAfterTombOrder, unlockAfterTombOrder } from './tombForecast';
import { whereToBuild } from './whereToBuild';
import { FixtureClient, beginGreatDeed } from './test/fixtureEngine';
import type { CityView, Order, PlayerView, ProductionItem } from './types';

const order = (build: boolean): Order => ({ type: 'Action', action: { action: 'Tomb', build } });
const numbers = (c: CityView) => {
  const d = c.detail!;
  return {
    yields: d.yields, idle: d.idle_yields, grow: d.turns_to_grow, starve: d.turns_to_starve, complete: d.turns_to_complete, rate: d.building_rate,
    options: d.options.map((o) => [JSON.stringify(o.item), o.yields, o.turns]),
  };
};
/** Every technology's build forecasts, without the growth counts (the core walks those turn by turn). */
const quotes = (unlocks: PlayerView['research']['unlocks']) => unlocks.map((u) => [JSON.stringify(u.item), u.cities?.map((c) => [c.city, c.blocker, c.build_turns, c.yields_after, c.food_surplus_after])]);
/** "Where to build" for every item the view names: what its cities can make now, and what research will bring. */
const sites = (view: PlayerView, orders: Order[]) => [...view.cities.flatMap((c) => c.detail?.options.map((o) => o.item) ?? []), ...view.research.unlocks.map((u) => u.item)]
  .map((item) => [JSON.stringify(item), whereToBuild(view, item, orders).sites.map((s) => [s.cityId, s.state, s.turns, s.reason])]);
const BUILDS: (ProductionItem | null)[] = [
  null, { kind: 'Building', building: 'Granary' }, { kind: 'Unit', unit: 'Settler' }, { kind: 'Unit', unit: 'Scout' }, { kind: 'Project', project: 'Grow' },
];

it('matches the engine\'s own forecast for a Build and a Pause, whatever the city makes', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Egypt', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  beginGreatDeed(client.debugState(), 0);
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
    const restated = (from: PlayerView, build: boolean) => from.research.unlocks.map((u) => unlockAfterTombOrder(from, [order(build)], u));
    expect(quotes(restated(off.view, true)), `Build, technologies ${label}`).toEqual(quotes(on.view.research.unlocks));
    expect(quotes(restated(on.view, false)), `Pause, technologies ${label}`).toEqual(quotes(off.view.research.unlocks));
    expect(sites(off.view, [order(true)]), `Build, where to build ${label}`).toEqual(sites(on.view, []));
    expect(sites(on.view, [order(false)]), `Pause, where to build ${label}`).toEqual(sites(off.view, []));
    expect(unlockAfterTombOrder(on.view, [], on.view.research.unlocks[0])).toBe(on.view.research.unlocks[0]);
  }
}, 30_000);
