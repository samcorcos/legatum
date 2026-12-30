import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import type { GameClient } from '../client';
import { itemKey, sameItem, TECHS, treeTechs } from '../data';
import { fromOffset, neighbors } from '../hex';
import { FixtureClient, beginWonder } from '../test/fixtureEngine';
import { idxOf } from '../test/fixtureEngine';
import { createState, makeStandardSetup, spawnUnit } from '../test/fixtureEngine';
import type { MCity } from '../test/fixtureState';
import { RemoteClient } from '../remote';
import { coreFixture } from '../test/coreFixture';
import { FakeSocket } from '../test/fakeSocket';
import type { BuildingKind, CityView, Hex, Order, OrderError, PlayerView, ProductionItem, ProductionOption, StockpileView, SupplyKind, UnitKind } from '../types';
import { cancelSelected, upgradeSelected } from '../commands';
import { useGame } from '../store';
import { WasmClient } from '../wasmClient';
import { COST, freeStock, inputShortage, materialShortage } from '../stockpile';
import { itemSupplyKinds } from '../resources';
import { stockRow } from '../test/stockFixture';
import { liveResourceBlocker, pendingSpend, purchasePreviews, tilePurchasePreview } from './productionPurchases';
import { upgradeCheck, upgradeStepBreakdown } from './UnitImprovements';

const spearman: ProductionItem = { kind: 'Unit', unit: 'Spearman' };
const settler: ProductionItem = { kind: 'Unit', unit: 'Settler' };
const relay: ProductionItem = { kind: 'Wonder', building: 'GreatLibrary', tile: fromOffset(5, 4) };
const spawnBlocker = 'No room for the new unit: move a unit away from the city';
const remote = () => new RemoteClient(0, 'P0', 'ws://unused/ws');

function previews(client: GameClient, view: PlayerView, orders: Order[], errors: OrderError[] = []) {
  return purchasePreviews(client, view.cities.find((c) => c.id === 1)!, view, orders, errors).options;
}

