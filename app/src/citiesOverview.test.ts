import { describe, expect, it } from 'vitest';
import { cityRows, DEFAULT_CITY_SORT, nextSort, plannedGrowth, sortRows, type CityRow } from './citiesOverview';
import { FixtureClient } from './test/fixtureEngine';
import { citiesFixture } from './test/citiesFixture';
import { projectRate } from './cityProgress';
import type { Order, ProductionItem } from './types';

function fixtureView() {
  const client = new FixtureClient();
  client.load(JSON.stringify(citiesFixture()));
  return client.view(0);
}

const row = (id: number, name: string, over: Partial<CityRow> = {}): CityRow => ({
  id, name, isCapital: false, population: 3, growth: null, growthText: '3 turns', growthBad: false, foodNet: 1, food: 4, production: 5, gold: 1, science: 1,
  strength: 20, hp: 200, maxHp: 200, fort: null, strengthRule: '', build: null, idle: false, ...over,
});

describe('the rows', () => {
  it('has one row per city of yours with the numbers the city panel shows', () => {
    const view = fixtureView();
    const rows = cityRows(view, []);
    const mine = view.cities.filter((c) => c.owner === view.me);
    expect(rows.map((r) => r.id).sort()).toEqual(mine.map((c) => c.id).sort());
    for (const r of rows) {
      const c = mine.find((m) => m.id === r.id)!, d = c.detail!;
      expect([r.food, r.production, r.gold, r.science]).toEqual([d.yields.total.food, d.yields.total.production, d.yields.total.gold, d.yields.total.science]);
      expect([r.population, r.strength, r.hp]).toEqual([c.population, c.strength, c.hp]);
      expect(r.build?.turns ?? null).toBe(d.producing ? d.turns_to_complete : null);
    }
  });

  it('flags the city with nothing chosen as idle, and a pending order clears it', () => {
    const view = fixtureView();
    const geneva = view.cities.find((c) => c.name === 'Geneva')!;
    expect(cityRows(view, []).filter((r) => r.idle).map((r) => r.name)).toEqual(['Geneva']);
    const choose: Order[] = [{ type: 'SetProduction', city: geneva.id, item: { kind: 'Unit', unit: 'Scout' } }];
    const after = cityRows(view, choose).find((r) => r.name === 'Geneva')!;
    expect(after.idle).toBe(false);
    expect(after.build).toMatchObject({ pending: true, state: 'building' });
  });
});

describe('project rows (a project never finishes)', () => {
  const kinds = ['Gold', 'Science', 'Food', 'Grow'] as const;
  const withProject = (project: typeof kinds[number], production_stall: unknown = null) => {
    const view = fixtureView();
    const city = view.cities.find((c) => c.owner === view.me && c.detail?.producing)!;
    const d = city.detail!;
    d.producing = { kind: 'Project', project };
    d.production_stored = 11; d.production_cost = null; d.turns_to_complete = null; d.production_stall = production_stall as never;
    return { view, city, d };
  };
  const rowOf = (view: ReturnType<typeof fixtureView>, id: number, orders: Order[] = []) => cityRows(view, orders).find((r) => r.id === id)!;

  for (const project of kinds) {
    it(`words an active ${project} project as the city panel does, with no cost or stall`, () => {
      const { view, city, d } = withProject(project);
      const b = rowOf(view, city.id).build!;
      const faction = view.players.find((p) => p.id === city.owner)?.faction;
      expect(b.rate).toBe(projectRate(project, d.yields, faction, city.population, d));
      expect(b).toMatchObject({ turns: null, cost: 0, state: 'building' });
      expect(b.rate).not.toMatch(/stalled|\/0/);
    });

    it(`words a pending ${project} project the same way`, () => {
      const { view, city, d } = withProject(project);
      const item: ProductionItem = { kind: 'Project', project };
      d.producing = { kind: 'Unit', unit: 'Scout' };
      d.options = [...d.options.filter((o) => !(o.item.kind === 'Project')), { item, cost: 0, production_stored: 0, production_banked: 0, buy_cost: null, turns: 0, yields: d.yields } as never];
      const b = rowOf(view, city.id, [{ type: 'SetProduction', city: city.id, item }]).build!;
      expect(b).toMatchObject({ pending: true, turns: null, cost: 0 });
      expect(b.rate).toBe(projectRate(project, d.yields, view.players.find((p) => p.id === city.owner)?.faction, city.population, d));
    });
  }

  it("reads the project's amount from the core's line, taken before Science converts to Production", () => {
    // 20 Production before conversion, 40 Science converted at 50% (+20 Production): a 25% Gold project makes 5, not 10.
    const { view, city, d } = withProject('Gold');
    d.yields = {
      ...d.yields,
      total: { food: 6, production: 40, gold: 5, science: 0 },
      sources: [
        { label: 'Tiles', yields: { food: 6, production: 20, gold: 0, science: 40 } },
        { label: 'Gold project (25% of Production)', yields: { food: 0, production: 0, gold: 5, science: 0 } },
        { label: 'Science conversion: Production (50%)', yields: { food: 0, production: 20, gold: 0, science: -40 } },
      ],
    };
    expect(rowOf(view, city.id).build!.rate).toBe('+5 Gold/turn');
  });

  it('says Grow ends at growth and names the item queued after it', () => {
    const { view, city, d } = withProject('Grow');
    d.production_queue = [{ kind: 'Unit', unit: 'Scout' }];
    const b = rowOf(view, city.id).build!;
    expect(b.then).toBe('Scout');
    expect(b.rate).toMatch(/^(Grows in \d+ turns?|No surplus Food)$/);
    d.production_queue = [];
    expect(rowOf(view, city.id).build!.then).toBeUndefined();
  });

  it('keeps a real production stall on a finite build', () => {
    const view = fixtureView();
    const city = view.cities.find((c) => c.owner === view.me && c.detail?.producing)!;
    city.detail!.production_stall = { kind: 'SpawnBlocked' } as never;
    const b = rowOf(view, city.id).build!;
    expect(b.rate).toBeUndefined();
    expect(b.turns).toBeNull();
  });
});