function fixture() {
  const setup = makeStandardSetup('700001', 'Athens', 'India', 'P0', 'P1');
  setup.width = setup.height = 20;
  setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
  const initial = createState(setup);
  initial.units = [];
  initial.nextUnitId = 0;
  initial.terrain.fill('Grassland');
  initial.ruin.fill(0);
  initial.owner.fill(-1);
  initial.tileCity.fill(-1);
  for (const p of initial.players) {
    p.gold = 1000;
    p.techs = [...TECHS];
    p.explored.fill(1);
  }
  initial.cities = [4, 13].map((col, i): MCity => ({
    id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
    population: 8, food: 0, prod: 0, producing: null, bought: null,
    buildings: [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
  }));
  initial.nextCityId = 3;
  for (const c of initial.cities) {
    initial.owner[idxOf(initial, c.pos)] = c.owner;
    initial.tileCity[idxOf(initial, c.pos)] = c.id;
  }
  const client = new FixtureClient();
  client.load(JSON.stringify(initial));
  const s = client.debugState();
  const city = s.cities[0];
  for (const h of neighbors(city.pos)) s.terrain[idxOf(s, h)] = 'Mountains';
  const unit = spawnUnit(s, 0, 'Spearman', city.pos, false);
  const disband: Order = { type: 'DisbandUnit', unit: unit.id };
  const buy: Order = { type: 'BuyItem', city: city.id, item: spearman };
  return { client, s, city, unit, disband, buy };
}

function foreignSpawnFixture(relation: 'Peace' | 'War') {
  const f = fixture();
  f.unit.pos = neighbors(f.city.pos)[0];
  const tile = idxOf(f.s, f.unit.pos);
  f.s.terrain[tile] = 'Grassland';
  f.s.owner[tile] = 2;
  f.s.diplomacy!.relations.find((r) => r.a === 0 && r.b === 1)!.state = relation;
  spawnUnit(f.s, 0, 'Spearman', f.city.pos, false);
  return f;
}

describe('purchase previews', () => {
  it('opens an online hangar purchase only when there is also enough Oil', () => {
    const { client } = fixture();
    const view = client.view(0);
    const bomber: ProductionItem = { kind: 'Unit', unit: 'Bomber' };
    const city = view.cities.find((c) => c.id === 1)!;
    const option = city.detail!.options.find((o) => sameItem(o.item, bomber))!;
    option.buy_cost = 100;
    option.buy_block = 'no_spawn_tile';
    option.buy_blocker = 'The hangar is full: a city bases 3 aircraft';
    option.supply_needs = undefined;
    option.resource_blocker = null;
    view.stockpiles = [stockRow('Oil', 10)];
    view.aircraft = [900, 901, 902].map((id) => ({ id, owner: 0, kind: 'Bomber', city: 1, hp: 100 }));
    const disband: Order = { type: 'DisbandUnit', unit: 900 };
    const reason = (orders: Order[], errors: OrderError[] = []) => previews(remote(), view, orders, errors).get(itemKey(bomber))?.reason;

    expect(reason([])).toBe(option.buy_blocker);
    expect(reason([disband])).toBeNull();
    expect(reason([disband], [{ index: 0, message: 'Refused' }])).toBe(option.buy_blocker);
    expect(reason([{ type: 'Rebase', plane: 900, to: 2 }, disband])).toBe(option.buy_blocker);
    // Disbanding gives no Oil back.
    view.stockpiles = [stockRow('Oil', 4)];
    option.resource_blocker = 'Needs 10 Oil: you have 4. How to earn Oil.';
    expect(reason([disband])).toBe(option.resource_blocker);
  });

  it('reserves a queued Siege upgrade before a later purchase even when Siege appears last', () => {
    const { client, unit } = fixture();
    const view = client.view(0);
    view.stockpiles = [stockRow('Iron', 25)];
    view.units.find((u) => u.id === unit.id)!.siege_offer = { price: { total: 75, parts: [['Siege', 75]] }, blocker: null };
    const order: Order = { type: 'UpgradeSiege', unit: unit.id };
    const forecast = pendingSpend(view, [order], []);
    expect(forecast.gold).toBe(view.economy.gold - 75);
    expect(forecast.before({ type: 'BuyItem', city: 1, item: spearman }).gold).toBe(view.economy.gold - 75);
    expect(forecast.stock).toMatchObject([{ kind: 'Iron', held: 15 }]);
  });

  it('removing Siege gives its Iron to a later order the same turn', () => {
    const { client, unit } = fixture();
    const view = client.view(0);
    view.stockpiles = [stockRow('Iron', 0)];
    const remove: Order = { type: 'RemoveSiege', unit: unit.id }, start: Order = { type: 'SetProductionQueue', city: 1, queue: [{ kind: 'Unit', unit: 'Pikeman' }] };
    // It has none to give back until it carries Siege.
    expect(pendingSpend(view, [remove]).stock).toMatchObject([{ held: 0 }]);
    view.units.find((u) => u.id === unit.id)!.siege = true;
    expect(pendingSpend(view, [start, remove]).stock).toMatchObject([{ held: 10, set_aside: 10, set_aside_by: [{ city: 1, item: { unit: 'Pikeman' } }] }]);
  });

  it('reserves an aircraft upgrade after city purchases, in aircraft id order', () => {
    const { client } = fixture();
    const view = client.view(0);
    view.stockpiles = [stockRow('Silicon', 25)];
    view.aircraft = [{ id: 900, owner: 0, kind: 'Fighter', city: 1, hp: 100, upgrade_cost: 200, upgrade_options: [{ via: 'StealthFighter', to: 'StealthFighter', cost: 200 }] }, { id: 901, owner: 0, kind: 'Bomber', city: 1, hp: 100, upgrade_cost: 150, upgrade_options: [{ via: 'StealthBomber', to: 'StealthBomber', cost: 150 }] }];
    const orders: Order[] = [{ type: 'UpgradeAircraft', plane: 901 }, { type: 'UpgradeAircraft', plane: 900 }];
    const forecast = pendingSpend(view, orders, []);
    expect(forecast.before(orders[0] as Extract<Order, { type: 'UpgradeAircraft' }>, 0).gold).toBe(view.economy.gold - 200);
    expect(forecast.before({ type: 'BuyItem', city: 1, item: spearman }).gold).toBe(view.economy.gold);
    expect(forecast.gold).toBe(view.economy.gold - 350);
    expect(forecast.stock).toMatchObject([{ kind: 'Silicon', held: 5 }]);
  });

  it('blocks a new city buy when the queued aircraft upgrade needs the remaining Gold', () => {
    const { client, disband } = fixture();
    const view = client.view(0);
    const option = view.cities[0].detail!.options.find((o) => sameItem(o.item, spearman))!;
    view.aircraft = [{ id: 900, owner: 0, kind: 'Fighter', city: 1, hp: 100, upgrade_cost: 200, upgrade_options: [{ via: 'StealthFighter', to: 'StealthFighter', cost: 200 }] }];
    view.economy.gold = option.buy_cost! + 199;
    view.stockpiles = [stockRow('Silicon', 10)];
    const orders: Order[] = [{ type: 'UpgradeAircraft', plane: 900 }, disband];
    expect(previews(remote(), view, orders).get(itemKey(spearman))?.reason).toBe(`Costs ${option.buy_cost} Gold. You have ${option.buy_cost! - 1}.`);
  });

  it('an order the stockpiles can’t pay for spends nothing and changes no build, as in the engine', () => {
    const { client, unit } = fixture();
    const view = client.view(0);
    view.economy.gold = 5000;
    const pikeman: ProductionItem = { kind: 'Unit', unit: 'Pikeman' };
    const iron = (held: number, orders: Order[]) => {
      view.stockpiles = [stockRow('Iron', held)];
      const { stock, entries, effectiveProducing } = pendingSpend(view, orders);
      return { held: stock[0]!.held, aside: stock[0]!.set_aside ?? 0, paid: entries.map((e) => e.index), builds: effectiveProducing };
    };
    const siege: Order = { type: 'UpgradeSiege', unit: unit.id };
    const buy = (city: number): Order => ({ type: 'BuyItem', city, item: pikeman });
    expect(iron(9, [siege])).toMatchObject({ held: 9, paid: [] });
    // Siege pays first, whatever the order in the list; then the cities in turn.
    expect(iron(20, [buy(1), buy(2), siege])).toMatchObject({ held: 0, paid: [2, 0] });
    // A build that started first keeps what it set aside.
    const start: Order = { type: 'SetProductionQueue', city: 1, queue: [pikeman] };
    expect(iron(10, [start, buy(2)])).toMatchObject({ held: 10, aside: 10, paid: [] });
    const late = iron(10, [buy(2), start]);
    expect(late).toMatchObject({ held: 0, aside: 0, paid: [0] });
    expect(late.builds.get(1)).toEqual(view.cities.find((c) => c.id === 1)!.detail!.producing ?? null);
  });

  it('new works start, and are bought, only with every input', () => {
    const { client } = fixture();
    const view = client.view(0);
    view.economy.gold = 5000;
    view.rule_experiments = { ...view.rule_experiments, industry: true };
    const works: ProductionItem = { kind: 'Building', building: 'MunitionsWorks' }, fab: ProductionItem = { kind: 'Building', building: 'ChipFab' };
    const start = (item: ProductionItem): Order[] => [{ type: 'SetProductionQueue', city: 1, queue: [item] }];
    const builds = (orders: Order[]) => pendingSpend(view, orders).effectiveProducing.get(1);
    const buys = (item: ProductionItem) => pendingSpend(view, [{ type: 'BuyItem', city: 1, item }]).entries.length;
    view.stockpiles = [stockRow('Niter', 10), stockRow('Coal', 0, { income: 1 })];
    expect(builds(start(works))).not.toEqual(works);
    expect(buys(works)).toBe(0);
    view.stockpiles = [stockRow('Niter', 11), stockRow('Coal', 0, { income: 1 })];
    expect(builds(start(works))).toEqual(works);
    expect(buys(works)).toBe(1);
    const city = view.cities.find((c) => c.id === 1)!;
    city.detail!.options = [{ ...city.detail!.options[0]!, item: works, buy_cost: 200, buy_blocker: null }];
    const pay: Order = { type: 'BuyItem', city: 1, item: works };
    const save: Order = { type: 'SetReserve', kind: 'Niter', keep: 100 };
    expect(previews(remote(), view, [pay, save]).get(itemKey(works))?.reason).toBeNull();
    expect(previews(remote(), view, [save, pay]).get(itemKey(works))?.reason).toContain('more than 100 Niter');
    // A Factory waits for its Steel, not for its Oil.
    const factory: ProductionItem = { kind: 'Building', building: 'Factory' };
    view.stockpiles = [stockRow('Steel', 10), stockRow('Oil', 0)];
    expect(buys(factory)).toBe(0);
    view.stockpiles = [stockRow('Steel', 11), stockRow('Oil', 0)];
    expect(buys(factory)).toBe(1);
    // Oil until Nuclear Fission.
    const known = view.research.known.filter((t) => t !== 'NuclearFission');
    view.research = { ...view.research, known };
    view.stockpiles = [stockRow('Oil', 0), stockRow('Silicon', 11), stockRow('Machines', 11)];
    expect(builds(start(fab))).not.toEqual(fab);
    view.research = { ...view.research, known: [...known, 'NuclearFission'] };
    expect(builds(start(fab))).toEqual(fab);
  });

  it('a purchase this turn can take the last input a new works needs', () => {
    const { client } = fixture();
    const view = client.view(0);
    view.economy.gold = 5000;
    view.rule_experiments = { ...view.rule_experiments, industry: true };
    view.stockpiles = [stockRow('Machines', 20), stockRow('Silicon', 11), stockRow('Oil', 11)];
    const city = view.cities.find((c) => c.id === 1)!;
    const fab = { ...city.detail!.options[0]!, item: { kind: 'Building', building: 'ChipFab' } as ProductionItem, supply_need: null, supply_needs: undefined, resource_blocker: null };
    const buyTank: Order[] = [{ type: 'BuyItem', city: 2, item: { kind: 'Unit', unit: 'Tank' } }];
    expect(liveResourceBlocker(view, city, fab, pendingSpend(view, []))).toBeNull();
    expect(liveResourceBlocker(view, city, fab, pendingSpend(view, buyTank))).toMatch(/^Needs more than 10 Machines: you have 10 free\./);
  });

  it('new works count what other works take, being built or bought this turn', () => {
    const { client } = fixture();
    const view = client.view(0);
    view.economy.gold = 5000;
    view.rule_experiments = { ...view.rule_experiments, industry: true };
    const item: ProductionItem = { kind: 'Building', building: 'MunitionsWorks' };
    const city = view.cities.find((c) => c.id === 1)!, other = view.cities.find((c) => c.id === 2)!;
    const option: ProductionOption = { ...city.detail!.options[0]!, item, supply_need: null, supply_needs: undefined, resource_blocker: null };
    const start = (id: number): Order => ({ type: 'SetProductionQueue', city: id, queue: [item] });
    const buy = (id: number): Order => ({ type: 'BuyItem', city: id, item });
    const why = (...orders: Order[]) => liveResourceBlocker(view, city, option, pendingSpend(view, orders));
    // Enough for one works a turn, not two.
    view.stockpiles = [stockRow('Niter', 12, { hint: 'Trade for Niter.' }), stockRow('Coal', 0, { income: 9 })];
    expect(why()).toBeNull();
    const taken = 'Needs more Niter: your other buildings take 2 a turn. Your buildings only use Niter above 10. Trade for Niter.';
    const save: Order = { type: 'SetReserve', kind: 'Niter', keep: 30 };
    expect(why(save)).toContain('more than 30 Niter');
    expect(pendingSpend(view, [save, start(2)]).effectiveProducing.get(2)).not.toEqual(item);
    expect(pendingSpend(view, [start(2), save]).effectiveProducing.get(2)).toEqual(item);
    expect(why(start(2))).toBe(taken);
    expect(why(buy(2))).toBe(taken);
    // The city's own build is the one it would replace.
    expect(why(start(1))).toBeNull();
    // The second of two orders is not carried out.
    expect(pendingSpend(view, [start(2), start(1)]).effectiveProducing.get(1)).not.toEqual(item);
    expect(pendingSpend(view, [buy(2), buy(1)]).entries).toHaveLength(1);
    // Buying the works a city is building doesn't count that works against itself.
    expect(pendingSpend(view, [start(1), buy(1)]).entries).toHaveLength(1);
    // The other city builds one already. When it switches away, its share is free.
    other.detail!.producing = item;
    option.resource_blocker = taken;
    expect(why()).toBe(taken);
    expect(why({ type: 'SetProductionQueue', city: 2, queue: [spearman] })).toBeNull();
  });

  it('a new Factory counts the Steel that a Haber–Bosch Plant stops, started or given up this turn', () => {
    const { client } = fixture();
    const view = client.view(0);
    view.rule_experiments = { ...view.rule_experiments, industry: true };
    const plant: ProductionItem = { kind: 'Building', building: 'HaberBoschPlant' };
    const city = view.cities.find((c) => c.id === 1)!, other = view.cities.find((c) => c.id === 2)!;
    const option: ProductionOption = { ...city.detail!.options[0]!, item: { kind: 'Building', building: 'Factory' }, supply_need: null, supply_needs: undefined, resource_blocker: null };
    const start = (item: ProductionItem): Order => ({ type: 'SetProductionQueue', city: 2, queue: [item] });
    const why = (...orders: Order[]) => liveResourceBlocker(view, city, option, pendingSpend(view, orders));
    // Two Steel come in and the standing Factory takes one. The Plant needs no spare Steel itself.
    view.stockpiles = [stockRow('Steel', 0, { income: 2, works_take: 1, hint: 'Trade for Steel.' })];
    const taken = 'Needs more Steel: your other buildings take 2 a turn. Your buildings only use Steel above 10. Trade for Steel.';
    expect(why()).toBeNull();
    expect(why(start(plant))).toBe(taken);
    other.detail!.producing = plant;
    option.resource_blocker = taken;
    expect(why()).toBe(taken);
    expect(why(start(spearman))).toBeNull();
  });

  it('a new Chip Fab counts the Machines that go with the Steel a Haber–Bosch Plant stops', () => {
    const { client } = fixture();
    const view = client.view(0);
    view.rule_experiments = { ...view.rule_experiments, industry: true };
    view.research!.known = [...view.research!.known, 'NuclearFission'];
    view.economy.gold = 100_000;
    const plant: ProductionItem = { kind: 'Building', building: 'HaberBoschPlant' };
    const city = view.cities.find((c) => c.id === 1)!, other = view.cities.find((c) => c.id === 2)!;
    const option: ProductionOption = { ...city.detail!.options[0]!, item: { kind: 'Building', building: 'ChipFab' }, supply_need: null, supply_needs: undefined, resource_blocker: null };
    other.detail!.options.push({ ...other.detail!.options[0]!, item: plant, buy_cost: 100, supply_need: null, supply_needs: undefined, resource_blocker: null });
    const start = (item: ProductionItem): Order => ({ type: 'SetProductionQueue', city: 2, queue: [item] });
    const why = (...orders: Order[]) => liveResourceBlocker(view, city, option, pendingSpend(view, orders));
    // Nothing takes the one Machine that comes in, and it is made of the only Steel.
    const stockOf = (steel: number) => [stockRow('Silicon', 50), stockRow('Steel', 0, { income: steel, works_take: 1 }), stockRow('Machines', 0, { income: 1, hint: 'Trade for Machines.' })];
    view.stockpiles = stockOf(1);
    const none = 'Needs more than 10 Machines: you have 0 free. Your buildings only use Machines above 10. Trade for Machines.';
    expect(why()).toBeNull();
    expect(why(start(plant))).toBe(none);
    expect(why({ type: 'BuyItem', city: 2, item: plant })).toBe(none);
    view.stockpiles = stockOf(2);
    expect(why(start(plant))).toBeNull();
    view.stockpiles = stockOf(1);
    other.detail!.producing = plant;
    option.resource_blocker = none;
    expect(why()).toBe(none);
    expect(why(start(spearman))).toBeNull();
  });

  it('walks a mixed queue by resolution phase, using each core view price and supply need', () => {
    const { client, unit } = fixture();
    const view = client.view(0);
    view.economy.gold = 1000;
    view.stockpiles = [stockRow('Iron', 30), stockRow('Silicon', 10)];
    view.units.find((u) => u.id === unit.id)!.siege_offer = { price: { total: 70, parts: [['Siege', 70]] }, blocker: null };
    view.units.push({ ...view.units[0], id: 99, upgrade_cost: 120, upgrade_supply_blocker: null, kind: 'Spearman', upgrade_to: 'Pikeman', upgrade_steps: ['Pikeman'], upgrade_breakdown: { total: 120, parts: [['Upgrade', 120]] } });
    view.aircraft = [{ id: 900, owner: 0, kind: 'Fighter', city: 1, hp: 100, upgrade_cost: 200, upgrade_options: [{ via: 'StealthFighter', to: 'StealthFighter', cost: 200 }] }];
    const buyCost = view.cities[1].detail!.options.find((o) => sameItem(o.item, spearman))!.buy_cost!;
    const orders: Order[] = [
      { type: 'UpgradeAircraft', plane: 900 },
      { type: 'BuyItem', city: 2, item: spearman },
      { type: 'UpgradeSiege', unit: unit.id },
      { type: 'UpgradeUnit', unit: 99 },
    ];
    const forecast = pendingSpend(view, orders, []);
    expect(forecast.before(orders[1] as Extract<Order, { type: 'BuyItem' }>, 1).gold).toBe(810);
    expect(forecast.before(orders[0] as Extract<Order, { type: 'UpgradeAircraft' }>, 0).gold).toBe(810 - buyCost);
    expect(forecast.gold).toBe(610 - buyCost);
    expect(forecast.available({ type: 'UpgradeUnit', unit: 555 }).gold).toBe(610 - buyCost);
    expect(forecast.available(orders[0] as Extract<Order, { type: 'UpgradeAircraft' }>, 0).gold).toBe(810 - buyCost);
    // Siege and the Pikeman cost 10 Iron each, the stealth aircraft 10 Silicon.
    expect(forecast.stock).toMatchObject([{ kind: 'Iron', held: 10 }, { kind: 'Silicon', held: 0 }]);
  });
  it.each(['Peace', 'War'] as const)('checks borders before a disband frees the only foreign spawn tile at %s', (relation) => {
    const { client, disband, buy } = foreignSpawnFixture(relation);
    const blocked = relation === 'Peace';
    expect(client.validate(0, [disband, buy])).toEqual(blocked ? [{ index: 1, message: spawnBlocker }] : []);
    const view = client.view(0);
    for (const orders of [[disband], [disband, buy], [buy, disband]]) {
      expect(previews(remote(), view, orders).get(itemKey(spearman))?.reason).toBe(blocked ? spawnBlocker : null);
    }
  });

  it('allows a remote purchase when a valid disband frees the only spawn tile', () => {
    const { client, city, disband, buy } = fixture();
    const view = client.view(0);
    const cityView = view.cities.find((c) => c.id === city.id)!;
    const remoteClient = remote();
    expect(client.validate(0, [buy])).toEqual([{ index: 0, message: expect.stringContaining('No room for the new unit') }]);
    expect(client.validate(0, [disband, buy])).toEqual([]);
    expect(client.validate(0, [buy, disband])).toEqual([]);
    const preview = purchasePreviews(remoteClient, cityView, view, [disband], client.validate(0, [disband]));
    expect(preview.options.get(itemKey(spearman))?.reason).toBeNull();
    for (const orders of [[disband, buy], [buy, disband]]) {
      expect(previews(remoteClient, view, orders).get(itemKey(spearman))).toMatchObject({ reason: null, selected: true });
    }
  });

  it('restores the blocker when the disband is cancelled, including for an already selected purchase', () => {
    const { client, disband, buy } = fixture();
    const view = client.view(0);
    const before = JSON.stringify(view);
    expect(previews(remote(), view, []).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
    expect(previews(remote(), view, [disband]).get(itemKey(spearman))?.reason).toBeNull();
    expect(previews(remote(), view, []).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
    expect(previews(remote(), view, [buy]).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
    expect(JSON.stringify(view)).toBe(before);
  });

  it.each([1, 2])('does not disband a visible foreign unit owned by player %i without cached errors', (owner) => {
    const { client, unit, disband, buy } = fixture();
    unit.owner = owner;
    const view = client.view(0);
    expect(view.units.some((u) => u.id === unit.id)).toBe(true);
    expect(client.validate(0, [disband, buy]).map((e) => e.index)).toEqual([0, 1]);
    expect(previews(remote(), view, [disband]).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
  });

  it('does not accept a missing unit or a known rejected disband', () => {
    const { client, disband } = fixture();
    const view = client.view(0);
    expect(previews(remote(), view, [{ type: 'DisbandUnit', unit: 9999 }]).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
    expect(previews(remote(), view, [disband], [{ index: 0, message: 'Disband rejected' }]).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
  });

  it.each(['SleepUnit', 'FoundCity', 'MoveUnit', 'MoveUnitPath', 'SetAutomation', 'RangedAttack', 'UpgradeUnit', 'SkipUnit'] as const)(
    'does not free a unit already given %s, even before validation arrives', (type) => {
      const { client, unit, disband, buy } = fixture();
      const first = { type, unit: unit.id, to: { q: -100, r: -100 }, path: [], automation: 'Explore', target: unit.pos } as unknown as Order;
      const orders = [first, disband];
      expect(client.validate(0, [...orders, buy]).some((e) => e.index === 1)).toBe(true);
      expect(previews(remote(), client.view(0), orders).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
      // An invalid first action still reserves the unit, per authoritative validation.
      expect(previews(remote(), client.view(0), orders, client.validate(0, orders)).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
    },
  );

  it('keeps the first valid disband when a later duplicate action is invalid', () => {
    const { client, disband, buy } = fixture();
    const orders = [disband, disband, buy];
    const errors = client.validate(0, orders);
    expect(errors.map((e) => e.index)).toEqual([1]);
    expect(previews(remote(), client.view(0), orders, errors).get(itemKey(spearman))?.reason).toBeNull();
  });

  it('does not free space for an eliminated empire', () => {
    const { client, s, disband, buy } = fixture();
    s.players[0].alive = false;
    expect(client.validate(0, [disband, buy])).toHaveLength(2);
    expect(previews(remote(), client.view(0), [disband]).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
  });

  it.each([
    ['Spearman', 'Scout', 0, true],
    ['Settler', 'Settler', 0, true],
    ['Spearman', 'Settler', 0, false],
    ['Settler', 'Scout', 1, false],
    ['Spearman', 'Settler', 2, true],
    ['Settler', 'Scout', 2, true],
  ] as const)('checks remaining occupancy when buying %s beside %s owned by %i', (kind, remaining, owner, blocked) => {
    const { client, s, city, unit, disband } = fixture();
    unit.kind = kind;
    spawnUnit(s, owner, remaining, city.pos, false);
    const item: ProductionItem = { kind: 'Unit', unit: kind };
    const orders: Order[] = [disband, { type: 'BuyItem', city: city.id, item }];
    expect(client.validate(0, orders).some((e) => e.index === 1)).toBe(blocked);
    expect(previews(remote(), client.view(0), [disband]).get(itemKey(item))?.reason).toBe(blocked ? spawnBlocker : null);
  });

  it('can free an adjacent tile while the city center stays occupied', () => {
    const { client, s, city, unit, disband, buy } = fixture();
    unit.pos = neighbors(city.pos)[0];
    s.terrain[idxOf(s, unit.pos)] = 'Grassland';
    spawnUnit(s, 0, 'Spearman', city.pos, false);
    expect(client.validate(0, [buy])).toHaveLength(1);
    expect(client.validate(0, [disband, buy])).toEqual([]);
    expect(previews(remote(), client.view(0), [disband]).get(itemKey(spearman))?.reason).toBeNull();
  });

  it.each(['Mountains', 'Coast', 'Ocean'] as const)('cannot create a spawn tile on %s', (terrain) => {
    const { client, s, city, disband, buy } = fixture();
    s.terrain[idxOf(s, city.pos)] = terrain;
    expect(client.validate(0, [disband, buy])).toEqual([{ index: 1, message: spawnBlocker }]);
    expect(previews(remote(), client.view(0), [disband]).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
  });

  it('cannot free a tile containing a hostile city', () => {
    const { client, s, city, unit, disband, buy } = fixture();
    unit.pos = neighbors(city.pos)[0];
    s.terrain[idxOf(s, unit.pos)] = 'Grassland';
    s.cities[1].pos = unit.pos;
    s.cities[1].owner = 2;
    spawnUnit(s, 0, 'Spearman', city.pos, false);
    expect(client.validate(0, [disband, buy])).toEqual([{ index: 1, message: spawnBlocker }]);
    expect(previews(remote(), client.view(0), [disband]).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
  });

  it('does not infer free space from fog or an unrelated disband', () => {
    const { client, s, city, disband } = fixture();
    const view = client.view(0);
    view.tiles[idxOf(s, city.pos)].visible = false;
    expect(previews(remote(), view, [disband]).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
    view.tiles[idxOf(s, city.pos)].visible = true;
    view.tiles[idxOf(s, city.pos)].terrain = null;
    expect(previews(remote(), view, [disband]).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
    const other = spawnUnit(s, 0, 'Spearman', s.cities[1].pos, false);
    expect(previews(remote(), client.view(0), [{ type: 'DisbandUnit', unit: other.id }]).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
  });

  it('still requires gold after a disband removes the spawn blocker, including a selected purchase with no cached errors', () => {
    const { client, s, disband, buy } = fixture();
    s.players[0].gold = 0;
    expect(client.validate(0, [disband, buy])).toEqual([{ index: 1, message: expect.stringContaining('Not enough Gold:') }]);
    for (const orders of [[disband], [disband, buy]]) {
      expect(previews(remote(), client.view(0), orders).get(itemKey(spearman))?.reason).toMatch(/^Costs \d+ Gold\. You have \d+\.$/);
    }
  });

  it('retains population, resistance and already-purchased restrictions', () => {
    const { client, city, s, disband } = fixture();
    city.population = 1;
    // A Settler at population 1 is not offered at all: its greyed-out card says why instead.
    expect(previews(remote(), client.view(0), [disband]).get(itemKey(settler))).toBeUndefined();
    expect(client.view(0).cities.find((c) => c.id === city.id)!.detail!.unavailable.map((u) => u.reason)).toContain('Settler needs population 2 (currently 1)');
    city.resistance = 1;
    expect(previews(remote(), client.view(0), [disband]).get(itemKey(spearman))?.reason).toContain('resisting occupation');
    city.resistance = 0;
    city.lastPurchaseTurn = s.turn;
    expect(previews(remote(), client.view(0), [disband]).get(itemKey(spearman))?.reason).toContain('already bought something this turn');
  });

  it('keeps prerequisites in the offered options', () => {
    const { client, s, disband } = fixture();
    s.players[0].techs = [];
    const pikeman: ProductionItem = { kind: 'Unit', unit: 'Pikeman' };
    expect(previews(remote(), client.view(0), [disband]).has(itemKey(pikeman))).toBe(false);
    expect(client.validate(0, [disband, { type: 'BuyItem', city: 1, item: pikeman }])).toHaveLength(1);
    s.players[0].techs = [...TECHS];
  });

  it('does not make Great Works purchasable', () => {
    const { client, s, city, disband } = fixture();
    city.buildings = ['Library'];
    const site = idxOf(s, relay.kind === 'Wonder' ? relay.tile : city.pos);
    s.terrain[site] = 'Grassland'; s.owner[site] = city.owner; s.tileCity[site] = city.id;
    if (s.wonder) s.wonder[site] = null;
    beginWonder(s, 0, city.id);
    const option = previews(remote(), client.view(0), [disband]).get(itemKey(relay));
    expect(option).toMatchObject({ cost: null, reason: 'Library of Alexandria cannot be bought' });
    expect(client.validate(0, [disband, { type: 'BuyItem', city: city.id, item: relay }])).toHaveLength(1);
  });

  it('does not replace another purchase in the same city', () => {
    const { client, disband, buy } = fixture();
    const orders = [disband, buy];
    const options = previews(remote(), client.view(0), orders);
    expect(options.get(itemKey(spearman))?.reason).toBeNull();
    expect(options.get(itemKey(settler))?.reason).toBe('One purchase per city per turn; cancel the current purchase first.');
    expect(client.validate(0, [...orders, { type: 'BuyItem', city: 1, item: settler }])).toHaveLength(1);
  });

  it('preserves every unrelated snapshot blocker and selected server error', () => {
    const { client, disband, buy } = fixture();
    const view = client.view(0);
    const option = view.cities[0].detail!.options.find((o) => itemKey(o.item) === itemKey(spearman))!;
    for (const reason of ['Requires Feudalism', 'A new server restriction']) {
      option.buy_blocker = reason;
      expect(previews(remote(), view, [disband]).get(itemKey(spearman))?.reason).toBe(reason);
    }
    option.buy_blocker = spawnBlocker;
    for (const message of [spawnBlocker, 'Not enough Gold: server rejected purchase', 'One purchase per city per turn']) {
      expect(previews(remote(), view, [disband, buy], [{ index: 1, message }]).get(itemKey(spearman))?.reason).toBe(message);
    }
  });

  it('keeps local previews on synchronous validation, regardless of stale supplied errors', () => {
    const { client, disband, buy } = fixture();
    const view = client.view(0);
    expect(previews(client, view, []).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
    expect(previews(client, view, [disband], [{ index: 0, message: 'stale' }]).get(itemKey(spearman))?.reason).toBeNull();
    expect(previews(client, view, [buy]).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
    expect(previews(client, view, [buy, disband]).get(itemKey(spearman))?.reason).toBeNull();
  });

  it('does not send orders, query remote validation, or mutate the asynchronous validation cache during previews', () => {
    const { client, disband, buy } = fixture();
    const view = client.view(0);
    const socket = new FakeSocket('ws://unused/ws');
    const remoteClient = new RemoteClient(0, 'P0', socket.url, () => socket);
    remoteClient.token = 'fixture-token';
    remoteClient.connect();
    socket.open();
    socket.push({ type: 'welcome', seat: 0, game_id: 'preview-fixture', orders: [] });
    socket.push({ type: 'view', view });
    try {
      const orders = [disband, buy];
      remoteClient.syncOrders(orders);
      const errors = [{ index: 1, message: 'Purchase rejected by server' }];
      socket.push({ type: 'validation', errors });
      const sent = [...socket.sent];
      const validate = vi.spyOn(remoteClient, 'validate');
      expect(previews(remoteClient, view, orders, errors).get(itemKey(spearman))?.reason).toBe(errors[0].message);
      previews(remoteClient, view, [disband]);
      previews(remoteClient, view, []);
      expect(validate).not.toHaveBeenCalled();
      expect(socket.sent).toEqual(sent);
      expect(remoteClient.pendingOrders()).toEqual(orders);
      expect(remoteClient.validate(0, orders)).toEqual(errors);
    } finally {
      remoteClient.disconnect(false);
    }
  });
});

const wasmAvailable = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
describe.skipIf(!wasmAvailable)('purchase preview contract with the authoritative Rust engine', () => {
  let makeCore: () => WasmClient;
  beforeAll(async () => {
    const path = '../wasm-pkg/legatum.js';
    const mod = await import(/* @vite-ignore */ path);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it.each(['Peace', 'War'] as const)('matches Rust validation and resolution when disbanding the only foreign spawn tile at %s', (relation) => {
    const { client, s, unit, disband, buy } = foreignSpawnFixture(relation);
    const core = makeCore();
    core.load(coreFixture(s));
    const blocked = relation === 'Peace';
    for (const engine of [core, client]) {
      const orders = [disband, buy];
      expect(engine.validate(0, orders)).toEqual(blocked ? [{ index: 1, message: spawnBlocker }] : []);
      const view = engine.view(0);
      expect(previews(remote(), view, [disband]).get(itemKey(spearman))?.reason).toBe(blocked ? spawnBlocker : null);
      expect(previews(remote(), view, orders).get(itemKey(spearman))?.reason).toBe(blocked ? spawnBlocker : null);
      const { events } = engine.endTurn({ 0: orders });
      expect(events).toContainEqual(expect.objectContaining({ type: 'UnitDisbanded', unit: unit.id }));
      expect(events.some((e) => e.type === 'ItemBought')).toBe(!blocked);
      expect(events.some((e) => e.type === 'OrderFailed')).toBe(blocked);
    }
  });

  it.each(['Spearman', 'Settler'] as UnitKind[])('validates and resolves disband plus %s purchase in either order', (kind) => {
    for (const disbandFirst of [true, false]) {
      const { client, s, unit, disband } = fixture();
      unit.kind = kind;
      const core = makeCore();
      core.load(coreFixture(s));
      const item: ProductionItem = { kind: 'Unit', unit: kind };
      const buy: Order = { type: 'BuyItem', city: 1, item };
      const orders = disbandFirst ? [disband, buy] : [buy, disband];
      for (const engine of [core, client]) {
        expect(engine.validate(0, [buy])).toEqual([{ index: 0, message: spawnBlocker }]);
        expect(engine.validate(0, orders)).toEqual([]);
        const view = engine.view(0);
        expect(previews(remote(), view, [disband]).get(itemKey(item))?.reason).toBeNull();
        expect(previews(engine, view, orders).get(itemKey(item))?.reason).toBeNull();
        const { events } = engine.endTurn({ 0: orders });
        expect(events.filter((e) => e.type === 'OrderFailed')).toEqual([]);
        expect(events).toContainEqual(expect.objectContaining({ type: 'ItemBought', city: 1, item }));
        expect(events).toContainEqual(expect.objectContaining({ type: 'UnitDisbanded', unit: unit.id }));
        expect(engine.view(0).units.some((u) => u.id !== unit.id && u.kind === kind && u.owner === 0)).toBe(true);
      }
    }
  });

  /** Two cities, no units and nothing in reach but what `stock` holds, so every shortage is about the stockpile. */
  const world = (stock: Partial<Record<SupplyKind, number>>, { industry = false, buildings = [[], []], producing = [null, null], queues = [[], []], units = [] }: {
    industry?: boolean; buildings?: BuildingKind[][]; producing?: (ProductionItem | null)[]; queues?: ProductionItem[][]; units?: { kind: UnitKind; pos: Hex }[];
  } = {}) => {
    const setup = makeStandardSetup('700001', 'Athens', 'India', 'P0', 'P1');
    setup.width = setup.height = 20;
    setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
    if (industry) setup.rule_experiments = { ...setup.rule_experiments, industry: true };
    const s = createState(setup);
    s.units = [];
    s.nextUnitId = 0;
    s.terrain.fill('Grassland');
    s.resource!.fill(null);
    s.improved!.fill(0);
    s.ruin.fill(0);
    s.owner.fill(-1);
    s.tileCity.fill(-1);
    for (const p of s.players) {
      p.gold = 20000;
      p.techs = industry ? [...treeTechs(true)] : [...TECHS];
      p.explored.fill(1);
    }
    s.players[0]!.stock = stock;
    s.cities = [4, 13].map((col, i): MCity => ({
      id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
      population: 10, food: 0, prod: 0, producing: producing[i] ?? null, productionQueue: queues[i] ?? [], bought: null,
      buildings: [...buildings[i]!], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
    }));
    s.nextCityId = 3;
    for (const c of s.cities) for (const h of [c.pos, ...neighbors(c.pos)]) {
      s.owner[idxOf(s, h)] = c.owner;
      s.tileCity[idxOf(s, h)] = c.id;
    }
    const ids = units.map((u) => spawnUnit(s, 0, u.kind, u.pos, false).id);
    return { s, ids };
  };
  /** The projected queue agrees with the core: it buys `item` in city 2 exactly when the app says it can. */
  const agree = (core: WasmClient, orders: Order[], item: ProductionItem, kind: SupplyKind, free: number, producing: ProductionItem | null) => {
    const view = core.view(0), pending = pendingSpend(view, orders, []);
    expect(pending.effectiveProducing.get(1) ?? null).toEqual(producing);
    expect(freeStock(pending.stock.find((r) => r.kind === kind)!)).toBe(free);
    const city = view.cities.find((c) => c.id === 2)!;
    const can = free >= COST;
    expect(core.validate(0, orders)).toEqual([]);
    expect(core.validate(0, [...orders, { type: 'BuyItem', city: 2, item }]).map((e) => e.index)).toEqual(can ? [] : [orders.length]);
    for (const client of [core, remote()]) {
      const reason = purchasePreviews(client, city, view, orders, []).options.get(itemKey(item))?.reason;
      if (can) expect(reason).toBeNull(); else expect(reason).toContain(`Needs ${COST} ${kind}`);
    }
  };
  const musketman: ProductionItem = { kind: 'Unit', unit: 'Musketman' };
  const pikeman: ProductionItem = { kind: 'Unit', unit: 'Pikeman' };
  const building = (b: BuildingKind): ProductionItem => ({ kind: 'Building', building: b });

  it('the last materials move with the build from one city to the other (#3347)', () => {
    const core = makeCore();
    core.load(coreFixture(world({ Niter: 10 }, { producing: [musketman, building('Granary')] }).s));
    agree(core, [], musketman, 'Niter', 0, musketman);
    agree(core, [{ type: 'SetProductionQueue', city: 1, queue: [building('Granary')] }], musketman, 'Niter', 10, building('Granary'));
  });

  it('buying the active build starts the next one that can be paid for (#3347)', () => {
    const core = makeCore();
    core.load(coreFixture(world({ Niter: 10 }, { producing: [building('Granary'), null], queues: [[musketman], []] }).s));
    agree(core, [], musketman, 'Niter', 10, building('Granary'));
    agree(core, [{ type: 'BuyItem', city: 1, item: building('Granary') }], musketman, 'Niter', 0, musketman);
    // A manual build clears the waiting queue.
    agree(core, [{ type: 'SetProduction', city: 1, item: building('Granary') }, { type: 'BuyItem', city: 1, item: building('Granary') }], musketman, 'Niter', 10, null);
  });

  it('a prerequisite bought this turn lets the building queued behind it start', () => {
    const core = makeCore();
    core.load(coreFixture(world({ Iron: 10 }).s));
    const queue: Order = { type: 'SetProductionQueue', city: 1, queue: [building('Workshop'), building('Forge')] };
    agree(core, [queue], pikeman, 'Iron', 10, building('Workshop'));
    agree(core, [queue, { type: 'BuyItem', city: 1, item: building('Workshop') }], pikeman, 'Iron', 0, building('Forge'));
  });

  it('a bought building keeps its materials: switching away no longer returns them', () => {
    const core = makeCore();
    core.load(coreFixture(world({ Iron: 10 }, { buildings: [['Workshop'], []], producing: [building('Forge'), null] }).s));
    const view = core.view(0), city = view.cities[0]!, option = city.detail!.options.find((o) => sameItem(o.item, pikeman))!;
    expect(liveResourceBlocker(view, city, option, pendingSpend(view, []))).toBeNull();
    const buy: Order[] = [{ type: 'BuyItem', city: 1, item: building('Forge') }];
    expect(liveResourceBlocker(view, city, option, pendingSpend(view, buy))).toContain('Needs 10 Iron: you have 0');
    expect(core.validate(0, [...buy, { type: 'SetProduction', city: 1, item: pikeman }]).map((e) => e.index)).toEqual([1]);
  });

  it('a disband makes room for the unit waiting in the queue', () => {
    const centre = fromOffset(4, 4), spots = [centre, ...neighbors(centre)];
    const core = makeCore(), { s, ids } = world({ Iron: 10 }, { units: spots.map((pos) => ({ kind: 'Spearman', pos })) });
    core.load(coreFixture(s));
    const orders: Order[] = [{ type: 'SetProductionQueue', city: 1, queue: [building('Workshop'), pikeman] }, { type: 'BuyItem', city: 1, item: building('Workshop') }];
    agree(core, orders, pikeman, 'Iron', 10, null);
    agree(core, [{ type: 'DisbandUnit', unit: ids.at(-1)! }, ...orders], pikeman, 'Iron', 0, pikeman);
  });

  it('turning off a city’s automation drops the build it queued, and only that one', () => {
    const save = coreFixture(world({ Iron: 10 }, { producing: [building('Granary'), null], queues: [[pikeman], []] }).s).replace(
      '"production_queue":[{"kind":"Unit","unit":"Pikeman"}]',
      '"build_automation":"Economy","auto_queued":{"kind":"Unit","unit":"Pikeman"},"production_queue":[{"kind":"Unit","unit":"Pikeman"}]',
    );
    const core = makeCore();
    core.load(save);
    const buy: Order = { type: 'BuyItem', city: 1, item: building('Granary') }, off: Order = { type: 'SetCityAutomation', city: 1, focus: null };
    agree(core, [off, buy], pikeman, 'Iron', 10, null);
    agree(core, [buy], pikeman, 'Iron', 0, pikeman);
    agree(core, [{ type: 'SetCityAutomation', city: 1, focus: 'Economy' }, buy], pikeman, 'Iron', 0, pikeman);
    agree(core, [{ type: 'SetProductionQueue', city: 1, queue: [building('Granary'), pikeman] }, off, buy], pikeman, 'Iron', 0, pikeman);
  });

  it('a Factory bought this turn lets the Tank queued behind it start', () => {
    const core = makeCore();
    // The Factory that stands takes 1 Steel a turn.
    core.load(coreFixture(world({ Machines: 10, Steel: 12 }, { industry: true, buildings: [['Workshop', 'Forge'], ['Workshop', 'Forge', 'Factory']] }).s));
    const tank: ProductionItem = { kind: 'Unit', unit: 'Tank' };
    const queue: Order = { type: 'SetProductionQueue', city: 1, queue: [building('Factory'), tank] };
    agree(core, [queue], tank, 'Machines', 10, building('Factory'));
    agree(core, [queue, { type: 'BuyItem', city: 1, item: building('Factory') }], tank, 'Machines', 0, tank);
  });

  it('refuses new works in the core’s words, with and without other works', () => {
    const refusals = (stock: Partial<Record<SupplyKind, number>>, other: BuildingKind[]) => {
      const core = makeCore();
      core.load(coreFixture(world(stock, { industry: true, buildings: [['Workshop', 'Forge'], other] }).s));
      const view = core.view(0), option = view.cities.find((c) => c.id === 1)!.detail!.options.find((o) => sameItem(o.item, building('Factory')))!;
      return [option.resource_blocker ?? null, inputShortage(view.stockpiles!, ['Steel'])];
    };
    const [none, sameNone] = refusals({ Steel: 4 }, ['Workshop']);
    expect(none).toMatch(/^Needs more than 10 Steel: you have 4 free\. /);
    expect(sameNone).toBe(none);
    const [taken, sameTaken] = refusals({ Steel: 11 }, ['Workshop', 'Forge', 'Factory']);
    expect(taken).toMatch(/^Needs more Steel: your other buildings take 1 a turn\. /);
    expect(sameTaken).toBe(taken);
    expect(refusals({ Steel: 12 }, ['Workshop', 'Forge', 'Factory'])).toEqual([null, null]);
  });

  it('a queued change to what works leave gives the income the core will', () => {
    const stock = { Iron: 40, Steel: 15, Oil: 40, Niter: 40, Coal: 14, Machines: 12, Silicon: 40 };
    const buildings: BuildingKind[] = ['Workshop', 'Forge', 'Factory', 'MunitionsWorks', 'ChipFab'];
    const load = (reserve: Partial<Record<SupplyKind, number>>) => {
      const { s } = world(stock, { industry: true, buildings: [buildings, buildings] });
      s.players[0].reserve = reserve;
      const core = makeCore();
      core.load(coreFixture(s));
      return core;
    };
    const plain = load({});
    const cases: Partial<Record<SupplyKind, number>>[] = [{ Steel: 20 }, { Steel: 0 }, { Iron: 40 }, { Iron: 50, Coal: 0 }, { Machines: 0, Oil: 30 }];
    for (const reserve of cases) {
      const orders = Object.entries(reserve).map(([kind, keep]): Order => ({ type: 'SetReserve', kind: kind as SupplyKind, keep }));
      expect(plain.validate(0, orders)).toEqual([]);
      const rows = (stockpiles: readonly StockpileView[]) => stockpiles.map((r) => [r.kind, r.keep, r.income]);
      expect(rows(pendingSpend(plain.view(0), orders).stock), JSON.stringify(reserve)).toEqual(rows(load(reserve).view(0).stockpiles!));
    }
  });

  it.each([false, true])('every build costs the materials the core charges (Industry %s)', (industry) => {
    const core = makeCore();
    core.load(coreFixture(world({}, { industry, buildings: [['Workshop', 'Forge', 'Factory', 'Granary', 'Mill', 'Library'], ['Workshop']] }).s));
    const view = core.view(0);
    const options = view.cities.flatMap((c) => c.detail!.options);
    expect(options.filter((o) => o.supply_needs?.length || o.supply_need).length).toBeGreaterThan(3);
    for (const o of options) expect([itemKey(o.item), itemSupplyKinds(view, o.item)]).toEqual([itemKey(o.item), o.supply_needs ?? (o.supply_need ? [o.supply_need] : [])]);
    // The app words a shortage exactly as the core does.
    for (const o of options.filter((x) => x.resource_blocker?.startsWith('Needs 10 '))) {
      expect(materialShortage(view.stockpiles!, itemSupplyKinds(view, o.item))).toBe(o.resource_blocker);
    }
  });

  it('two upgrades share a stockpile in order, and the second goes as far as it can pay for (#3695)', () => {
    const { s, ids } = world({ Munitions: 10 }, { industry: true, units: [{ kind: 'Pikeman', pos: fromOffset(4, 5) }, { kind: 'Pikeman', pos: fromOffset(4, 3) }] });
    const core = makeCore();
    core.load(coreFixture(s));
    const view = core.view(0), orders = ids.map((unit): Order => ({ type: 'UpgradeUnit', unit }));
    expect(core.validate(0, orders.slice(0, 1))).toEqual([]);
    expect(core.validate(0, orders).map((e) => e.index)).toEqual([1]);
    const second = view.units.find((u) => u.id === ids[1])!;
    const left = pendingSpend(view, orders.slice(0, 1)).available({ type: 'UpgradeUnit', unit: second.id });
    expect(freeStock(left.stock.find((r) => r.kind === 'Munitions')!)).toBe(0);
    expect(upgradeCheck(second, view, left.gold, left.stock)?.blocker).toContain('Needs 10 Munitions: you have 0');
  });

  it('an upgrade held back by a material stops at the last step it can pay for, at that step’s price', () => {
    const { s, ids } = world({ Microchips: 10, Machines: 10 }, { industry: true, units: [{ kind: 'Cavalry', pos: fromOffset(4, 5) }, { kind: 'Cavalry', pos: fromOffset(4, 3) }] });
    const core = makeCore();
    core.load(coreFixture(s));
    const view = core.view(0), orders = ids.map((unit): Order => ({ type: 'UpgradeUnit', unit }));
    expect(core.validate(0, orders)).toEqual([]);
    const second = view.units.find((u) => u.id === ids[1])!;
    expect(second.upgrade_to).toBe('AutonomousArmour');
    const left = pendingSpend(view, orders.slice(0, 1)).available({ type: 'UpgradeUnit', unit: second.id });
    const check = upgradeCheck(second, view, left.gold, left.stock)!;
    expect(check).toMatchObject({ to: 'MainBattleTank', blocker: null, heldBack: { to: 'AutonomousArmour', need: 'Microchips' } });
    expect(upgradeStepBreakdown(second.upgrade_breakdown!, second.kind, check.steps!, 'Athens').total).toBe(check.cost);
    // The core charges what the app quoted, and leaves both units where the app said.
    const forecast = pendingSpend(view, orders);
    core.endTurn({ 0: orders });
    const after = core.view(0);
    expect(ids.map((id) => after.units.find((u) => u.id === id)!.kind)).toEqual(['AutonomousArmour', 'MainBattleTank']);
    expect(after.economy.gold - view.economy.gold_per_turn.total).toBeCloseTo(forecast.gold, -2);
    expect(forecast.stock.filter((r) => r.kind === 'Microchips' || r.kind === 'Machines').map(freeStock)).toEqual([0, 0]);
  });

  it('the Upgrade command refuses a shortage in the core’s words and queues it once the materials are there', () => {
    const run = (stock: Partial<Record<SupplyKind, number>>) => {
      const { s, ids } = world(stock, { industry: true, units: [{ kind: 'Pikeman', pos: fromOffset(4, 5) }] });
      const core = makeCore();
      core.load(coreFixture(s));
      useGame.setState({ client: core, views: [core.view(0)], humans: [0], seat: 0, orders: [[]], errors: [[]], selection: { kind: 'unit', id: ids[0]! }, error: null });
      upgradeSelected();
      return { unit: ids[0]!, ...useGame.getState() };
    };
    const before = useGame.getState();
    try {
      const refused = run({});
      expect(refused.orders[0]).toEqual([]);
      expect(refused.error).toContain('Needs 10 Munitions: you have 0');
      const queued = run({ Munitions: 10 });
      expect(queued.error).toBeNull();
      expect(queued.orders[0]).toEqual([{ type: 'UpgradeUnit', unit: queued.unit }]);
      cancelSelected();
      expect(useGame.getState().orders[0]).toEqual([]);
    } finally {
      useGame.setState(before, true);
    }
  });
});

it('a buy price is explained as a sentence, with thousands grouped (#2459)', () => {
  const { client } = fixture(), view = client.view(0);
  const option = view.cities.find((c) => c.id === 1)!.detail!.options.find((o) => sameItem(o.item, spearman))!;
  const explain = (parts: [string, number][], percent = 300, discount = 0) => {
    option.buy_quote = { production: { parts, total: parts.reduce((n, [, v]) => n + v, 0) }, gold_percent: percent, discount_percent: discount, additional_settler_production: 0 };
    return previews(client, view, []).get(itemKey(spearman))!.breakdown;
  };
  expect(explain([['Listed cost', 60]])).toBe('The price is 300% of 60 Production.');
  expect(explain([['Listed cost', 60]], 200, 10)).toBe('The price is 200% of 60 Production. Banking takes 10% off.');
  expect(explain([['Listed cost', 60], ['Military Science: land units −10%', -6]])).toBe('The price is 300% of 54 Production: listed cost 60, −6 (Military Science: land units −10%).');
  expect(explain([['Listed cost', 60], ['Repair (50%)', -30]])).toBe('The price is 300% of 30 Production: listed cost 60, −30 (Repair, 50%).');
  expect(explain([['Listed cost', 60], ['Your people pay more', 10]], 200)).toBe('The price is 200% of 70 Production: listed cost 60, +10 (your people pay more).');
  expect(explain([['Listed cost', 1200], ['Sparta: non-military +50%', 600]], 300, 10)).toBe('The price is 300% of 1,800 Production: listed cost 1,200, +600 (Sparta: non-military +50%). Banking takes 10% off.');
});

describe('tile purchases', () => {
  it('price tags come from the city view and read the treasury less other queued spending', () => {
    const { client } = fixture();
    const view = client.view(0);
    const city = view.cities.find((c) => c.id === 1)!;
    const tiles = city.detail!.buyable_tiles;
    expect(tiles.length).toBeGreaterThan(0);
    expect(tiles.every((b, i) => i === 0 || tiles[i - 1].ring <= b.ring)).toBe(true);
    const cheapest = tiles[0];
    view.economy.gold = cheapest.price;
    // A queued item purchase elsewhere takes the Gold: the tile is out of reach.
    const buyCost = view.cities[1].detail!.options.find((o) => sameItem(o.item, spearman))!.buy_cost!;
    view.economy.gold = cheapest.price + buyCost - 1;
    const taken = tilePurchasePreview(city, view, [{ type: 'BuyItem', city: 2, item: spearman }], []);
    expect(taken.tags[0]).toMatchObject({ affordable: false, reason: `Need 1 more Gold` });
    expect(taken.cheapest).toBe(cheapest.price);
    // An item purchase queued in this city holds its Gold and blocks the tile control: it is never silently replaced.
    view.economy.gold = buyCost;
    const blocked = tilePurchasePreview(city, view, [{ type: 'BuyItem', city: 1, item: spearman }], []);
    expect(blocked.other).toMatchObject({ type: 'BuyItem' });
    expect(blocked.tags[0].affordable).toBe(false);
  });

  it('the queued tile reserves its price, shows the cost chip inputs and blocks every item row', () => {
    const { client } = fixture();
    const view = client.view(0);
    const city = view.cities.find((c) => c.id === 1)!;
    const tile = city.detail!.buyable_tiles[0];
    view.economy.gold = 500;
    const orders: Order[] = [{ type: 'BuyTile', city: 1, tile: tile.tile }];
    const preview = tilePurchasePreview(city, view, orders, []);
    expect(preview).toMatchObject({ price: tile.price, goldBefore: 500, funds: 500, error: null });
    expect(pendingSpend(view, orders, []).gold).toBe(500 - tile.price);
    expect(preview.tags[0]).toMatchObject({ queued: true, affordable: true });
    const reasons = [...previews(remote(), view, orders).values()].map((p) => p.reason);
    expect(reasons.every((r) => r === 'One purchase per city per turn; cancel the current purchase first.')).toBe(true);
    // A rejected order reserves nothing and shows its message.
    const failed = tilePurchasePreview(city, view, orders, [{ index: 0, message: 'Not enough Gold' }]);
    expect(failed.error).toBe('Not enough Gold');
  });

  it('a city that cannot buy shows the core reason and no price tags', () => {
    const { client } = fixture();
    const view = client.view(0);
    const city = view.cities.find((c) => c.id === 1)!;
    city.detail!.buy_tile_blocker = 'Occupied: City 1 builds and buys nothing until Peace with India';
    const preview = tilePurchasePreview(city, view, [], []);
    expect(preview.tags).toEqual([]);
    expect(preview.blocker).toContain('Occupied');
  });

  it('a queued build sets its materials aside and a purchase pays at once (#3347)', () => {
    const { client } = fixture();
    const view = client.view(0);
    view.stockpiles = [stockRow('Niter', 20)];
    const musket: ProductionItem = { kind: 'Unit', unit: 'Musketman' };
    const [c1, c2] = [1, 2].map((id) => view.cities.find((c) => c.id === id)!) as [CityView, CityView];
    const option = (c: CityView, unit: UnitKind) => {
      const o = c.detail!.options.find((x) => sameItem(x.item, { kind: 'Unit', unit }))!;
      o.supply_needs = undefined;
      o.resource_blocker = null;
      return o;
    };
    const orders: Order[] = [{ type: 'SetProductionQueue', city: 1, queue: [musket] }, { type: 'BuyItem', city: 1, item: musket }];
    const pending = pendingSpend(view, orders);
    expect(pending.stock).toMatchObject([{ kind: 'Niter', held: 10, set_aside: 10 }]);
    // City 2 has nothing left to start with; City 1 can still switch its own build, which gives the Niter back.
    expect(liveResourceBlocker(view, c2, option(c2, 'Musketman'), pending)).toBe('Needs 10 Niter: you have 0 free. How to earn Niter.');
    expect(liveResourceBlocker(view, c1, option(c1, 'Arquebusier'), pending)).toBeNull();

    // Taking a build away frees its materials for another city. A refusal about the city itself stays.
    view.stockpiles = [stockRow('Niter', 10, { aside: 10 })];
    c1.detail!.producing = musket;
    const waiting = option(c2, 'Musketman');
    waiting.resource_blocker = 'Needs 10 Niter: you have 0 free. How to earn Niter.';
    const freed = pendingSpend(view, [{ type: 'SetProductionQueue', city: 1, queue: [{ kind: 'Building', building: 'Granary' }] }]);
    expect(liveResourceBlocker(view, c2, waiting, freed)).toBeNull();
    const local = { ...waiting, resource_blocker: 'Needs a working Factory' };
    expect(liveResourceBlocker(view, c2, local, freed)).toBe(local.resource_blocker);
  });

  it('blocks a second remote city purchase when the last strategic resource is already committed, while keeping cancellation and active-building buys open (#3347)', () => {
    const { client, s } = fixture();
    s.cities[0]!.buildings.push('Workshop');
    const view = client.view(0);
    view.economy.gold = 2000;
    view.stockpiles = [stockRow('Niter', 10, { income: 2 }), stockRow('Iron', 10)];
    const musket: ProductionItem = { kind: 'Unit', unit: 'Musketman' };
    const c1 = view.cities.find((c) => c.id === 1)!;
    const c2 = view.cities.find((c) => c.id === 2)!;
    const c1Musket = c1.detail!.options.find((o) => sameItem(o.item, musket))!;
    const c2Musket = c2.detail!.options.find((o) => sameItem(o.item, musket))!;
    c1Musket.buy_blocker = null;
    c1Musket.buy_block = undefined;
    c1Musket.supply_needs = c2Musket.supply_needs = undefined;
    c1Musket.resource_blocker = null;
    c2Musket.buy_blocker = null;
    c2Musket.buy_block = undefined;
    c2Musket.resource_blocker = null;

    const buyC1: Order[] = [{ type: 'BuyItem', city: 1, item: musket }];
    // Before buying in City 1, City 2 can buy Musketman.
    expect(purchasePreviews(remote(), c2, view, [], []).options.get(itemKey(musket))?.reason).toBeNull();
    // After queueing BuyItem in City 1, City 2's Buy is blocked, while City 1's selected Buy stays cancellable.
    expect(purchasePreviews(remote(), c2, view, buyC1, []).options.get(itemKey(musket))?.reason).toBe('Needs 10 Niter: you have 0. +2\u00a0a\u00a0turn, ready in 5 turns.');
    expect(purchasePreviews(remote(), c1, view, buyC1, []).options.get(itemKey(musket))).toMatchObject({ selected: true, reason: null });
    // Cancelling City 1's Buy restores City 2's Buy.
    expect(purchasePreviews(remote(), c2, view, [], []).options.get(itemKey(musket))?.reason).toBeNull();

    // Active-building exception: buying a Forge that City 1 is already queued to build does not self-block.
    const forge: ProductionItem = { kind: 'Building', building: 'Forge' };
    const c1Forge = c1.detail!.options.find((o) => sameItem(o.item, forge))!;
    c1Forge.buy_blocker = null;
    c1Forge.buy_block = undefined;
    c1Forge.supply_needs = undefined;
    c1Forge.resource_blocker = null;
    const buildForge: Order[] = [{ type: 'SetProductionQueue', city: 1, queue: [forge] }];
    expect(purchasePreviews(remote(), c1, view, buildForge, []).options.get(itemKey(forge))?.reason).toBeNull();
  });
});