describe('sorting', () => {
  const rows = [row(1, 'Bern', { production: 12, population: 6 }), row(2, 'Zurich', { production: 7, population: 4 }), row(3, 'Basel', { production: 12, population: 7 })];
  it('opens on Production, highest first, and breaks a tie by name', () => {
    expect(sortRows(rows, DEFAULT_CITY_SORT).map((r) => r.name)).toEqual(['Basel', 'Bern', 'Zurich']);
  });
  it('sorts any column, either way', () => {
    expect(sortRows(rows, { key: 'population', dir: 'desc' }).map((r) => r.name)).toEqual(['Basel', 'Bern', 'Zurich']);
    expect(sortRows(rows, { key: 'population', dir: 'asc' }).map((r) => r.name)).toEqual(['Zurich', 'Bern', 'Basel']);
    expect(sortRows(rows, { key: 'name', dir: 'asc' }).map((r) => r.name)).toEqual(['Basel', 'Bern', 'Zurich']);
    expect(sortRows(rows, { key: 'name', dir: 'desc' }).map((r) => r.name)).toEqual(['Zurich', 'Bern', 'Basel']);
  });
  it('puts idle cities first, then the nearest to finishing, then waiting ones, when sorting by what is building', () => {
    const build = (turns: number | null) => ({ item: { kind: 'Unit' as const, unit: 'Scout' as const }, name: 'Scout', stored: 0, cost: 30, turns, state: turns === null ? 'waiting' as const : 'building' as const, pending: false });
    const list = [row(1, 'A', { build: build(9) }), row(2, 'B', { build: build(null) }), row(3, 'C', { idle: true }), row(4, 'D', { build: build(2) })];
    expect(sortRows(list, { key: 'build', dir: 'asc' }).map((r) => r.name)).toEqual(['C', 'D', 'A', 'B']);
  });
  it('flips a column on a second click, and starts each new one in its natural direction', () => {
    expect(nextSort({ key: 'production', dir: 'desc' }, 'production')).toEqual({ key: 'production', dir: 'asc' });
    expect(nextSort({ key: 'production', dir: 'desc' }, 'name')).toEqual({ key: 'name', dir: 'asc' });
    expect(nextSort({ key: 'name', dir: 'asc' }, 'gold')).toEqual({ key: 'gold', dir: 'desc' });
    expect(nextSort({ key: 'gold', dir: 'desc' }, 'build')).toEqual({ key: 'build', dir: 'asc' });
  });
});

describe('the Inca Food Tribute', () => {
  it('names the Tribute instead of "Not growing" for a city whose surplus goes to it', () => {
    const view = fixtureView();
    const plain = cityRows(view, []);
    const me = view.players.find((p) => p.id === view.me)!;
    me.food_tribute = { era: 2, price: 320, paid: 0 };
    const paying = cityRows(view, []);
    paying.forEach((r, i) => {
      const before = plain[i];
      if (r.growth?.state !== 'resisting' && r.growth?.state !== 'starving' && r.growth?.state !== 'shortage') expect(r.growthText).toBe('Tribute');
      else expect(r.growthText).toBe(before.growthText);
    });
    expect(paying.some((r) => r.growthText === 'Tribute')).toBe(true);
  });
});

describe('the Inca Food Tribute with a pending build', () => {
  it('forecasts no growth for a previewed build, even with Food banked past the threshold', () => {
    const view = fixtureView();
    const geneva = view.cities.find((c) => c.name === 'Geneva')!;
    geneva.detail!.food_stored = geneva.detail!.growth_threshold + 5;
    const choose: Order[] = [{ type: 'SetProduction', city: geneva.id, item: { kind: 'Unit', unit: 'Scout' } }];
    expect(cityRows(view, choose).find((r) => r.name === 'Geneva')!.growth?.state).toBe('growing');
    view.players.find((p) => p.id === view.me)!.food_tribute = { era: 2, price: 320, paid: 0 };
    const paying = cityRows(view, choose).find((r) => r.name === 'Geneva')!;
    expect(paying.growth?.state).not.toBe('growing');
  });
});

it('says what a building Egyptian city does with its surplus Food, as its panel does', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Egypt', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const city = client.debugState().cities.find((c) => c.owner === 0)!;
  city.producing = { kind: 'Building', building: 'Granary' };
  city.food = 0;
  const text = () => cityRows(client.view(0), []).find((r) => r.id === city.id)!.growthText;
  expect(text()).toBe('Food builds instead');
  // The Royal Tomb takes the Food, not the build.
  client.debugState().players[0].tombWork = true;
  expect(text()).toBe('Paused');
  // A Pause ordered this turn gives the Food back to the build.
  const row = cityRows(client.view(0), [{ type: 'Action', action: { action: 'Tomb', build: false } }]).find((r) => r.id === city.id)!;
  expect(row.growthText).toBe('Food builds instead');
});

describe('a Royal Tomb order given this turn', () => {
  const tombOrder = (build: boolean): Order => ({ type: 'Action', action: { action: 'Tomb', build } });
  const egypt = async () => {
    const client = new FixtureClient();
    await client.newGame(await client.standardSetup('42', 'Egypt', 'India', 'Ada', 'Bo'));
    client.endTurn({});
    const city = client.debugState().cities.find((c) => c.owner === 0)!;
    city.producing = null;
    city.food = 0;
    const plan = (orders: Order[]) => {
      const view = client.view(0);
      return plannedGrowth(view, view.cities.find((c) => c.id === city.id)!, orders);
    };
    return { client, city, plan };
  };

  it('a Build stops growth in a city with nothing queued, and the engine agrees', async () => {
    const { client, city, plan } = await egypt();
    expect(plan([]).growth?.state).toBe('growing');
    const ordered = plan([tombOrder(true)]);
    expect(ordered.growth?.state).toBe('stagnant');
    expect(ordered.taken?.word).toBe('Paused');
    client.debugState().players[0].tombWork = true;
    expect(plan([]).growth).toEqual(ordered.growth);
    expect(city.food).toBe(0);
  });

  it('a Pause gives the Food and the build back: the forecast is the one the city has without the tomb', async () => {
    const { client, city, plan } = await egypt();
    for (const producing of [null, { kind: 'Building' as const, building: 'Granary' as const }]) {
      city.producing = producing;
      client.debugState().players[0].tombWork = false;
      const free = plan([]);
      client.debugState().players[0].tombWork = true;
      const paused = plan([tombOrder(false)]);
      expect(paused.growth).toEqual(free.growth);
      expect(paused.planned.total).toEqual(free.planned.total);
      expect(paused.turns).toBe(free.turns);
    }
  });
});

it('says Paused for a city being razed, whatever else would take its Food', () => {
  const view = fixtureView();
  const city = view.cities.find((c) => c.name === 'Geneva')!;
  view.players.find((p) => p.id === view.me)!.food_tribute = { era: 2, price: 320, paid: 0 };
  const text = (orders: Order[]) => cityRows(view, orders).find((r) => r.id === city.id)!.growthText;
  expect(text([])).toBe('Tribute');
  expect(text([{ type: 'Raze', city: city.id, razing: true }])).toBe('Paused');
});
