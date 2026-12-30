import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import type { GameClient } from '../client';
import { itemKey, sameItem, TECHS, treeTechs } from '../data';
import { fromOffset, neighbors } from '../hex';
import { FixtureClient, beginWonder } from '../test/fixtureEngine';
import { idxOf } from '../test/fixtureEngine';
import { connectForTrade, createState, makeStandardSetup, spawnUnit } from '../test/fixtureEngine';
import type { MCity } from '../test/fixtureState';
import { RemoteClient } from '../remote';
import { coreFixture } from '../test/coreFixture';
import { FakeSocket } from '../test/fakeSocket';
import type { Order, OrderError, PlayerView, ProductionItem, UnitKind } from '../types';
import { renderToStaticMarkup } from 'react-dom/server';
import { cancelSelected, upgradeSelected } from '../commands';
import { useGame } from '../store';
import { WasmClient } from '../wasmClient';
import { liveResourceBlocker, pendingSpend, pendingSupply, purchasePreviews, tilePurchasePreview } from './productionPurchases';
import { industryChips, supplyChip } from './SupplyChips';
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
  it('opens an online hangar purchase only when the disband also leaves enough signed supply', () => {
    const { client } = fixture();
    const view = client.view(0);
    const bomber: ProductionItem = { kind: 'Unit', unit: 'Bomber' };
    const city = view.cities.find((c) => c.id === 1)!;
    const option = city.detail!.options.find((o) => sameItem(o.item, bomber))!;
    option.buy_cost = 100;
    option.buy_block = 'no_spawn_tile';
    option.buy_blocker = 'The hangar is full: a city bases 3 aircraft';
    option.supply_need = 'Oil';
    option.resource_blocker = 'No Oil to spare.';
    view.aircraft = [900, 901, 902].map((id) => ({ id, owner: 0, kind: 'Bomber', city: 1, hp: 100 }));
    const oil = view.supply!.find((entry) => entry.resource === 'Oil')!;
    oil.revealed = true;
    oil.spare = 0;
    const disband: Order = { type: 'DisbandUnit', unit: 900 };
    const reason = (orders: Order[], errors: OrderError[] = []) => previews(remote(), view, orders, errors).get(itemKey(bomber))?.reason;

    expect(reason([])).toBe(option.buy_blocker);
    expect(reason([disband])).toBeNull();
    expect(reason([disband], [{ index: 0, message: 'Refused' }])).toBe(option.buy_blocker);
    expect(reason([{ type: 'Rebase', plane: 900, to: 2 }, disband])).toBe(option.buy_blocker);
    oil.spare = -1;
    expect(reason([disband])).toBe(option.resource_blocker);
  });

  it('reserves a queued Siege upgrade before a later purchase even when Siege appears last', () => {
    const { client, unit } = fixture();
    const view = client.view(0);
    view.units.find((u) => u.id === unit.id)!.siege_offer = { price: { total: 75, parts: [['Siege', 75]] }, blocker: null };
    const order: Order = { type: 'UpgradeSiege', unit: unit.id };
    const forecast = pendingSpend(view, [order], []);
    expect(forecast.gold).toBe(view.economy.gold - 75);
    expect(forecast.before({ type: 'BuyItem', city: 1, item: spearman }).gold).toBe(view.economy.gold - 75);
    expect(forecast.supply.get('Iron')).toBe(1);
  });

  it('reserves an aircraft upgrade after city purchases, in aircraft id order', () => {
    const { client } = fixture();
    const view = client.view(0);
    view.aircraft = [{ id: 900, owner: 0, kind: 'Fighter', city: 1, hp: 100, upgrade_cost: 200, upgrade_options: [{ via: 'StealthFighter', to: 'StealthFighter', cost: 200 }] }, { id: 901, owner: 0, kind: 'Bomber', city: 1, hp: 100, upgrade_cost: 150, upgrade_options: [{ via: 'StealthBomber', to: 'StealthBomber', cost: 150 }] }];
    const orders: Order[] = [{ type: 'UpgradeAircraft', plane: 901 }, { type: 'UpgradeAircraft', plane: 900 }];
    const forecast = pendingSpend(view, orders, []);
    expect(forecast.before(orders[0] as Extract<Order, { type: 'UpgradeAircraft' }>, 0).gold).toBe(view.economy.gold - 200);
    expect(forecast.before({ type: 'BuyItem', city: 1, item: spearman }).gold).toBe(view.economy.gold);
    expect(forecast.gold).toBe(view.economy.gold - 350);
    expect(forecast.supply.get('Silicon')).toBe(2);
  });

  it('blocks a new city buy when the queued aircraft upgrade needs the remaining Gold', () => {
    const { client, disband } = fixture();
    const view = client.view(0);
    const option = view.cities[0].detail!.options.find((o) => sameItem(o.item, spearman))!;
    view.aircraft = [{ id: 900, owner: 0, kind: 'Fighter', city: 1, hp: 100, upgrade_cost: 200, upgrade_options: [{ via: 'StealthFighter', to: 'StealthFighter', cost: 200 }] }];
    view.economy.gold = option.buy_cost! + 199;
    const orders: Order[] = [{ type: 'UpgradeAircraft', plane: 900 }, disband];
    expect(previews(remote(), view, orders).get(itemKey(spearman))?.reason).toBe(`Costs ${option.buy_cost} Gold. You have ${option.buy_cost! - 1}.`);
  });

  it('walks a mixed queue by resolution phase, using each core view price and supply need', () => {
    const { client, unit } = fixture();
    const view = client.view(0);
    view.economy.gold = 1000;
    view.units.find((u) => u.id === unit.id)!.siege_offer = { price: { total: 70, parts: [['Siege', 70]] }, blocker: null };
    view.units.push({ ...view.units[0], id: 99, upgrade_cost: 120, upgrade_breakdown: { total: 120, parts: [['Upgrade', 120]] }, upgrade_need: 'Iron' });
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
    expect(forecast.supply.get('Iron')).toBe(2);
    expect(forecast.supply.get('Silicon')).toBe(1);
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
  let clientCall: <T>(view: PlayerView, call: Record<string, unknown>) => T;
  beforeAll(async () => {
    const path = '../wasm-pkg/legatum.js';
    const mod = await import(/* @vite-ignore */ path);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
    clientCall = <T,>(view: PlayerView, call: Record<string, unknown>) => JSON.parse(mod.Game.client_call(JSON.stringify(view), JSON.stringify(call))) as T;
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

  it('matches local validation when moving the last strategic reservation between cities without changing total supply (#3347)', () => {
    const setup = makeStandardSetup('700001', 'Athens', 'India', 'P0', 'P1');
    setup.width = setup.height = 20;
    setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
    const initial = createState(setup);
    initial.units = [];
    initial.nextUnitId = 0;
    initial.terrain.fill('Grassland');
    initial.resource!.fill(null);
    initial.ruin.fill(0);
    initial.owner.fill(-1);
    initial.tileCity.fill(-1);
    for (const p of initial.players) {
      p.gold = 2000;
      p.techs = [...TECHS];
      p.explored.fill(1);
    }
    const musket: ProductionItem = { kind: 'Unit', unit: 'Musketman' };
    const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
    initial.cities = [4, 13].map((col, i): MCity => ({
      id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
      population: 8, food: 0, prod: 0, producing: i === 0 ? musket : granary, bought: null,
      buildings: [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
    }));
    initial.nextCityId = 3;
    for (const c of initial.cities) {
      for (const h of [c.pos, ...neighbors(c.pos)]) {
        initial.owner[idxOf(initial, h)] = c.owner;
        initial.tileCity[idxOf(initial, h)] = c.id;
      }
    }
    // One unimproved Niter deposit gives 2 Niter; add 1 existing Musketman so 1 Niter is in use,
    // 1 Niter is held by City 1's Musketman build, and 0 Niter is spare.
    const deposit = neighbors(initial.cities[0]!.pos)[0]!;
    initial.resource![idxOf(initial, deposit)] = 'Niter';
    spawnUnit(initial, 0, 'Musketman', fromOffset(8, 8), false);

    const wasm = makeCore();
    wasm.load(coreFixture(initial));
    const view = wasm.view(0);
    const niter = view.supply!.find((e) => e.resource === 'Niter')!;
    expect(niter.supplied.total).toBe(2);
    expect(niter.spare).toBe(0);

    const c1 = view.cities.find((c) => c.id === 1)!;
    const c2 = view.cities.find((c) => c.id === 2)!;
    // Before switching: City 1 holds the reservation (can buy), City 2 has a resource blocker.
    expect(purchasePreviews(remote(), c1, view, [], []).options.get(itemKey(musket))?.reason).toBeNull();
    expect(purchasePreviews(remote(), c2, view, [], []).options.get(itemKey(musket))?.reason).toBeTruthy();

    // Transfer the last reservation from City 1 -> City 2 (net supply delta = 0).
    const transfer: Order[] = [
      { type: 'SetProductionQueue', city: 1, queue: [granary] },
      { type: 'SetProductionQueue', city: 2, queue: [musket] },
    ];
    expect(wasm.validate(0, transfer)).toEqual([]);

    // Core refuses BuyItem in City 1 (lost its reservation) and allows BuyItem in City 2 (holds it now).
    const buyA: Order[] = [...transfer, { type: 'BuyItem', city: 1, item: musket }];
    const buyB: Order[] = [...transfer, { type: 'BuyItem', city: 2, item: musket }];
    expect(wasm.validate(0, buyA).some((e) => e.index === 2)).toBe(true);
    expect(wasm.validate(0, buyB)).toEqual([]);

    // Remote preview matches local validation on both cities.
    const remoteA = purchasePreviews(remote(), c1, view, transfer, []).options.get(itemKey(musket))?.reason;
    const remoteB = purchasePreviews(remote(), c2, view, transfer, []).options.get(itemKey(musket))?.reason;
    const localA = purchasePreviews(wasm, c1, view, transfer, []).options.get(itemKey(musket))?.reason;
    const localB = purchasePreviews(wasm, c2, view, transfer, []).options.get(itemKey(musket))?.reason;
    expect(Boolean(remoteA)).toBe(true);
    expect(Boolean(localA)).toBe(true);
    expect(remoteB).toBeNull();
    expect(localB).toBeNull();
  });

  it.each([true, false] as const)('paired Industry=%s University -> Forge availability and TrenchInfantry Iron override match the engine and Rust client (#3347)', (industry) => {
    const setup = makeStandardSetup('700002', 'Athens', 'India', 'P0', 'P1');
    setup.width = setup.height = 20;
    setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
    setup.rule_experiments = { ...setup.rule_experiments, industry };
    const initial = createState(setup);
    initial.units = [];
    initial.nextUnitId = 0;
    initial.terrain.fill('Grassland');
    initial.resource!.fill(null);
    initial.ruin.fill(0);
    initial.owner.fill(-1);
    initial.tileCity.fill(-1);
    for (const p of initial.players) {
      p.gold = 5000;
      p.techs = [...TECHS];
      p.explored.fill(1);
    }
    initial.cities = [4, 13].map((col, i): MCity => ({
      id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
      population: 8, food: 0, prod: 0, producing: null, bought: null,
      buildings: i === 0 ? ['Library'] : ['Workshop'],
      hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
    }));
    initial.nextCityId = 3;
    for (const c of initial.cities) {
      for (const h of [c.pos, ...neighbors(c.pos)]) {
        initial.owner[idxOf(initial, h)] = c.owner;
        initial.tileCity[idxOf(initial, h)] = c.id;
      }
    }
    // One unimproved Iron deposit gives 2 Iron; in Industry #3691 Pikeman is free so 1 Forge
    // in City 1 uses 1 Iron -> exactly 1 spare Iron (for University/Forge parity check).
    const ironDeposit = neighbors(initial.cities[0]!.pos)[0]!;
    initial.resource![idxOf(initial, ironDeposit)] = 'Iron';
    initial.cities[0]!.buildings.push('Workshop', 'Forge');

    const wasm = makeCore();
    wasm.load(coreFixture(initial));
    const view = wasm.view(0);
    const iron = view.supply!.find((e) => e.resource === 'Iron')!;
    expect(iron.supplied.total).toBe(2);
    expect(iron.spare).toBe(1);

    const c2 = view.cities.find((c) => c.id === 2)!;
    const university: ProductionItem = { kind: 'Building', building: 'University' };
    const forge: ProductionItem = { kind: 'Building', building: 'Forge' };
    const trench: ProductionItem = { kind: 'Unit', unit: 'TrenchInfantry' };
    const c2ForgeOpt = c2.detail!.options.find((o) => sameItem(o.item, forge))!;

    // 1. Building University in City 1 -> Forge availability in City 2 (compared against the real engine).
    const queueUni: Order[] = [{ type: 'SetProductionQueue', city: 1, queue: [university] }];
    const queueUniAndForge: Order[] = [...queueUni, { type: 'SetProductionQueue', city: 2, queue: [forge] }];
    const engineBuildErrs = wasm.validate(0, queueUniAndForge);
    const pendingBuild = pendingSupply(view, queueUni, []);
    const tsBuildBlocker = liveResourceBlocker(view, c2, c2ForgeOpt, pendingBuild);
    const tsBuildChip = supplyChip(view, iron, queueUni, []);
    const rustBuildIron = clientCall<{ chip: { resource: string; short: boolean }; spare: number; queued?: unknown[] }[]>(view, { m: 'supply', orders: queueUni, errors: [] })
      .find((t) => t.chip.resource === 'Iron')!;

    // 2. Buying University in City 1 -> Forge build & remote BuyItem availability in City 2.
    const buyUni: Order[] = [{ type: 'BuyItem', city: 1, item: university }];
    const buyUniAndForge: Order[] = [...buyUni, { type: 'SetProductionQueue', city: 2, queue: [forge] }];
    const buyUniAndBuyForge: Order[] = [...buyUni, { type: 'BuyItem', city: 2, item: forge }];
    const engineBuyBuildErrs = wasm.validate(0, buyUniAndForge);
    const engineBuyBuyErrs = wasm.validate(0, buyUniAndBuyForge);
    const pendingBuy = pendingSupply(view, buyUni, []);
    const tsBuyBlocker = liveResourceBlocker(view, c2, c2ForgeOpt, pendingBuy);
    const remoteBuyForge = purchasePreviews(remote(), c2, view, buyUni, []).options.get(itemKey(forge))?.reason;
    const localBuyForge = purchasePreviews(wasm, c2, view, buyUni, []).options.get(itemKey(forge))?.reason;
    const rustBuyIron = clientCall<{ chip: { resource: string; short: boolean }; spare: number; queued?: unknown[] }[]>(view, { m: 'supply', orders: buyUni, errors: [] })
      .find((t) => t.chip.resource === 'Iron')!;

    if (industry) {
      // Industry ON: University uses no Iron, so 1 Iron stays spare and City 2's Forge stays available.
      expect(engineBuildErrs).toEqual([]);
      expect(engineBuyBuildErrs).toEqual([]);
      expect(engineBuyBuyErrs).toEqual([]);
      expect(pendingBuild.effectiveSupply(iron).spare).toBe(1);
      expect(rustBuildIron.spare).toBe(1);
      expect(tsBuildChip.spare).toBe(1);
      expect(tsBuildBlocker).toBeNull();
      expect(pendingBuy.effectiveSupply(iron).spare).toBe(1);
      expect(rustBuyIron.spare).toBe(1);
      expect(tsBuyBlocker).toBeNull();
      expect(remoteBuyForge).toBeNull();
      expect(localBuyForge).toBeNull();
    } else {
      // Industry OFF: University consumes that last Iron, so 0 Iron stays spare and City 2's Forge is blocked.
      expect(engineBuildErrs.some((e) => e.index === 1)).toBe(true);
      expect(engineBuyBuildErrs.some((e) => e.index === 1)).toBe(true);
      expect(engineBuyBuyErrs.some((e) => e.index === 1)).toBe(true);
      expect(pendingBuild.effectiveSupply(iron).spare).toBe(0);
      expect(rustBuildIron.spare).toBe(0);
      expect(tsBuildChip.spare).toBe(0);
      expect(tsBuildChip.short).toBe(true);
      expect(rustBuildIron.chip.short).toBe(true);
      expect(tsBuildBlocker).toBeTruthy();
      expect(pendingBuy.effectiveSupply(iron).spare).toBe(0);
      expect(rustBuyIron.spare).toBe(0);
      expect(tsBuyBlocker).toBeTruthy();
      expect(remoteBuyForge).toBeTruthy();
      expect(localBuyForge).toBeTruthy();
    }

    // 3. Under Industry #3691, TrenchInfantry consumes Munitions (Niter + Coal), NOT raw Iron,
    // so queuing TrenchInfantry leaves the sole spare Iron free for City 2's Forge!
    const queueTrench: Order[] = [{ type: 'SetProductionQueue', city: 1, queue: [trench] }];
    const queueTrenchAndForge: Order[] = [...queueTrench, { type: 'SetProductionQueue', city: 2, queue: [forge] }];
    const engineTrenchErrs = wasm.validate(0, queueTrenchAndForge);
    const pendingTrench = pendingSupply(view, queueTrench, []);
    const rustTrenchIron = clientCall<{ chip: { resource: string }; spare: number }[]>(view, { m: 'supply', orders: queueTrench, errors: [] })
      .find((t) => t.chip.resource === 'Iron')!;
    expect(pendingTrench.effectiveSupply(iron).spare).toBe(1);
    expect(rustTrenchIron.spare).toBe(1);
    expect(Boolean(liveResourceBlocker(view, c2, c2ForgeOpt, pendingTrench))).toBe(false);
    expect(engineTrenchErrs.some((e) => e.index === 1)).toBe(false);
  });

  it('preserves active Machines and Microchip training reservations on remote/local Industry purchases and live Machines chips (#3347)', () => {
    const buildIndustryFixture = (factories: number, siliconDeposits: number) => {
      const setup = makeStandardSetup('700003', 'Athens', 'India', 'P0', 'P1');
      setup.width = setup.height = 20;
      setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
      setup.rule_experiments = { ...setup.rule_experiments, industry: true };
      const initial = createState(setup);
      initial.units = [];
      initial.nextUnitId = 0;
      initial.terrain.fill('Grassland');
      initial.resource!.fill(null);
      initial.improved!.fill(0);
      initial.ruin.fill(0);
      initial.owner.fill(-1);
      initial.tileCity.fill(-1);
      for (const p of initial.players) {
        p.gold = 10000;
        p.techs = [...treeTechs(true)];
        p.explored.fill(1);
      }
      initial.cities = [4, 13].map((col, i): MCity => ({
        id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
        population: 10, food: 0, prod: 0, producing: null, bought: null,
        buildings: i < factories ? ['Workshop', 'Forge', 'Factory'] : ['Workshop', 'Forge'],
        hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
      }));
      initial.cities[0]!.buildings.push('ChipFab');
      initial.nextCityId = 3;
      for (const c of initial.cities) {
        for (const h of [c.pos, ...neighbors(c.pos)]) {
          initial.owner[idxOf(initial, h)] = c.owner;
          initial.tileCity[idxOf(initial, h)] = c.id;
        }
      }
      const c1Ring = neighbors(initial.cities[0]!.pos);
      const c2Ring = neighbors(initial.cities[1]!.pos);
      // 2 Iron (with Mine -> 3 Iron, enough for 2 Forges), 2 Oil (1 unimproved Oil deposit),
      // and optional Silicon (1 deposit = 2 Silicon, one Combat Drone starts a batch and leaves 1 spare Microchip).
      initial.resource![idxOf(initial, c1Ring[0]!)] = 'Iron';
      initial.improved![idxOf(initial, c1Ring[0]!)] = 1;
      initial.resource![idxOf(initial, c1Ring[1]!)] = 'Oil';
      if (siliconDeposits > 0) {
        initial.resource![idxOf(initial, c2Ring[0]!)] = 'Silicon';
        spawnUnit(initial, 0, 'CombatDrone', fromOffset(8, 8), false);
      }
      const wasm = makeCore();
      wasm.load(coreFixture(initial));
      return wasm;
    };

    const tank: ProductionItem = { kind: 'Unit', unit: 'Tank' };
    const armour: ProductionItem = { kind: 'Unit', unit: 'AutonomousArmour' };

    // Case 1a: 1 working Factory (1 Machine), 2 Oil, 0 Machines used.
    // Queue SetProduction Tank in City 1 -> BuyItem Tank in City 1 must be blocked in both local & remote.
    const steelLimited = buildIndustryFixture(1, 0);
    const v1 = steelLimited.view(0);
    expect(v1.industry!.machines_supply).toBe(1);
    expect(v1.supply!.find((s) => s.resource === 'Oil')!.spare).toBe(2);
    const c1v1 = v1.cities.find((c) => c.id === 1)!;
    const queueTank: Order[] = [{ type: 'SetProduction', city: 1, item: tank }];
    const queueAndBuyTank: Order[] = [...queueTank, { type: 'BuyItem', city: 1, item: tank }];
    expect(steelLimited.validate(0, queueAndBuyTank).some((e) => e.index === 1)).toBe(true);
    expect(purchasePreviews(steelLimited, c1v1, v1, queueTank, []).options.get(itemKey(tank))?.reason).toBeTruthy();
    expect(purchasePreviews(remote(), c1v1, v1, queueTank, []).options.get(itemKey(tank))?.reason).toBeTruthy();
    // Cancelling the queued Tank restores BuyItem Tank, and an already-selected BuyItem Tank stays cancellable.
    expect(purchasePreviews(remote(), c1v1, v1, [], []).options.get(itemKey(tank))?.reason).toBeNull();
    const buyTankOnly: Order[] = [{ type: 'BuyItem', city: 1, item: tank }];
    expect(purchasePreviews(remote(), c1v1, v1, buyTankOnly, []).options.get(itemKey(tank))).toMatchObject({ selected: true, reason: null });

    // Live Machines chip and MachinesTip update when queuing Tank in the Steel-limited empire (Oil still has 1 spare).
    const indQueued = industryChips(v1, queueTank, []);
    expect(indQueued.machines.spare).toBe(0);
    expect(indQueued.machines.used).toBe(1);
    expect(indQueued.machines.summary).toContain('0 of 1 spare (0 in use, 1 queued this turn)');
    const tipHtml = renderToStaticMarkup(indQueued.machines.tip);
    expect(tipHtml).toContain('Queued: Tank in City 1');
    expect(tipHtml).toContain('<span>Spare</span><span>0</span>');
    // And City 2 (if given a Factory) sees Tank blocked on Machines even while Oil has 1 spare.
    const c2Factory = { ...v1.cities.find((c) => c.id === 2)!, detail: { ...c1v1.detail!, producing: null } };
    const c2TankOpt = c2Factory.detail.options.find((o) => sameItem(o.item, tank))!;
    expect(liveResourceBlocker(v1, c2Factory, c2TankOpt, pendingSupply(v1, queueTank, []))).toContain('Machines');
    expect(liveResourceBlocker(v1, c2Factory, c2TankOpt, pendingSupply(v1, [], []))).toBeNull();

    // Case 1b: Two working Factories, one Chip Fab, one Combat Drone using half a batch.
    // Queue SetProduction AutonomousArmour in City 1 -> BuyItem AutonomousArmour in City 1 must be blocked on Microchips.
    const siliconLimited = buildIndustryFixture(2, 1);
    const v2 = siliconLimited.view(0);
    expect(v2.industry!.machines_supply).toBe(2);
    expect(v2.supply!.find((s) => s.resource === 'Silicon')!.spare).toBe(1);
    const c1v2 = v2.cities.find((c) => c.id === 1)!;
    // The second Fab needs the spare Machine. A pending Tank takes it.
    const fabCity = v2.cities.find((c) => c.id === 2)!;
    const fab = fabCity.detail!.options.find((o) => o.item.kind === 'Building' && o.item.building === 'ChipFab')!;
    expect(liveResourceBlocker(v2, fabCity, fab, pendingSupply(v2, [], []))).toBeNull();
    expect(liveResourceBlocker(v2, fabCity, fab, pendingSupply(v2, queueTank, []))).toContain('Microchips');
    expect(siliconLimited.validate(0, [...queueTank, { type: 'SetProduction', city: 2, item: fab.item }]).some((e) => e.index === 1)).toBe(true);
    const queueArmour: Order[] = [{ type: 'SetProduction', city: 1, item: armour }];
    const queueAndBuyArmour: Order[] = [...queueArmour, { type: 'BuyItem', city: 1, item: armour }];
    expect(siliconLimited.validate(0, queueAndBuyArmour).some((e) => e.index === 1)).toBe(true);
    expect(purchasePreviews(siliconLimited, c1v2, v2, queueArmour, []).options.get(itemKey(armour))?.reason).toBeTruthy();
    expect(purchasePreviews(remote(), c1v2, v2, queueArmour, []).options.get(itemKey(armour))?.reason).toContain('Microchip');
    expect(pendingSupply(v2, queueArmour).net.get('Silicon') ?? 0).toBe(0);
    expect(industryChips(v2, queueArmour).microchips).toMatchObject({ used: 2, spare: 0 });
    // Selected BuyItem AutonomousArmour alone stays cancellable.
    const buyArmourOnly: Order[] = [{ type: 'BuyItem', city: 1, item: armour }];
    expect(purchasePreviews(remote(), c1v2, v2, buyArmourOnly, []).options.get(itemKey(armour))).toMatchObject({ selected: true, reason: null });

    // Case 2: Unchanged Silicon shortage (2 free Machines, 2 spare Oil, 0 spare Silicon).
    // Queue Tank in City 1 (Oil changes 2 -> 1, Silicon unchanged at 0) -> AutonomousArmour in City 2 stays blocked on Silicon!
    const zeroSilicon = buildIndustryFixture(2, 0);
    const v3 = zeroSilicon.view(0);
    expect(v3.industry!.machines_supply).toBe(2);
    expect(v3.supply!.find((s) => s.resource === 'Oil')!.spare).toBe(2);
    expect(v3.supply!.find((s) => s.resource === 'Silicon')!.spare).toBe(0);
    const c2v3 = v3.cities.find((c) => c.id === 2)!;
    const c2ArmourOpt = c2v3.detail!.options.find((o) => sameItem(o.item, armour))!;
    expect(c2ArmourOpt.resource_blocker).toContain('Silicon');
    const queueTankAndArmour: Order[] = [
      { type: 'SetProduction', city: 1, item: tank },
      { type: 'SetProduction', city: 2, item: armour },
    ];
    expect(zeroSilicon.validate(0, queueTankAndArmour).some((e) => e.index === 1)).toBe(true);
    const liveArmourBlocker = liveResourceBlocker(v3, c2v3, c2ArmourOpt, pendingSupply(v3, queueTank, []));
    expect(liveArmourBlocker).toContain('Silicon');
    // Cancelling Tank still keeps the original Silicon refusal intact.
    expect(liveResourceBlocker(v3, c2v3, c2ArmourOpt, pendingSupply(v3, [], []))).toContain('Silicon');
  });

  it('projects Haber-Bosch Steel diversion, synthetic Niter on BuyItem, and TS/Rust Oil-vs-Steel alert parity (#3347)', () => {
    const buildAmmoniaFixture = (factories: number, oilDeposits: number) => {
      const setup = makeStandardSetup('700004', 'Athens', 'India', 'P0', 'P1');
      setup.width = setup.height = 22;
      setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
      setup.rule_experiments = { ...setup.rule_experiments, industry: true };
      const initial = createState(setup);
      initial.units = [];
      initial.nextUnitId = 0;
      initial.terrain.fill('Grassland');
      initial.resource!.fill(null);
      initial.improved!.fill(0);
      initial.ruin.fill(0);
      initial.owner.fill(-1);
      initial.tileCity.fill(-1);
      for (const p of initial.players) {
        p.gold = 20000;
        p.techs = [...treeTechs(true)];
        p.explored.fill(1);
      }
      const cols = factories >= 3 ? [3, 10, 17] : [4, 13];
      initial.cities = cols.map((col, i): MCity => ({
        id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
        population: 10, food: 0, prod: 0, producing: null, bought: null,
        buildings: i < factories ? ['Workshop', 'Forge', 'Factory'] : ['Granary', 'Mill'],
        hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
      }));
      initial.nextCityId = cols.length + 1;
      for (const c of initial.cities) {
        for (const h of [c.pos, ...neighbors(c.pos)]) {
          initial.owner[idxOf(initial, h)] = c.owner;
          initial.tileCity[idxOf(initial, h)] = c.id;
        }
      }
      const c1Ring = neighbors(initial.cities[0]!.pos);
      const c2Ring = neighbors(initial.cities[1]!.pos);
      // Enough Iron for up to 3 Forges (1 mined Iron deposit = 3 Iron).
      initial.resource![idxOf(initial, c1Ring[0]!)] = 'Iron';
      initial.improved![idxOf(initial, c1Ring[0]!)] = 1;
      for (let i = 0; i < oilDeposits; i++) {
        initial.resource![idxOf(initial, c1Ring[1 + i]!)] = 'Oil';
      }
      // Improved grassland Farm in City 2 so Fertilizer Works is buildable there (0 Niter at turn start).
      initial.improved![idxOf(initial, c2Ring[0]!)] = 1;
      const wasm = makeCore();
      wasm.load(coreFixture(initial));
      return wasm;
    };

    const tank: ProductionItem = { kind: 'Unit', unit: 'Tank' };
    const plant: ProductionItem = { kind: 'Building', building: 'HaberBoschPlant' };
    const works: ProductionItem = { kind: 'Building', building: 'FertilizerWorks' };

    // 1. Haber-Bosch conversion vs Tank (both orders, replacement, and cancellation) + Fertilizer Works.
    const ammonia = buildAmmoniaFixture(1, 1);
    const v = ammonia.view(0);
    expect(v.industry!.steel_supply).toBe(1);
    expect(v.industry!.machines_supply).toBe(1);
    expect(v.supply!.find((s) => s.resource === 'Oil')!.spare).toBe(2);
    expect(v.supply!.find((s) => s.resource === 'Niter')!.spare).toBe(0);
    const c1 = v.cities.find((c) => c.id === 1)!;
    const c2 = v.cities.find((c) => c.id === 2)!;
    const c1TankOpt = c1.detail!.options.find((o) => sameItem(o.item, tank))!;
    const c1PlantOpt = c1.detail!.options.find((o) => sameItem(o.item, plant))!;
    const c2WorksOpt = c2.detail!.options.find((o) => sameItem(o.item, works))!;

    // 1a. Queue SetProduction(HaberBoschPlant) -> BuyItem(Tank) blocked in both engine & remote;
    // Machines & Steel chips drop to 0 supply/spare; replacing Plant with SetProduction(Tank) IS allowed.
    const queuePlant: Order[] = [{ type: 'SetProduction', city: 1, item: plant }];
    expect(ammonia.validate(0, [...queuePlant, { type: 'BuyItem', city: 1, item: tank }]).some((e) => e.index === 1)).toBe(true);
    expect(purchasePreviews(ammonia, c1, v, queuePlant, []).options.get(itemKey(tank))?.reason).toBeTruthy();
    expect(purchasePreviews(remote(), c1, v, queuePlant, []).options.get(itemKey(tank))?.reason).toContain('Machines');
    expect(liveResourceBlocker(v, c1, c1TankOpt, pendingSupply(v, queuePlant, []))).toBeNull();
    const indPlant = industryChips(v, queuePlant, []);
    expect(indPlant.steel.supply).toBe(0);
    expect(indPlant.steel.spare).toBe(0);
    expect(indPlant.machines.supply).toBe(0);
    expect(indPlant.machines.spare).toBe(0);
    // Cancelling Plant restores BuyItem(Tank) and 1 spare Machine.
    expect(purchasePreviews(remote(), c1, v, [], []).options.get(itemKey(tank))?.reason).toBeNull();
    expect(industryChips(v, [], []).machines.spare).toBe(1);

    // 1b. Reverse order: SetProduction(Tank) -> BuyItem(HaberBoschPlant) blocked in both engine & remote,
    // while replacing Tank with SetProduction(HaberBoschPlant) IS allowed, and selected BuyItem(Plant) stays cancellable.
    const queueTank: Order[] = [{ type: 'SetProduction', city: 1, item: tank }];
    expect(ammonia.validate(0, [...queueTank, { type: 'BuyItem', city: 1, item: plant }]).some((e) => e.index === 1)).toBe(true);
    expect(purchasePreviews(ammonia, c1, v, queueTank, []).options.get(itemKey(plant))?.reason).toBeTruthy();
    expect(purchasePreviews(remote(), c1, v, queueTank, []).options.get(itemKey(plant))?.reason).toContain('Steel');
    expect(liveResourceBlocker(v, c1, c1PlantOpt, pendingSupply(v, queueTank, []))).toBeNull();
    const buyPlantOnly: Order[] = [{ type: 'BuyItem', city: 1, item: plant }];
    expect(purchasePreviews(remote(), c1, v, buyPlantOnly, []).options.get(itemKey(plant))).toMatchObject({ selected: true, reason: null });

    // 1c. Building Plant produces NO Niter (Works blocked), while Buying Plant immediately yields +2 Niter (Works allowed)
    // in engine, TS, and Rust client_call.
    const niterView = v.supply!.find((s) => s.resource === 'Niter')!;
    expect(ammonia.validate(0, [...queuePlant, { type: 'SetProduction', city: 2, item: works }]).some((e) => e.index === 1)).toBe(true);
    expect(liveResourceBlocker(v, c2, c2WorksOpt, pendingSupply(v, queuePlant, []))).toBeTruthy();
    expect(supplyChip(v, niterView, queuePlant, []).spare).toBe(0);
    expect(clientCall<{ chip: { resource: string }; spare: number }[]>(v, { m: 'supply', orders: queuePlant, errors: [] }).find((t) => t.chip.resource === 'Niter')!.spare).toBe(0);

    expect(ammonia.validate(0, [...buyPlantOnly, { type: 'SetProduction', city: 2, item: works }])).toEqual([]);
    expect(liveResourceBlocker(v, c2, c2WorksOpt, pendingSupply(v, buyPlantOnly, []))).toBeNull();
    expect(supplyChip(v, niterView, buyPlantOnly, []).spare).toBe(2);
    expect(clientCall<{ chip: { resource: string }; spare: number }[]>(v, { m: 'supply', orders: buyPlantOnly, errors: [] }).find((t) => t.chip.resource === 'Niter')!.spare).toBe(2);

    // 2. Oil-limited vs Steel-limited Oil.short parity between TS supplyChip and Rust client_call.
    // 2a. Oil-limited: 3 working Factories (3 Steel), 2 Oil, queue 2 Tank buys in distinct cities -> Oil.short === true on both!
    const oilLimited = buildAmmoniaFixture(3, 1);
    const vOil = oilLimited.view(0);
    expect(vOil.industry!.steel_supply).toBe(3);
    expect(vOil.supply!.find((s) => s.resource === 'Oil')!.spare).toBe(2);
    const buyTwoTanks: Order[] = [
      { type: 'BuyItem', city: 1, item: tank },
      { type: 'BuyItem', city: 2, item: tank },
    ];
    expect(oilLimited.validate(0, buyTwoTanks)).toEqual([]);
    const oilSupplyView = vOil.supply!.find((s) => s.resource === 'Oil')!;
    const tsOilLimited = supplyChip(vOil, oilSupplyView, buyTwoTanks, []);
    const rustOilLimited = clientCall<{ chip: { resource: string; short: boolean }; spare: number }[]>(vOil, { m: 'supply', orders: buyTwoTanks, errors: [] })
      .find((t) => t.chip.resource === 'Oil')!;
    expect(tsOilLimited.spare).toBe(0);
    expect(rustOilLimited.spare).toBe(0);
    expect(tsOilLimited.short).toBe(true);
    expect(rustOilLimited.chip.short).toBe(true);
    expect(industryChips(vOil, buyTwoTanks, []).machines.short).toBe(true);

    // 2b. Steel-limited: 1 working Factory (1 Steel), 2 Oil, queue 1 Tank buy -> Oil.short === false on both, Machines.short === true!
    const buyOneTank: Order[] = [{ type: 'BuyItem', city: 1, item: tank }];
    const tsSteelLimited = supplyChip(v, v.supply!.find((s) => s.resource === 'Oil')!, buyOneTank, []);
    const rustSteelLimited = clientCall<{ chip: { resource: string; short: boolean }; spare: number }[]>(v, { m: 'supply', orders: buyOneTank, errors: [] })
      .find((t) => t.chip.resource === 'Oil')!;
    expect(tsSteelLimited.spare).toBe(1);
    expect(rustSteelLimited.spare).toBe(1);
    expect(tsSteelLimited.short).toBe(false);
    expect(rustSteelLimited.chip.short).toBe(false);
    expect(industryChips(v, buyOneTank, []).machines.short).toBe(true);

    // 2c. Equal-limited (2 Steel, 2 Oil, 2 Tank buys -> core checks Steel before Oil) -> Oil.short === false on both!
    const equalLimited = buildAmmoniaFixture(2, 1);
    const vEq = equalLimited.view(0);
    expect(vEq.industry!.steel_supply).toBe(2);
    expect(vEq.supply!.find((s) => s.resource === 'Oil')!.spare).toBe(2);
    const tsEq = supplyChip(vEq, vEq.supply!.find((s) => s.resource === 'Oil')!, buyTwoTanks, []);
    const rustEq = clientCall<{ chip: { resource: string; short: boolean }; spare: number }[]>(vEq, { m: 'supply', orders: buyTwoTanks, errors: [] })
      .find((t) => t.chip.resource === 'Oil')!;
    expect(tsEq.spare).toBe(0);
    expect(rustEq.spare).toBe(0);
    expect(tsEq.short).toBe(false);
    expect(rustEq.chip.short).toBe(false);
  });

  it('advances queue on active-building BuyItem, strips bought-building credit, and reflects BuyItem(Factory) Steel capacity (#3347)', () => {
    // 1a. Buying an active building with a legal strategic unit next in its queue advances the queue
    // immediately in engine, TS, and Rust, blocking a second city's remote purchase.
    const setup = makeStandardSetup('700005', 'Athens', 'India', 'P0', 'P1');
    setup.width = setup.height = 20;
    setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
    const initial = createState(setup);
    initial.units = [];
    initial.nextUnitId = 0;
    initial.terrain.fill('Grassland');
    initial.resource!.fill(null);
    initial.improved!.fill(0);
    initial.ruin.fill(0);
    initial.owner.fill(-1);
    initial.tileCity.fill(-1);
    for (const p of initial.players) {
      p.gold = 20000;
      p.techs = [...TECHS];
      p.explored.fill(1);
    }
    const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
    const forge: ProductionItem = { kind: 'Building', building: 'Forge' };
    const musket: ProductionItem = { kind: 'Unit', unit: 'Musketman' };
    const pikeman: ProductionItem = { kind: 'Unit', unit: 'Pikeman' };
    initial.cities = [4, 13].map((col, i): MCity => ({
      id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
      population: 10, food: 0, prod: 0,
      producing: i === 0 ? granary : null,
      productionQueue: i === 0 ? [musket] : [],
      bought: null,
      buildings: ['Workshop'],
      hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
    }));
    initial.nextCityId = 3;
    for (const c of initial.cities) {
      for (const h of [c.pos, ...neighbors(c.pos)]) {
        initial.owner[idxOf(initial, h)] = c.owner;
        initial.tileCity[idxOf(initial, h)] = c.id;
      }
    }
    const c1Ring = neighbors(initial.cities[0]!.pos);
    // 1 Niter deposit (+2) minus 1 existing Musketman -> 1 spare Niter.
    // 1 Iron deposit (+2) minus 1 existing Pikeman -> 1 spare Iron.
    initial.resource![idxOf(initial, c1Ring[0]!)] = 'Niter';
    initial.resource![idxOf(initial, c1Ring[1]!)] = 'Iron';
    spawnUnit(initial, 0, 'Musketman', fromOffset(8, 8), false);
    spawnUnit(initial, 0, 'Pikeman', fromOffset(9, 8), false);

    const wasm = makeCore();
    wasm.load(coreFixture(initial));
    const view = wasm.view(0);
    const niter = view.supply!.find((s) => s.resource === 'Niter')!;
    expect(niter.spare).toBe(1);
    const c2 = view.cities.find((c) => c.id === 2)!;

    const buyGranary: Order[] = [{ type: 'BuyItem', city: 1, item: granary }];
    // Engine advances City 1's queue to Musketman immediately, so City 2's BuyItem(Musketman) fails.
    expect(wasm.validate(0, [...buyGranary, { type: 'BuyItem', city: 2, item: musket }]).some((e) => e.index === 1)).toBe(true);
    expect(purchasePreviews(wasm, c2, view, buyGranary, []).options.get(itemKey(musket))?.reason).toBeTruthy();
    expect(purchasePreviews(remote(), c2, view, buyGranary, []).options.get(itemKey(musket))?.reason).toContain('Niter');
    expect(supplyChip(view, niter, buyGranary, []).spare).toBe(0);
    expect(clientCall<{ chip: { resource: string }; spare: number }[]>(view, { m: 'supply', orders: buyGranary, errors: [] }).find((t) => t.chip.resource === 'Niter')!.spare).toBe(0);
    // Cancelling BuyItem(Granary) restores 1 spare Niter and unblocks City 2.
    expect(purchasePreviews(remote(), c2, view, [], []).options.get(itemKey(musket))?.reason).toBeNull();
    expect(supplyChip(view, niter, [], []).spare).toBe(1);

    // 1b. A bought active building that itself uses supply (Forge) ceases to count as replaceable build credit.
    const forgeState = createState(setup);
    forgeState.units = [];
    forgeState.nextUnitId = 0;
    forgeState.terrain.fill('Grassland');
    forgeState.resource!.fill(null);
    forgeState.improved!.fill(0);
    forgeState.ruin.fill(0);
    forgeState.owner.fill(-1);
    forgeState.tileCity.fill(-1);
    for (const p of forgeState.players) {
      p.gold = 20000;
      p.techs = [...TECHS];
      p.explored.fill(1);
    }
    forgeState.cities = [4, 13].map((col, i): MCity => ({
      id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
      population: 10, food: 0, prod: 0,
      producing: i === 0 ? forge : null,
      productionQueue: [],
      bought: null,
      buildings: ['Workshop'],
      hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
    }));
    forgeState.nextCityId = 3;
    for (const c of forgeState.cities) {
      for (const h of [c.pos, ...neighbors(c.pos)]) {
        forgeState.owner[idxOf(forgeState, h)] = c.owner;
        forgeState.tileCity[idxOf(forgeState, h)] = c.id;
      }
    }
    forgeState.resource![idxOf(forgeState, neighbors(forgeState.cities[0]!.pos)[0]!)] = 'Iron';
    spawnUnit(forgeState, 0, 'Pikeman', fromOffset(8, 8), false);
    const forgeWasm = makeCore();
    forgeWasm.load(coreFixture(forgeState));
    const forgeView = forgeWasm.view(0);
    const iron = forgeView.supply!.find((s) => s.resource === 'Iron')!;
    expect(iron.spare).toBe(0);
    const fc1 = forgeView.cities.find((c) => c.id === 1)!;
    const fc1PikeOpt = fc1.detail!.options.find((o) => sameItem(o.item, pikeman))!;
    // Before buying Forge, City 1 can switch off Forge to Pikeman (reusing Forge's 1 Iron).
    expect(liveResourceBlocker(forgeView, fc1, fc1PikeOpt, pendingSupply(forgeView, [], []))).toBeNull();
    // After BuyItem(Forge), Forge is completed and cannot be replaced to fund Pikeman.
    const buyForge: Order[] = [{ type: 'BuyItem', city: 1, item: forge }];
    expect(forgeWasm.validate(0, [...buyForge, { type: 'SetProduction', city: 1, item: pikeman }]).some((e) => e.index === 1)).toBe(true);
    const afterBuyForge = pendingSupply(forgeView, buyForge, []);
    expect(afterBuyForge.effectiveProducing.get(1)).toBeNull();
    expect(liveResourceBlocker(forgeView, fc1, fc1PikeOpt, afterBuyForge)).toContain('Iron');

    // 2. Buying a working Factory in City 2 raises Steel & Machines capacity immediately,
    // allowing BuyItem(Tank) in City 1 after SetProduction(Tank), updating SteelTip, and
    // reverting on cancellation or rejection.
    const indSetup = makeStandardSetup('700006', 'Athens', 'India', 'P0', 'P1');
    indSetup.width = indSetup.height = 20;
    indSetup.players = indSetup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
    indSetup.rule_experiments = { ...indSetup.rule_experiments, industry: true };
    const indState = createState(indSetup);
    indState.units = [];
    indState.nextUnitId = 0;
    indState.terrain.fill('Grassland');
    indState.resource!.fill(null);
    indState.improved!.fill(0);
    indState.ruin.fill(0);
    indState.owner.fill(-1);
    indState.tileCity.fill(-1);
    for (const p of indState.players) {
      p.gold = 20000;
      p.techs = [...treeTechs(true)];
      p.explored.fill(1);
    }
    indState.cities = [4, 13].map((col, i): MCity => ({
      id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
      population: 10, food: 0, prod: 0, producing: null, bought: null,
      buildings: i === 0 ? ['Workshop', 'Forge', 'Factory'] : ['Workshop', 'Forge'],
      hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
    }));
    indState.nextCityId = 3;
    for (const c of indState.cities) {
      for (const h of [c.pos, ...neighbors(c.pos)]) {
        indState.owner[idxOf(indState, h)] = c.owner;
        indState.tileCity[idxOf(indState, h)] = c.id;
      }
    }
    const indRing = neighbors(indState.cities[0]!.pos);
    indState.resource![idxOf(indState, indRing[0]!)] = 'Iron';
    indState.improved![idxOf(indState, indRing[0]!)] = 1;
    indState.resource![idxOf(indState, indRing[1]!)] = 'Oil';
    const indWasm = makeCore();
    indWasm.load(coreFixture(indState));
    const iv = indWasm.view(0);
    // City 1 has Factory (1 Steel + 1 Factory), City 2 has Forge (1 Steel) -> 2 Steel, 1 Machines.
    expect(iv.industry!.steel_supply).toBe(2);
    expect(iv.industry!.machines_supply).toBe(1);
    const ic1 = iv.cities.find((c) => c.id === 1)!;
    const tank: ProductionItem = { kind: 'Unit', unit: 'Tank' };
    const factory: ProductionItem = { kind: 'Building', building: 'Factory' };

    const tankAndBuyFactory: Order[] = [
      { type: 'SetProduction', city: 1, item: tank },
      { type: 'BuyItem', city: 2, item: factory },
    ];
    // Engine accepts the extra BuyItem(Tank) in City 1 once City 2 buys a working Factory.
    expect(indWasm.validate(0, [...tankAndBuyFactory, { type: 'BuyItem', city: 1, item: tank }])).toEqual([]);
    expect(purchasePreviews(indWasm, ic1, iv, tankAndBuyFactory, []).options.get(itemKey(tank))?.reason).toBeNull();
    expect(purchasePreviews(remote(), ic1, iv, tankAndBuyFactory, []).options.get(itemKey(tank))?.reason).toBeNull();
    const indWithFactory = industryChips(iv, tankAndBuyFactory, []);
    expect(indWithFactory.steel.supply).toBe(2);
    expect(indWithFactory.machines.supply).toBe(2);
    expect(indWithFactory.machines.spare).toBe(1);

    // Cancellation or rejection of BuyItem(Factory) reverts Machines and blocks BuyItem(Tank).
    const tankOnly: Order[] = [{ type: 'SetProduction', city: 1, item: tank }];
    expect(purchasePreviews(remote(), ic1, iv, tankOnly, []).options.get(itemKey(tank))?.reason).toContain('Machines');
    expect(industryChips(iv, tankOnly, []).machines.supply).toBe(1);
    const rejectedFactoryErr: OrderError[] = [{ index: 1, message: 'Not enough Gold' }];
    expect(purchasePreviews(remote(), ic1, iv, tankAndBuyFactory, rejectedFactoryErr).options.get(itemKey(tank))?.reason).toContain('Machines');
    expect(industryChips(iv, tankAndBuyFactory, rejectedFactoryErr).machines.supply).toBe(1);
    expect(industryChips(iv, tankAndBuyFactory, rejectedFactoryErr).steel.supply).toBe(2);
  });

  it('buying a prerequisite starts the newly legal queued build, and buying an active Plant keeps Steel diverted during queue advance', () => {
    // 1. Buying Workshop with [Workshop, Forge] queued installs Workshop so Forge starts immediately
    // and consumes the empire's last spare Iron (blocking BuyItem(Pikeman) in City 2).
    const setup = makeStandardSetup('700005', 'Athens', 'India', 'P0', 'P1');
    setup.width = setup.height = 20;
    setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
    const state = createState(setup);
    state.units = [];
    state.nextUnitId = 0;
    state.terrain.fill('Grassland');
    state.resource!.fill(null);
    state.improved!.fill(0);
    state.ruin.fill(0);
    state.owner.fill(-1);
    state.tileCity.fill(-1);
    for (const p of state.players) {
      p.gold = 20000;
      p.techs = [...TECHS];
      p.explored.fill(1);
    }
    const workshop: ProductionItem = { kind: 'Building', building: 'Workshop' };
    const forge: ProductionItem = { kind: 'Building', building: 'Forge' };
    const pikeman: ProductionItem = { kind: 'Unit', unit: 'Pikeman' };
    state.cities = [4, 13].map((col, i): MCity => ({
      id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
      population: 10, food: 0, prod: 0, producing: null, bought: null,
      buildings: [],
      hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
    }));
    state.nextCityId = 3;
    for (const c of state.cities) {
      for (const h of [c.pos, ...neighbors(c.pos)]) {
        state.owner[idxOf(state, h)] = c.owner;
        state.tileCity[idxOf(state, h)] = c.id;
      }
    }
    const ring = neighbors(state.cities[0]!.pos);
    state.resource![idxOf(state, ring[0]!)] = 'Iron';
    spawnUnit(state, 0, 'Pikeman', fromOffset(8, 8), false); // 2 Iron - 1 Pikeman = 1 spare Iron

    const wasm = makeCore();
    wasm.load(coreFixture(state));
    const view = wasm.view(0);
    const iron = view.supply!.find((s) => s.resource === 'Iron')!;
    expect(iron.spare).toBe(1);
    const c2 = view.cities.find((c) => c.id === 2)!;

    const queueAndBuyWorkshop: Order[] = [
      { type: 'SetProductionQueue', city: 1, queue: [workshop, forge] },
      { type: 'BuyItem', city: 1, item: workshop },
    ];
    expect(wasm.validate(0, queueAndBuyWorkshop)).toEqual([]);
    const pikeErrs = wasm.validate(0, [...queueAndBuyWorkshop, { type: 'BuyItem', city: 2, item: pikeman }]);
    expect(pikeErrs).toHaveLength(1);
    expect(pikeErrs[0]!.index).toBe(2);

    const pendingWs = pendingSupply(view, queueAndBuyWorkshop, []);
    expect(pendingWs.effectiveProducing.get(1)).toEqual(forge);
    expect(pendingWs.effectiveSupply(iron).spare).toBe(0);
    expect(purchasePreviews(wasm, c2, view, queueAndBuyWorkshop, []).options.get(itemKey(pikeman))?.reason).toContain('Iron');
    expect(purchasePreviews(remote(), c2, view, queueAndBuyWorkshop, []).options.get(itemKey(pikeman))?.reason).toContain('Iron');
    const rustWs = clientCall<{ chip: { resource: string }; spare: number }[]>(view, { m: 'supply', orders: queueAndBuyWorkshop, errors: [] });
    expect(rustWs.find((t) => t.chip.resource === 'Iron')?.spare).toBe(0);

    // Cancelling BuyItem(Workshop) reverts active build to Workshop, frees Iron, and unblocks City 2.
    const queueOnly: Order[] = [{ type: 'SetProductionQueue', city: 1, queue: [workshop, forge] }];
    const pendingCancelled = pendingSupply(view, queueOnly, []);
    expect(pendingCancelled.effectiveProducing.get(1)).toEqual(workshop);
    expect(pendingCancelled.effectiveSupply(iron).spare).toBe(1);
    expect(purchasePreviews(remote(), c2, view, queueOnly, []).options.get(itemKey(pikeman))?.reason).toBeNull();
    const rustCancelled = clientCall<{ chip: { resource: string }; spare: number }[]>(view, { m: 'supply', orders: queueOnly, errors: [] });
    expect(rustCancelled.find((t) => t.chip.resource === 'Iron')?.spare).toBe(1);

    // 2. Buying an active Haber-Bosch Plant keeps its Steel diverted while advance_queue checks Tank.
    // With 1 Factory and 1 Oil deposit (2 Oil), Tank must be skipped so Oil stays at 2 spare.
    const plantSetup = makeStandardSetup('700007', 'Athens', 'India', 'P0', 'P1');
    plantSetup.width = plantSetup.height = 20;
    plantSetup.players = plantSetup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
    plantSetup.rule_experiments = { ...plantSetup.rule_experiments, industry: true };
    const plantState = createState(plantSetup);
    plantState.units = [];
    plantState.nextUnitId = 0;
    plantState.terrain.fill('Grassland');
    plantState.resource!.fill(null);
    plantState.improved!.fill(0);
    plantState.ruin.fill(0);
    plantState.owner.fill(-1);
    plantState.tileCity.fill(-1);
    for (const p of plantState.players) {
      p.gold = 20000;
      p.techs = [...treeTechs(true)];
      p.explored.fill(1);
    }
    plantState.cities = [4, 13].map((col, i): MCity => ({
      id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
      population: 10, food: 0, prod: 0, producing: null, bought: null,
      buildings: i === 0 ? ['Workshop', 'Forge', 'Factory'] : ['Granary', 'Mill'],
      hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
    }));
    plantState.nextCityId = 3;
    for (const c of plantState.cities) {
      for (const h of [c.pos, ...neighbors(c.pos)]) {
        plantState.owner[idxOf(plantState, h)] = c.owner;
        plantState.tileCity[idxOf(plantState, h)] = c.id;
      }
    }
    const pRing = neighbors(plantState.cities[0]!.pos);
    plantState.resource![idxOf(plantState, pRing[0]!)] = 'Iron';
    plantState.improved![idxOf(plantState, pRing[0]!)] = 1;
    plantState.resource![idxOf(plantState, pRing[1]!)] = 'Oil';
    const plantWasm = makeCore();
    plantWasm.load(coreFixture(plantState));
    const pv = plantWasm.view(0);
    const oil = pv.supply!.find((s) => s.resource === 'Oil')!;
    const niter = pv.supply!.find((s) => s.resource === 'Niter')!;
    expect(oil.spare).toBe(2);
    expect(pv.industry!.steel_supply).toBe(1);

    const plant: ProductionItem = { kind: 'Building', building: 'HaberBoschPlant' };
    const tank: ProductionItem = { kind: 'Unit', unit: 'Tank' };
    const queueAndBuyPlant: Order[] = [
      { type: 'SetProductionQueue', city: 1, queue: [plant, tank] },
      { type: 'BuyItem', city: 1, item: plant },
    ];
    expect(plantWasm.validate(0, queueAndBuyPlant)).toEqual([]);
    // Core also rejects buying a Tank in City 1? (City 1 already bought; verify Steel=0 by confirming
    // Tank was NOT started in City 1: spare Oil stays 2, spare Niter becomes 2 of 2, Steel/Machines spare 0.)
    const pendingPlant = pendingSupply(pv, queueAndBuyPlant, []);
    expect(pendingPlant.effectiveProducing.get(1)).toBeNull();
    expect(pendingPlant.steelSupplyDelta).toBe(-1);
    expect(pendingPlant.machinesDelta).toBe(0);
    expect(pendingPlant.effectiveSupply(oil).spare).toBe(2);
    expect(pendingPlant.effectiveSupply(niter).spare).toBe(2);
    expect(pendingPlant.effectiveSupply(niter).supplied.total).toBe(2);
    const indAfterPlant = industryChips(pv, queueAndBuyPlant, []);
    expect(indAfterPlant.steel.spare).toBe(0);
    expect(indAfterPlant.machines.spare).toBe(0);
    const rustPlant = clientCall<{ chip: { resource: string }; spare: number }[]>(pv, { m: 'supply', orders: queueAndBuyPlant, errors: [] });
    expect(rustPlant.find((t) => t.chip.resource === 'Oil')?.spare).toBe(2);
    expect(rustPlant.find((t) => t.chip.resource === 'Niter')?.spare).toBe(2);

    // Cancelling BuyItem(plant) keeps SetProductionQueue([plant, tank]): Oil stays 2, Niter reverts to 0/0.
    const plantQueueOnly: Order[] = [{ type: 'SetProductionQueue', city: 1, queue: [plant, tank] }];
    const pendingPlantCancelled = pendingSupply(pv, plantQueueOnly, []);
    expect(pendingPlantCancelled.effectiveProducing.get(1)).toEqual(plant);
    expect(pendingPlantCancelled.effectiveSupply(oil).spare).toBe(2);
    expect(pendingPlantCancelled.effectiveSupply(niter).spare).toBe(0);
    expect(pendingPlantCancelled.effectiveSupply(niter).supplied.total).toBe(0);
  });

  it('disband frees spawn space for queued unit advance, and SetProduction clears stale queue tail', () => {
    const workshop: ProductionItem = { kind: 'Building', building: 'Workshop' };
    const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
    const pikeman: ProductionItem = { kind: 'Unit', unit: 'Pikeman' };

    const makeBaseState = (seed: string) => {
      const setup = makeStandardSetup(seed, 'Athens', 'India', 'P0', 'P1');
      setup.width = setup.height = 20;
      setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
      const st = createState(setup);
      st.units = [];
      st.nextUnitId = 0;
      st.terrain.fill('Grassland');
      st.resource!.fill(null);
      st.improved!.fill(0);
      st.ruin.fill(0);
      st.owner.fill(-1);
      st.tileCity.fill(-1);
      for (const p of st.players) {
        p.gold = 20000;
        p.techs = [...TECHS];
        p.explored.fill(1);
      }
      st.cities = [4, 13].map((col, i): MCity => ({
        id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
        population: 10, food: 0, prod: 0, producing: null, bought: null,
        buildings: [],
        hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
      }));
      st.nextCityId = 3;
      for (const c of st.cities) {
        for (const h of [c.pos, ...neighbors(c.pos)]) {
          st.owner[idxOf(st, h)] = c.owner;
          st.tileCity[idxOf(st, h)] = c.id;
        }
      }
      const ring = neighbors(st.cities[0]!.pos);
      st.resource![idxOf(st, ring[0]!)] = 'Iron';
      spawnUnit(st, 0, 'Pikeman', fromOffset(8, 8), false); // 2 Iron - 1 Pikeman = 1 spare Iron
      return st;
    };

    // 1. Disbanding one Spearman on City 1's ring frees spawn space so buying Workshop advances to Pikeman.
    const crowdedState = makeBaseState('700008');
    const c1Hexes = [crowdedState.cities[0]!.pos, ...neighbors(crowdedState.cities[0]!.pos)];
    let lastSpearId = -1;
    for (const h of c1Hexes) {
      lastSpearId = spawnUnit(crowdedState, 0, 'Spearman', h, false).id;
    }
    const crowdedWasm = makeCore();
    crowdedWasm.load(coreFixture(crowdedState));
    const cv = crowdedWasm.view(0);
    const cIron = cv.supply!.find((s) => s.resource === 'Iron')!;
    expect(cIron.spare).toBe(1);
    const c2Crowded = cv.cities.find((c) => c.id === 2)!;

    const disbandAndBuy: Order[] = [
      { type: 'DisbandUnit', unit: lastSpearId },
      { type: 'SetProductionQueue', city: 1, queue: [workshop, pikeman] },
      { type: 'BuyItem', city: 1, item: workshop },
    ];
    expect(crowdedWasm.validate(0, disbandAndBuy)).toEqual([]);
    const crowdedProbe = crowdedWasm.validate(0, [...disbandAndBuy, { type: 'BuyItem', city: 2, item: pikeman }]);
    expect(crowdedProbe).toHaveLength(1);
    expect(crowdedProbe[0]!.index).toBe(3);

    const pendingFreed = pendingSupply(cv, disbandAndBuy, []);
    expect(pendingFreed.effectiveProducing.get(1)).toEqual(pikeman);
    expect(pendingFreed.effectiveSupply(cIron).spare).toBe(0);
    expect(purchasePreviews(crowdedWasm, c2Crowded, cv, disbandAndBuy, []).options.get(itemKey(pikeman))?.reason).toContain('Iron');
    expect(purchasePreviews(remote(), c2Crowded, cv, disbandAndBuy, []).options.get(itemKey(pikeman))?.reason).toContain('Iron');
    expect(
      clientCall<{ chip: { resource: string }; spare: number }[]>(cv, { m: 'supply', orders: disbandAndBuy, errors: [] })
        .find((t) => t.chip.resource === 'Iron')?.spare,
    ).toBe(0);

    // Cancelling the DisbandUnit keeps spawn blocked so Pikeman is skipped and Iron stays 1 spare.
    const withoutDisband: Order[] = disbandAndBuy.slice(1);
    expect(crowdedWasm.validate(0, [...withoutDisband, { type: 'BuyItem', city: 2, item: pikeman }])).toEqual([]);
    const pendingStillCrowded = pendingSupply(cv, withoutDisband, []);
    expect(pendingStillCrowded.effectiveProducing.get(1)).toBeNull();
    expect(pendingStillCrowded.effectiveSupply(cIron).spare).toBe(1);
    expect(purchasePreviews(remote(), c2Crowded, cv, withoutDisband, []).options.get(itemKey(pikeman))?.reason).toBeNull();
    expect(
      clientCall<{ chip: { resource: string }; spare: number }[]>(cv, { m: 'supply', orders: withoutDisband, errors: [] })
        .find((t) => t.chip.resource === 'Iron')?.spare,
    ).toBe(1);

    // 2. SetProduction clears the city's production_queue unconditionally (both when changing item and when reselecting).
    const staleTailState = makeBaseState('700009');
    staleTailState.cities[0]!.producing = granary;
    staleTailState.cities[0]!.productionQueue = [pikeman];
    const staleWasm = makeCore();
    staleWasm.load(coreFixture(staleTailState));
    const sv = staleWasm.view(0);
    const sIron = sv.supply!.find((s) => s.resource === 'Iron')!;
    expect(sIron.spare).toBe(1);
    const c2Stale = sv.cities.find((c) => c.id === 2)!;

    const setAndBuyWorkshop: Order[] = [
      { type: 'SetProduction', city: 1, item: workshop },
      { type: 'BuyItem', city: 1, item: workshop },
    ];
    expect(staleWasm.validate(0, [...setAndBuyWorkshop, { type: 'BuyItem', city: 2, item: pikeman }])).toEqual([]);
    const pendingSet = pendingSupply(sv, setAndBuyWorkshop, []);
    expect(pendingSet.effectiveProducing.get(1)).toBeNull();
    expect(pendingSet.effectiveSupply(sIron).spare).toBe(1);
    expect(purchasePreviews(staleWasm, c2Stale, sv, setAndBuyWorkshop, []).options.get(itemKey(pikeman))?.reason).toBeNull();
    expect(purchasePreviews(remote(), c2Stale, sv, setAndBuyWorkshop, []).options.get(itemKey(pikeman))?.reason).toBeNull();
    expect(
      clientCall<{ chip: { resource: string }; spare: number }[]>(sv, { m: 'supply', orders: setAndBuyWorkshop, errors: [] })
        .find((t) => t.chip.resource === 'Iron')?.spare,
    ).toBe(1);

    // Reselecting the same active item (Granary) via SetProduction also clears the stale [Pikeman] tail.
    const reselectAndBuyGranary: Order[] = [
      { type: 'SetProduction', city: 1, item: granary },
      { type: 'BuyItem', city: 1, item: granary },
    ];
    expect(staleWasm.validate(0, [...reselectAndBuyGranary, { type: 'BuyItem', city: 2, item: pikeman }])).toEqual([]);
    expect(pendingSupply(sv, reselectAndBuyGranary, []).effectiveProducing.get(1)).toBeNull();
    expect(pendingSupply(sv, reselectAndBuyGranary, []).effectiveSupply(sIron).spare).toBe(1);
    expect(purchasePreviews(remote(), c2Stale, sv, reselectAndBuyGranary, []).options.get(itemKey(pikeman))?.reason).toBeNull();
    expect(
      clientCall<{ chip: { resource: string }; spare: number }[]>(sv, { m: 'supply', orders: reselectAndBuyGranary, errors: [] })
        .find((t) => t.chip.resource === 'Iron')?.spare,
    ).toBe(1);

    // 3. Changing SetCityAutomation pops a matching auto_queued tail before BuyItem queue advancement,
    // while keeping unchanged focus or manually queued tails intact.
    const autoState = makeBaseState('700010');
    autoState.cities[0]!.producing = granary;
    autoState.cities[0]!.productionQueue = [pikeman];
    const autoSave = coreFixture(autoState).replace(
      '"production_queue":[{"kind":"Unit","unit":"Pikeman"}]',
      '"build_automation":"Economy","auto_queued":{"kind":"Unit","unit":"Pikeman"},"production_queue":[{"kind":"Unit","unit":"Pikeman"}]',
    );
    const autoWasm = makeCore();
    autoWasm.load(autoSave);
    const av = autoWasm.view(0);
    const aIron = av.supply!.find((s) => s.resource === 'Iron')!;
    expect(aIron.spare).toBe(1);
    const c2Auto = av.cities.find((c) => c.id === 2)!;

    // Turning off automation drops auto_queued Pikeman so BuyItem(Granary) leaves Iron at 1 spare.
    const disableAndBuy: Order[] = [
      { type: 'SetCityAutomation', city: 1, focus: null },
      { type: 'BuyItem', city: 1, item: granary },
    ];
    expect(autoWasm.validate(0, [...disableAndBuy, { type: 'BuyItem', city: 2, item: pikeman }])).toEqual([]);
    const pendingDisabled = pendingSupply(av, disableAndBuy, []);
    expect(pendingDisabled.effectiveProducing.get(1)).toBeNull();
    expect(pendingDisabled.effectiveSupply(aIron).spare).toBe(1);
    expect(purchasePreviews(autoWasm, c2Auto, av, disableAndBuy, []).options.get(itemKey(pikeman))?.reason).toBeNull();
    expect(purchasePreviews(remote(), c2Auto, av, disableAndBuy, []).options.get(itemKey(pikeman))?.reason).toBeNull();
    expect(
      clientCall<{ chip: { resource: string }; spare: number }[]>(av, { m: 'supply', orders: disableAndBuy, errors: [] })
        .find((t) => t.chip.resource === 'Iron')?.spare,
    ).toBe(1);

    // Control 1: omitting SetCityAutomation keeps auto_queued Pikeman, so City 1 takes the last Iron.
    const buyOnly: Order[] = [{ type: 'BuyItem', city: 1, item: granary }];
    const buyOnlyErrs = autoWasm.validate(0, [...buyOnly, { type: 'BuyItem', city: 2, item: pikeman }]);
    expect(buyOnlyErrs).toHaveLength(1);
    expect(buyOnlyErrs[0]!.index).toBe(1);
    expect(pendingSupply(av, buyOnly, []).effectiveProducing.get(1)).toEqual(pikeman);
    expect(pendingSupply(av, buyOnly, []).effectiveSupply(aIron).spare).toBe(0);
    expect(purchasePreviews(remote(), c2Auto, av, buyOnly, []).options.get(itemKey(pikeman))?.reason).toContain('Iron');
    expect(
      clientCall<{ chip: { resource: string }; spare: number }[]>(av, { m: 'supply', orders: buyOnly, errors: [] })
        .find((t) => t.chip.resource === 'Iron')?.spare,
    ).toBe(0);

    // Control 2: re-sending unchanged focus ('Economy') preserves the auto_queued tail.
    const sameFocusAndBuy: Order[] = [
      { type: 'SetCityAutomation', city: 1, focus: 'Economy' },
      { type: 'BuyItem', city: 1, item: granary },
    ];
    expect(autoWasm.validate(0, [...sameFocusAndBuy, { type: 'BuyItem', city: 2, item: pikeman }])).toHaveLength(1);
    expect(pendingSupply(av, sameFocusAndBuy, []).effectiveProducing.get(1)).toEqual(pikeman);
    expect(pendingSupply(av, sameFocusAndBuy, []).effectiveSupply(aIron).spare).toBe(0);
    expect(
      clientCall<{ chip: { resource: string }; spare: number }[]>(av, { m: 'supply', orders: sameFocusAndBuy, errors: [] })
        .find((t) => t.chip.resource === 'Iron')?.spare,
    ).toBe(0);

    // Control 3: a manual SetProductionQueue clears auto_queued, so disabling automation preserves the manual tail.
    const manualQueueThenDisable: Order[] = [
      { type: 'SetProductionQueue', city: 1, queue: [granary, pikeman] },
      { type: 'SetCityAutomation', city: 1, focus: null },
      { type: 'BuyItem', city: 1, item: granary },
    ];
    expect(autoWasm.validate(0, [...manualQueueThenDisable, { type: 'BuyItem', city: 2, item: pikeman }])).toHaveLength(1);
    expect(pendingSupply(av, manualQueueThenDisable, []).effectiveProducing.get(1)).toEqual(pikeman);
    expect(pendingSupply(av, manualQueueThenDisable, []).effectiveSupply(aIron).spare).toBe(0);
    expect(purchasePreviews(remote(), c2Auto, av, manualQueueThenDisable, []).options.get(itemKey(pikeman))?.reason).toContain('Iron');
    expect(
      clientCall<{ chip: { resource: string }; spare: number }[]>(av, { m: 'supply', orders: manualQueueThenDisable, errors: [] })
        .find((t) => t.chip.resource === 'Iron')?.spare,
    ).toBe(0);
  });

  it('buying a strategic resource improvement or deposit tile adds live supply (including Germany double supply), while starting a Mine does not', () => {
    const pikeman: ProductionItem = { kind: 'Unit', unit: 'Pikeman' };
    const buildDepositState = (seed: string, faction: 'Athens' | 'Germany', extraUnownedIron: boolean) => {
      const setup = makeStandardSetup(seed, faction, 'India', 'P0', 'P1');
      setup.width = setup.height = 20;
      setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
      const st = createState(setup);
      st.units = [];
      st.nextUnitId = 0;
      st.terrain.fill('Grassland');
      st.resource!.fill(null);
      st.improved!.fill(0);
      st.ruin.fill(0);
      st.owner.fill(-1);
      st.tileCity.fill(-1);
      for (const p of st.players) {
        p.gold = 20000;
        p.techs = [...TECHS];
        p.explored.fill(1);
      }
      st.cities = [4, 13].map((col, i): MCity => ({
        id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
        population: 10, food: 0, prod: 0, producing: null, bought: null,
        buildings: [],
        hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
      }));
      st.nextCityId = 3;
      for (const c of st.cities) {
        for (const h of [c.pos, ...neighbors(c.pos)]) {
          st.owner[idxOf(st, h)] = c.owner;
          st.tileCity[idxOf(st, h)] = c.id;
        }
      }
      const ironHex = neighbors(st.cities[0]!.pos)[0]!;
      st.resource![idxOf(st, ironHex)] = 'Iron';
      if (extraUnownedIron) {
        st.resource![idxOf(st, fromOffset(6, 4))] = 'Iron';
      }
      // Consume all initial Iron (2 for Athens, 4 for Germany) so 0 spare Iron remains.
      const count = faction === 'Germany' ? 4 : 2;
      for (let k = 0; k < count; k++) {
        spawnUnit(st, 0, 'Pikeman', fromOffset(8 + k, 8), false);
      }
      return { st, ironHex };
    };

    // 1. Buying a Mine on City 1's existing Iron raises Iron from 0/2 to 1/3 and unblocks City 2 Pikeman.
    const { st: mineState, ironHex } = buildDepositState('700011', 'Athens', false);
    const mineWasm = makeCore();
    mineWasm.load(coreFixture(mineState));
    const mv = mineWasm.view(0);
    const mIron = mv.supply!.find((s) => s.resource === 'Iron')!;
    expect(mIron.spare).toBe(0);
    expect(mIron.supplied.total).toBe(2);
    const mc2 = mv.cities.find((c) => c.id === 2)!;
    const mineItem: ProductionItem = { kind: 'Improvement', improvement: 'Mine', tile: ironHex };
    const buyMine: Order[] = [{ type: 'BuyItem', city: 1, item: mineItem }];
    const buyMineAndPike: Order[] = [...buyMine, { type: 'BuyItem', city: 2, item: pikeman }];

    expect(mineWasm.validate(0, buyMineAndPike)).toEqual([]);
    const chipMine = supplyChip(mv, mIron, buyMine, []);
    expect(chipMine.fraction).toBe('1/3');
    expect(chipMine.supplied).toBe(3);
    expect(purchasePreviews(mineWasm, mc2, mv, buyMine, []).options.get(itemKey(pikeman))?.reason).toBeNull();
    expect(purchasePreviews(remote(), mc2, mv, buyMine, []).options.get(itemKey(pikeman))?.reason).toBeNull();
    expect(renderToStaticMarkup(chipMine.tip)).toContain('Buying Mine in City 1');
    const rustMine = clientCall<{ chip: { resource: string }; spare: number; deposits: { total: number } }[]>(mv, { m: 'supply', orders: buyMine, errors: [] });
    expect(rustMine.find((t) => t.chip.resource === 'Iron')).toMatchObject({ spare: 1, deposits: { total: 3 } });

    // Adding the accepted City 2 Pikeman buy spends the newly gained Iron cleanly (0/3, not -1/2).
    expect(supplyChip(mv, mIron, buyMineAndPike, []).fraction).toBe('0/3');
    expect(
      clientCall<{ chip: { resource: string }; spare: number; deposits: { total: number } }[]>(mv, { m: 'supply', orders: buyMineAndPike, errors: [] })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 0, deposits: { total: 3 } });

    // Starting (not buying) a Mine adds 0 Iron this turn and keeps City 2 Pikeman blocked.
    const startMine: Order[] = [{ type: 'SetProduction', city: 1, item: mineItem }];
    expect(mineWasm.validate(0, [...startMine, { type: 'BuyItem', city: 2, item: pikeman }])).toHaveLength(1);
    expect(supplyChip(mv, mIron, startMine, []).fraction).toBe('0/2');
    expect(purchasePreviews(remote(), mc2, mv, startMine, []).options.get(itemKey(pikeman))?.reason).toContain('Iron');
    expect(
      clientCall<{ chip: { resource: string }; spare: number; deposits: { total: number } }[]>(mv, { m: 'supply', orders: startMine, errors: [] })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 0, deposits: { total: 2 } });

    // Cancellation or rejection of BuyItem(Mine) reverts to 0/2 and blocks City 2 Pikeman.
    expect(supplyChip(mv, mIron, [], []).fraction).toBe('0/2');
    expect(purchasePreviews(remote(), mc2, mv, [], []).options.get(itemKey(pikeman))?.reason).toContain('Iron');
    const rejectedMine: OrderError[] = [{ index: 0, message: 'Not enough Gold' }];
    expect(supplyChip(mv, mIron, buyMine, rejectedMine).fraction).toBe('0/2');
    expect(purchasePreviews(remote(), mc2, mv, buyMine, rejectedMine).options.get(itemKey(pikeman))?.reason).toContain('Iron');
    expect(
      clientCall<{ chip: { resource: string }; spare: number; deposits: { total: number } }[]>(mv, { m: 'supply', orders: buyMine, errors: rejectedMine })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 0, deposits: { total: 2 } });

    // 2. Buying an unowned Iron deposit tile raises Iron from 0/2 to 2/4 and unblocks City 2 Pikeman.
    const { st: tileState } = buildDepositState('700012', 'Athens', true);
    const tileWasm = makeCore();
    tileWasm.load(coreFixture(tileState));
    const tv = tileWasm.view(0);
    const tIron = tv.supply!.find((s) => s.resource === 'Iron')!;
    expect(tIron.spare).toBe(0);
    expect(tIron.supplied.total).toBe(2);
    const tc2 = tv.cities.find((c) => c.id === 2)!;
    const buyTile: Order[] = [{ type: 'BuyTile', city: 1, tile: fromOffset(6, 4) }];
    const buyTileAndPike: Order[] = [...buyTile, { type: 'BuyItem', city: 2, item: pikeman }];

    expect(tileWasm.validate(0, buyTileAndPike)).toEqual([]);
    const chipTile = supplyChip(tv, tIron, buyTile, []);
    expect(chipTile.fraction).toBe('2/4');
    expect(chipTile.supplied).toBe(4);
    expect(purchasePreviews(tileWasm, tc2, tv, buyTile, []).options.get(itemKey(pikeman))?.reason).toBeNull();
    expect(purchasePreviews(remote(), tc2, tv, buyTile, []).options.get(itemKey(pikeman))?.reason).toBeNull();
    expect(renderToStaticMarkup(chipTile.tip)).toContain('Buying Iron deposit in City 1');
    expect(
      clientCall<{ chip: { resource: string }; spare: number; deposits: { total: number } }[]>(tv, { m: 'supply', orders: buyTile, errors: [] })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 2, deposits: { total: 4 } });

    // Adding the accepted City 2 Pikeman buy leaves 1/4 spare Iron.
    expect(supplyChip(tv, tIron, buyTileAndPike, []).fraction).toBe('1/4');
    expect(
      clientCall<{ chip: { resource: string }; spare: number; deposits: { total: number } }[]>(tv, { m: 'supply', orders: buyTileAndPike, errors: [] })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 1, deposits: { total: 4 } });

    // Rejection reverts BuyTile cleanly.
    const rejectedTile: OrderError[] = [{ index: 0, message: 'Not enough Gold' }];
    expect(supplyChip(tv, tIron, buyTile, rejectedTile).fraction).toBe('0/2');
    expect(purchasePreviews(remote(), tc2, tv, buyTile, rejectedTile).options.get(itemKey(pikeman))?.reason).toContain('Iron');

    // 3. Germany double supply modifier applies to both BuyItem(Mine) (+2 -> 2/6) and BuyTile (+4 -> 4/8).
    const { st: gerState, ironHex: gerIronHex } = buildDepositState('700013', 'Germany', true);
    const gerWasm = makeCore();
    gerWasm.load(coreFixture(gerState));
    const gv = gerWasm.view(0);
    const gIron = gv.supply!.find((s) => s.resource === 'Iron')!;
    expect(gIron.spare).toBe(0);
    expect(gIron.supplied.total).toBe(4);
    const gerBuyMine: Order[] = [{ type: 'BuyItem', city: 1, item: { kind: 'Improvement', improvement: 'Mine', tile: gerIronHex } }];
    expect(supplyChip(gv, gIron, gerBuyMine, []).fraction).toBe('2/6');
    expect(
      clientCall<{ chip: { resource: string }; spare: number; deposits: { total: number } }[]>(gv, { m: 'supply', orders: gerBuyMine, errors: [] })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 2, deposits: { total: 6 } });
    const gerBuyTile: Order[] = [{ type: 'BuyTile', city: 1, tile: fromOffset(6, 4) }];
    expect(supplyChip(gv, gIron, gerBuyTile, []).fraction).toBe('4/8');
    expect(
      clientCall<{ chip: { resource: string }; spare: number; deposits: { total: number } }[]>(gv, { m: 'supply', orders: gerBuyTile, errors: [] })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 4, deposits: { total: 8 } });

    // 4. Active export lease takes newly bought deposit Iron first (2 existing exported + 1 of new 2 -> 0/1 spare).
    const { st: exportBase } = buildDepositState('700014', 'Athens', true);
    exportBase.setup.deals = true;
    exportBase.units = [];
    exportBase.nextUnitId = 0;
    const p2CityPos = fromOffset(10, 10);
    exportBase.cities.push({
      id: 3, owner: 2, founder: 2, name: 'Partner City', pos: p2CityPos,
      population: 6, food: 0, prod: 0, producing: null, bought: null,
      buildings: [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: true, foundedTurn: 1, resistance: 0,
    });
    exportBase.nextCityId = 4;
    for (const h of [p2CityPos, ...neighbors(p2CityPos)]) {
      exportBase.owner[idxOf(exportBase, h)] = 2;
      exportBase.tileCity[idxOf(exportBase, h)] = 3;
    }
    spawnUnit(exportBase, 0, 'Pikeman', fromOffset(8, 8), false); // 1 Pikeman needs 1 Iron
    // Disconnected control first: without a commercial road, the lease is suspended so BuyTile gives 3/4 spare.
    const disconnectedSave = coreFixture(exportBase).replace(
      '"diplomacy":{',
      '"diplomacy":{"resource_deals":[{"from":0,"to":2,"resource":"Iron","amount":3,"turns_left":10}],',
    );
    const discWasm = makeCore();
    discWasm.load(disconnectedSave);
    const dv = discWasm.view(0);
    const dIron = dv.supply!.find((s) => s.resource === 'Iron')!;
    expect(dIron.supplied.total).toBe(2);
    const buyDiscTile: Order[] = [{ type: 'BuyTile', city: 1, tile: fromOffset(6, 4) }];
    expect(discWasm.validate(0, [...buyDiscTile, { type: 'BuyItem', city: 2, item: pikeman }])).toEqual([]);
    expect(supplyChip(dv, dIron, buyDiscTile, []).fraction).toBe('3/4');
    expect(
      clientCall<{ chip: { resource: string }; spare: number; deposits: { total: number } }[]>(dv, { m: 'supply', orders: buyDiscTile, errors: [] })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 3, deposits: { total: 4 } });

    // The known road looks open but something unseen cuts it (#3695): the buyer takes none of the new Iron either.
    const cutView: PlayerView = { ...dv, diplomacy: { ...dv.diplomacy, commercial_partners: [2], blocked_partners: [2] } };
    expect(supplyChip(cutView, dIron, buyDiscTile, []).fraction).toBe('3/4');
    expect(
      clientCall<{ chip: { resource: string }; spare: number }[]>(cutView, { m: 'supply', orders: buyDiscTile, errors: [] })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 3 });

    // The other way: the deal runs by a road we have not seen, so the buyer takes the new Iron.
    const openView: PlayerView = { ...dv, diplomacy: { ...dv.diplomacy, commercial_partners: [], blocked_partners: [] } };
    expect(supplyChip(openView, dIron, buyDiscTile, []).fraction).toBe('1/2');
    expect(
      clientCall<{ chip: { resource: string }; spare: number }[]>(openView, { m: 'supply', orders: buyDiscTile, errors: [] })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 1 });

    // Connected by road: the active export lease delivers 3 of 4 Iron, leaving 1 for the existing Pikeman (0/1 spare).
    connectForTrade(exportBase);
    const exportSave = coreFixture(exportBase).replace(
      '"diplomacy":{',
      '"diplomacy":{"resource_deals":[{"from":0,"to":2,"resource":"Iron","amount":3,"turns_left":10}],',
    );
    const exportWasm = makeCore();
    exportWasm.load(exportSave);
    const ev = exportWasm.view(0);
    const eIron = ev.supply!.find((s) => s.resource === 'Iron')!;
    expect(eIron.supplied.total).toBe(0);
    expect(eIron.spare).toBe(-1);
    const ec2 = ev.cities.find((c) => c.id === 2)!;
    const buyExportTile: Order[] = [{ type: 'BuyTile', city: 1, tile: fromOffset(6, 4) }];
    // Engine rejects follow-up City 2 Pikeman because 3 of 4 Iron go to the active export lease, leaving 1 for the existing Pikeman.
    const exportProbe = exportWasm.validate(0, [...buyExportTile, { type: 'BuyItem', city: 2, item: pikeman }]);
    expect(exportProbe).toHaveLength(1);
    expect(exportProbe[0]!.index).toBe(1);
    const chipExport = supplyChip(ev, eIron, buyExportTile, []);
    expect(chipExport.fraction).toBe('0/1');
    expect(chipExport.supplied).toBe(1);
    expect(chipExport.idle).toBe(0);
    expect(purchasePreviews(exportWasm, ec2, ev, buyExportTile, []).options.get(itemKey(pikeman))?.reason).toContain('Iron');
    expect(purchasePreviews(remote(), ec2, ev, buyExportTile, []).options.get(itemKey(pikeman))?.reason).toContain('Iron');
    const exportTipHtml = renderToStaticMarkup(chipExport.tip);
    expect(exportTipHtml).toContain('Buying Iron deposit in City 1');
    expect(exportTipHtml).toContain('Additional export to');
    expect(
      clientCall<{ chip: { resource: string; idle: number }; spare: number; deposits: { total: number } }[]>(ev, { m: 'supply', orders: buyExportTile, errors: [] })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 0, deposits: { total: 1 }, chip: { idle: 0 } });
    // Undo & rejection revert export projection cleanly.
    const rejExport: OrderError[] = [{ index: 0, message: 'Not enough Gold' }];
    expect(supplyChip(ev, eIron, [], []).fraction).toBe('0/0');
    expect(supplyChip(ev, eIron, buyExportTile, rejExport).fraction).toBe('0/0');
    expect(
      clientCall<{ chip: { resource: string }; spare: number; deposits: { total: number } }[]>(ev, { m: 'supply', orders: buyExportTile, errors: rejExport })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 0, deposits: { total: 0 } });

    // 5. Restored supply clears contradictory idle and shortage warnings when BuyTile covers all 3 Pikemen.
    const { st: idleState } = buildDepositState('700015', 'Athens', true);
    idleState.units = [];
    idleState.nextUnitId = 0;
    const p1 = spawnUnit(idleState, 0, 'Pikeman', fromOffset(8, 8), false);
    const p2 = spawnUnit(idleState, 0, 'Pikeman', fromOffset(9, 8), false);
    const p3 = spawnUnit(idleState, 0, 'Pikeman', fromOffset(10, 8), false);
    idleState.players[0]!.supply = [
      { user: { kind: 'Unit', unit: p1.id }, resource: 'Iron', since: 1, idle: false },
      { user: { kind: 'Unit', unit: p2.id }, resource: 'Iron', since: 2, idle: false },
      { user: { kind: 'Unit', unit: p3.id }, resource: 'Iron', since: 3, idle: true },
    ];
    const idleWasm = makeCore();
    idleWasm.load(coreFixture(idleState));
    const idv = idleWasm.view(0);
    const idIron = idv.supply!.find((s) => s.resource === 'Iron')!;
    expect(idIron.supplied.total).toBe(2);
    expect(idIron.spare).toBe(-1);
    expect(idIron.idle).toHaveLength(1);
    const idc2 = idv.cities.find((c) => c.id === 2)!;
    const buyRestoreTile: Order[] = [{ type: 'BuyTile', city: 1, tile: fromOffset(6, 4) }];
    expect(idleWasm.validate(0, [...buyRestoreTile, { type: 'BuyItem', city: 2, item: pikeman }])).toEqual([]);
    const chipRestored = supplyChip(idv, idIron, buyRestoreTile, []);
    expect(chipRestored.fraction).toBe('1/4');
    expect(chipRestored.short).toBe(false);
    expect(chipRestored.idle).toBe(0);
    const restoredTipText = renderToStaticMarkup(chipRestored.tip).replace(/<[^>]+>/g, '');
    expect(restoredTipText).toContain('3 of 4 Iron at work');
    expect(restoredTipText).not.toContain('Short by');
    expect(restoredTipText).not.toContain('1 idle');
    expect(purchasePreviews(remote(), idc2, idv, buyRestoreTile, []).options.get(itemKey(pikeman))?.reason).toBeNull();
    expect(
      clientCall<{ chip: { resource: string; short: boolean; idle: number }; spare: number; atWork: number; deposits: { total: number } }[]>(idv, { m: 'supply', orders: buyRestoreTile, errors: [] })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 1, atWork: 3, deposits: { total: 4 }, chip: { short: false, idle: 0 } });

    // Undo and rejection restore the original idle shortage warning.
    expect(supplyChip(idv, idIron, [], []).short).toBe(true);
    expect(supplyChip(idv, idIron, [], []).idle).toBe(1);
    const rejRestore: OrderError[] = [{ index: 0, message: 'Not enough Gold' }];
    expect(supplyChip(idv, idIron, buyRestoreTile, rejRestore).short).toBe(true);
    expect(supplyChip(idv, idIron, buyRestoreTile, rejRestore).idle).toBe(1);
    expect(
      clientCall<{ chip: { resource: string; short: boolean; idle: number }; spare: number; deposits: { total: number } }[]>(idv, { m: 'supply', orders: buyRestoreTile, errors: rejRestore })
        .find((t) => t.chip.resource === 'Iron'),
    ).toMatchObject({ spare: 0, deposits: { total: 2 }, chip: { short: true, idle: 1 } });
  });

  it('disbanding a Tank reconciles Industry Steel and Machines chips, summaries, and tips (including undo and rejection)', () => {
    const buildTankDisbandFixture = (seed: string, tankCount: 1 | 2) => {
      const setup = makeStandardSetup(seed, 'Athens', 'India', 'P0', 'P1');
      setup.width = setup.height = 20;
      setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
      setup.rule_experiments = { ...setup.rule_experiments, industry: true };
      const st = createState(setup);
      st.units = [];
      st.nextUnitId = 0;
      st.terrain.fill('Grassland');
      st.resource!.fill(null);
      st.improved!.fill(0);
      st.ruin.fill(0);
      st.owner.fill(-1);
      st.tileCity.fill(-1);
      for (const p of st.players) {
        p.gold = 20000;
        p.techs = [...treeTechs(true)];
        p.explored.fill(1);
      }
      st.cities = [4, 13].map((col, i): MCity => ({
        id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
        population: 10, food: 0, prod: 0, producing: null, bought: null,
        buildings: i === 0 ? ['Workshop', 'Forge', 'Factory'] : ['Workshop', 'Forge'],
        hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
      }));
      st.nextCityId = 3;
      for (const c of st.cities) {
        for (const h of [c.pos, ...neighbors(c.pos)]) {
          st.owner[idxOf(st, h)] = c.owner;
          st.tileCity[idxOf(st, h)] = c.id;
        }
      }
      const ring = neighbors(st.cities[0]!.pos);
      st.resource![idxOf(st, ring[0]!)] = 'Iron';
      st.improved![idxOf(st, ring[0]!)] = 1;
      st.resource![idxOf(st, ring[1]!)] = 'Oil'; // 1 Oil deposit = 2 Oil; 1 Factory = 1 Steel -> 1 Machine
      const t1 = spawnUnit(st, 0, 'Tank', fromOffset(8, 8), false);
      if (tankCount === 2) {
        spawnUnit(st, 0, 'Tank', fromOffset(9, 8), false);
      }
      const wasm = makeCore();
      wasm.load(coreFixture(st));
      return { wasm, view: wasm.view(0), tankId: t1.id };
    };

    // 1. Two Tanks on 1 Factory (2 Steel total with City 2's Forge) + 2 Oil -> 1 Machine:
    // disbanding Tank 1 clears the Machines shortage warning cleanly.
    const two = buildTankDisbandFixture('700017', 2);
    expect(two.view.industry!.steel_supply).toBe(2);
    expect(two.view.industry!.machines_supply).toBe(1);
    expect(two.view.industry!.machines_used).toBe(2);
    const disbandFirst: Order[] = [{ type: 'DisbandUnit', unit: two.tankId }];
    expect(two.wasm.validate(0, disbandFirst)).toEqual([]);

    const beforeTwo = industryChips(two.view, [], []);
    expect(beforeTwo.machines.short).toBe(true);
    expect(renderToStaticMarkup(beforeTwo.machines.tip)).toContain('Short by 1');

    const afterTwo = industryChips(two.view, disbandFirst, []);
    expect(afterTwo.steel.used).toBe(1);
    expect(afterTwo.steel.supply).toBe(2);
    expect(afterTwo.steel.spare).toBe(1);
    expect(afterTwo.steel.short).toBe(false);
    const steelTwoTip = renderToStaticMarkup(afterTwo.steel.tip);
    expect(steelTwoTip).not.toContain('Short of Steel');

    expect(afterTwo.machines.used).toBe(1);
    expect(afterTwo.machines.supply).toBe(1);
    expect(afterTwo.machines.spare).toBe(0);
    expect(afterTwo.machines.summary).toContain('0 of 1 spare (1 in use, 1 freed this turn)');
    expect(afterTwo.machines.summary).not.toContain('needs 2');
    const machTwoTip = renderToStaticMarkup(afterTwo.machines.tip);
    expect(machTwoTip).toContain('Machines · 0 spare of 1');
    expect(machTwoTip).not.toContain('Short of Machines');
    expect(machTwoTip).not.toContain('Short by');
    expect(machTwoTip).not.toContain('1 idle');

    // Undo and rejection restore the original shortage warnings.
    const rejDisband: OrderError[] = [{ index: 0, message: 'Unit already acted' }];
    const rejectedTwo = industryChips(two.view, disbandFirst, rejDisband);
    expect(rejectedTwo.machines.short).toBe(true);
    expect(renderToStaticMarkup(rejectedTwo.machines.tip)).toContain('Short by 1');

    // 2. One Tank on 1 Factory + 2 Oil -> 1 Machine: disbanding it updates Steel to 0/1 (1 free) and Machines to 0/1 (1 spare).
    const one = buildTankDisbandFixture('700018', 1);
    const disbandOnly: Order[] = [{ type: 'DisbandUnit', unit: one.tankId }];
    expect(one.wasm.validate(0, disbandOnly)).toEqual([]);

    const afterOne = industryChips(one.view, disbandOnly, []);
    expect(afterOne.steel.used).toBe(0);
    expect(afterOne.steel.supply).toBe(2);
    expect(afterOne.steel.spare).toBe(2);
    expect(afterOne.steel.short).toBe(false);
    expect(afterOne.steel.summary).toContain('2 of 2 spare');
    const steelOneTip = renderToStaticMarkup(afterOne.steel.tip);
    expect(steelOneTip).toContain('Steel · 2 spare of 2');
    expect(steelOneTip).toContain('Spare</span><span>2</span>');

    expect(afterOne.machines.used).toBe(0);
    expect(afterOne.machines.supply).toBe(1);
    expect(afterOne.machines.spare).toBe(1);
    expect(afterOne.machines.short).toBe(false);
    expect(afterOne.machines.summary).toContain('1 of 1 spare (0 in use, 1 freed this turn)');
    expect(renderToStaticMarkup(afterOne.machines.tip)).toContain('Machines · 1 spare of 1');

    // Undo and rejection revert Steel back to 1/2 (1 spare) and Machines back to 0/1 (0 spare).
    expect(industryChips(one.view, [], []).steel.used).toBe(1);
    expect(industryChips(one.view, [], []).steel.spare).toBe(1);
    expect(industryChips(one.view, disbandOnly, rejDisband).steel.used).toBe(1);
    expect(industryChips(one.view, disbandOnly, rejDisband).steel.spare).toBe(1);
  });

  it('Cavalry to Autonomous Armour upgrade shares a Microchip batch, reuses Machines and falls back when the Fab is full', () => {
    const buildUpgradeFixture = (
      seed: string,
      factories: 1 | 2,
      chipUsers: number,
      unitsToSpawn: UnitKind[],
      gold = 20000,
      faction: 'Athens' | 'Inca' = 'Athens',
      lastUnitInCity = false,
      coalMined = true,
      withNiter = false,
    ) => {
      const setup = makeStandardSetup(seed, faction, 'India', 'P0', 'P1');
      setup.width = setup.height = 20;
      setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
      setup.rule_experiments = { ...setup.rule_experiments, industry: true };
      const st = createState(setup);
      st.units = [];
      st.nextUnitId = 0;
      st.terrain.fill('Grassland');
      st.resource!.fill(null);
      st.improved!.fill(0);
      st.ruin.fill(0);
      st.owner.fill(-1);
      st.tileCity.fill(-1);
      for (const p of st.players) {
        p.gold = gold;
        p.techs = [...treeTechs(true)];
        p.explored.fill(1);
      }
      st.cities = [4, 13].map((col, i): MCity => ({
        id: i + 1, owner: 0, founder: 0, name: `City ${i + 1}`, pos: fromOffset(col, 4),
        population: 10, food: 0, prod: 0, producing: null, bought: null,
        buildings: i < factories ? ['Workshop', 'Forge', 'Factory'] : ['Workshop', 'Forge'],
        hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i === 0, foundedTurn: 1, resistance: 0,
      }));
      st.cities[0]!.buildings.push('ChipFab');
      if (chipUsers === 1 && unitsToSpawn.length === 2) {
        st.cities.push({ ...st.cities[1]!, id: 3, name: 'Third Forge', pos: fromOffset(13, 13), buildings: ['Workshop', 'Forge'] });
      }
      st.nextCityId = st.cities.length + 1;
      for (const c of st.cities) {
        for (const h of [c.pos, ...neighbors(c.pos)]) {
          st.owner[idxOf(st, h)] = c.owner;
          st.tileCity[idxOf(st, h)] = c.id;
        }
      }
      const ring = neighbors(st.cities[0]!.pos);
      st.resource![idxOf(st, ring[0]!)] = 'Iron';
      st.improved![idxOf(st, ring[0]!)] = 1;
      st.resource![idxOf(st, ring[1]!)] = 'Oil'; // 2 Oil
      st.resource![idxOf(st, ring[2]!)] = 'Silicon'; // 2 Silicon
      st.resource![idxOf(st, ring[5]!)] = 'Coal'; // 2 Coal
      st.improved![idxOf(st, ring[5]!)] = coalMined ? 1 : 0;
      if (withNiter) {
        st.cities[0]!.buildings.push('MunitionsWorks');
        const ring2 = neighbors(st.cities[1]!.pos);
        st.resource![idxOf(st, ring2[0]!)] = 'Niter'; // 2 Niter
      }
      for (let i = 0; i < chipUsers; i++) {
        spawnUnit(st, 0, 'CombatDrone', fromOffset(8 + i, 8), false);
      }
      const ids = unitsToSpawn.map((kind, i) => {
        const pos = lastUnitInCity && i === unitsToSpawn.length - 1 ? st.cities[0]!.pos : ring[3 + i]!;
        return spawnUnit(st, 0, kind, pos, false).id;
      });
      const wasm = makeCore();
      wasm.load(coreFixture(st));
      return { wasm, view: wasm.view(0), ids };
    };

    // One Works supplies the Musketman and the first Pikeman upgrade. The second runs out
    // at Musketman, not the later step to Mechanised Infantry that needs Machines (#3695).
    const pikeFix = buildUpgradeFixture('700018', 1, 0, ['Pikeman', 'Pikeman', 'Musketman', 'Tank'], 20000, 'Athens', true, false, true);
    const [pike1, pike2] = pikeFix.ids as [number, number];
    const pikeUp: Order[] = [{ type: 'UpgradeUnit', unit: pike1 }, { type: 'UpgradeUnit', unit: pike2 }];
    expect(pikeFix.view.industry).toMatchObject({ munitions_supply: 2, munitions_used: 1 });
    expect(pikeFix.view.supply!.find((x) => x.resource === 'Niter')!.spare).toBe(1);
    const pikeErrors = pikeFix.wasm.validate(0, pikeUp);
    expect(pikeErrors.map((e) => e.index)).toEqual([1]);
    expect(pikeErrors[0]!.message).toMatch(/upgrading to Musketman: .*Munitions/);
    const pikeQueued = pendingSpend(pikeFix.view, pikeUp.slice(0, 1), []).available({ type: 'UpgradeUnit', unit: pike2 });
    const pikeCheck = upgradeCheck(
      pikeFix.view.units.find((u) => u.id === pike2)!,
      pikeFix.view,
      pikeQueued.gold,
      pikeQueued.supply,
      pikeQueued.machines,
      pikeQueued.steel,
      pikeQueued.munitions,
    )!;
    expect(pikeCheck).toMatchObject({ to: 'Musketman', steps: ['Musketman'], cost: 58, need: null, blocker: 'No Munitions to spare after your queued orders: build another Munitions Works.' });

    // One Fab batch supplies both upgrades. Nuclear Fission removes the extra Oil.
    const cavFix = buildUpgradeFixture('700019', 1, 0, ['Cavalry', 'Cavalry']);
    const [cav1Id, cav2Id] = cavFix.ids as [number, number];
    const cav1 = cavFix.view.units.find((u) => u.id === cav1Id)!;
    const cav2 = cavFix.view.units.find((u) => u.id === cav2Id)!;
    expect(cav1.upgrade_to).toBe('AutonomousArmour');
    expect(cav2.upgrade_to).toBe('AutonomousArmour');
    const up1: Order[] = [{ type: 'UpgradeUnit', unit: cav1Id }];
    const upBoth: Order[] = [...up1, { type: 'UpgradeUnit', unit: cav2Id }];
    expect(cavFix.wasm.validate(0, up1)).toEqual([]);
    expect(cavFix.wasm.validate(0, upBoth)).toEqual([]);
    const shared = pendingSupply(cavFix.view, upBoth);
    expect(shared.microchipsDelta).toBe(2);
    expect(shared.machinesDelta).toBe(1);
    expect(shared.net.get('Oil')).toBe(1);
    expect(shared.net.get('Silicon')).toBe(1);
    expect(pendingSpend(cavFix.view, upBoth, []).supply.get('Silicon')).toBe(1);
    expect(industryChips(cavFix.view, upBoth).microchips).toMatchObject({ used: 2, supply: 2, spare: 0 });

    const oil = cavFix.view.supply!.find((s) => s.resource === 'Oil')!;
    const silicon = cavFix.view.supply!.find((s) => s.resource === 'Silicon')!;
    expect(supplyChip(cavFix.view, oil, up1, []).fraction).toBe('1/2');
    expect(supplyChip(cavFix.view, silicon, up1, []).fraction).toBe('1/2');
    const pendingUp1 = pendingSupply(cavFix.view, up1, []);
    expect(pendingUp1.net.get('Oil')).toBe(1);
    expect(pendingUp1.net.get('Silicon')).toBe(1);
    // In Industry #3691, Cavalry uses Steel (reused atomically into Machines), not Coal.
    expect(pendingUp1.net.get('Coal')).toBeUndefined();
    expect(industryChips(cavFix.view, up1, []).machines.spare).toBe(0);
    const rustUp1 = clientCall<{ chip: { resource: string }; spare: number }[]>(cavFix.view, { m: 'supply', orders: up1, errors: [] });
    expect(rustUp1.find((t) => t.chip.resource === 'Oil')?.spare).toBe(1);
    expect(rustUp1.find((t) => t.chip.resource === 'Silicon')?.spare).toBe(1);

    const spendUp1 = pendingSpend(cavFix.view, up1, []);
    const b2 = spendUp1.available({ type: 'UpgradeUnit', unit: cav2Id });
    expect(b2.machines).toBe(1);
    expect(b2.microchips).toBe(1);
    expect(upgradeCheck(cav2, cavFix.view, b2.gold, b2.supply, b2.machines, b2.steel, b2.munitions, b2.microchips)).toMatchObject({ to: 'AutonomousArmour', blocker: null });
    // Already-selected Cav 1 gets its own Machine and resource reservation back so it remains cancellable.
    const b1 = spendUp1.available({ type: 'UpgradeUnit', unit: cav1Id }, 0);
    expect(b1.machines).toBe(0);
    expect(upgradeCheck(cav1, cavFix.view, b1.gold, b1.supply, b1.machines)?.blocker).toBeNull();

    // Undo and rejection revert Oil, Silicon, Machines, and unblock Cav 2.
    expect(supplyChip(cavFix.view, oil, [], []).fraction).toBe('2/2');
    const b2Undo = pendingSpend(cavFix.view, [], []).available({ type: 'UpgradeUnit', unit: cav2Id });
    expect(upgradeCheck(cav2, cavFix.view, b2Undo.gold, b2Undo.supply, b2Undo.machines)?.blocker).toBeNull();
    const rejUp1: OrderError[] = [{ index: 0, message: 'Unit already acted' }];
    expect(supplyChip(cavFix.view, oil, up1, rejUp1).fraction).toBe('2/2');
    const b2Rej = pendingSpend(cavFix.view, up1, rejUp1).available({ type: 'UpgradeUnit', unit: cav2Id });
    expect(upgradeCheck(cav2, cavFix.view, b2Rej.gold, b2Rej.supply, b2Rej.machines)?.blocker).toBeNull();
    expect(
      clientCall<{ chip: { resource: string }; spare: number }[]>(cavFix.view, { m: 'supply', orders: up1, errors: rejUp1 })
        .find((t) => t.chip.resource === 'Oil')?.spare,
    ).toBe(2);

    // 2. Upgrading an existing Oil/Machines user (Tank -> AutonomousArmour) preserves Oil and Machines, adding only Silicon.
    const tankFix = buildUpgradeFixture('700020', 1, 0, ['Tank']);
    const [tankId] = tankFix.ids as [number];
    const upTank: Order[] = [{ type: 'UpgradeUnit', unit: tankId }];
    expect(tankFix.wasm.validate(0, upTank)).toEqual([]);
    const tOil = tankFix.view.supply!.find((s) => s.resource === 'Oil')!;
    const tSil = tankFix.view.supply!.find((s) => s.resource === 'Silicon')!;
    expect(tOil.spare).toBe(1);
    expect(supplyChip(tankFix.view, tOil, upTank, []).fraction).toBe('1/2');
    expect(supplyChip(tankFix.view, tSil, upTank, []).fraction).toBe('1/2');
    expect(pendingSupply(tankFix.view, upTank, []).net.get('Oil') ?? 0).toBe(0);
    expect(pendingSupply(tankFix.view, upTank, []).machinesDelta).toBe(0);
    const rustTank = clientCall<{ chip: { resource: string }; spare: number }[]>(tankFix.view, { m: 'supply', orders: upTank, errors: [] });
    expect(rustTank.find((t) => t.chip.resource === 'Oil')?.spare).toBe(1);
    expect(rustTank.find((t) => t.chip.resource === 'Silicon')?.spare).toBe(1);

    // 3. One spare Microchip with spare Machines (2 Factories, 2 Oil, 1 drone, 2 Cavalry):
    // WASM resolves Cav 1 -> AutonomousArmour and Cav 2 -> MainBattleTank (shorter fallback path,
    // cheaper Gold cost, no Silicon). Both TS and Rust forecasts must match exact target, cost, and supply.
    const fallbackFix = buildUpgradeFixture('700021', 2, 1, ['Cavalry', 'Cavalry']);
    const [fCav1Id, fCav2Id] = fallbackFix.ids as [number, number];
    const fCav1 = fallbackFix.view.units.find((u) => u.id === fCav1Id)!;
    const fCav2 = fallbackFix.view.units.find((u) => u.id === fCav2Id)!;
    expect(fCav1.upgrade_to).toBe('AutonomousArmour');
    expect(fCav2.upgrade_to).toBe('AutonomousArmour');
    const fullCost = fCav1.upgrade_breakdown!.total;
    const shorterBreakdown = upgradeStepBreakdown(
      fCav2.upgrade_breakdown!,
      fCav2.kind,
      fCav2.upgrade_steps!.slice(0, -1),
      'Athens',
    );
    const shorterCost = shorterBreakdown.total;
    expect(shorterCost).toBeGreaterThan(0);
    expect(shorterCost).toBeLessThan(fullCost);

    const fUp1: Order[] = [{ type: 'UpgradeUnit', unit: fCav1Id }];
    const fUpBoth: Order[] = [...fUp1, { type: 'UpgradeUnit', unit: fCav2Id }];
    expect(fallbackFix.wasm.validate(0, fUpBoth)).toEqual([]);

    // Confirm WASM resolution produces 1 AutonomousArmour + 1 MainBattleTank and spends fullCost + shorterCost.
    const resolvedWasm = makeCore();
    resolvedWasm.load(fallbackFix.wasm.save());
    resolvedWasm.endTurn({ 0: fUpBoth, 1: [], 2: [] });
    const nextView = resolvedWasm.view(0);
    expect(nextView.units.find((u) => u.id === fCav1Id)?.kind).toBe('AutonomousArmour');
    expect(nextView.units.find((u) => u.id === fCav2Id)?.kind).toBe('MainBattleTank');

    // Before queuing Cav 2: upgradeCheck advertises the exact MainBattleTank fallback (cost, steps, Oil need, heldBack).
    const fb2 = pendingSpend(fallbackFix.view, fUp1, []).available({ type: 'UpgradeUnit', unit: fCav2Id });
    expect(fb2.machines).toBe(0);
    expect(fb2.microchips).toBe(1);
    expect(fb2.steel).toBe(-1);
    const checkCav2 = upgradeCheck(fCav2, fallbackFix.view, fb2.gold, fb2.supply, fb2.machines, fb2.steel, fb2.munitions, fb2.microchips)!;
    expect(checkCav2.to).toBe('MainBattleTank');
    expect(checkCav2.steps).toEqual(['EarlyTank', 'Tank', 'MainBattleTank']);
    expect(checkCav2.cost).toBe(shorterCost);
    // Under Industry #3691, MainBattleTank directly uses Machines (no raw Oil leak on upgrade_need).
    expect(checkCav2.need).toBeNull();
    expect(checkCav2.blocker).toBeNull();
    expect(checkCav2.heldBack).toMatchObject({ to: 'AutonomousArmour', supply_need: 'Microchips' });
    expect(upgradeStepBreakdown(fCav2.upgrade_breakdown!, fCav2.kind, checkCav2.steps!, 'Athens').total).toBe(shorterCost);

    // The first uses the existing batch. Only the second upgrade needs more Oil.
    const spendBoth = pendingSpend(fallbackFix.view, fUpBoth, []);
    expect(spendBoth.gold).toBe(fallbackFix.view.economy.gold - fullCost - shorterCost);
    expect(spendBoth.supply.get('Silicon') ?? 0).toBe(0);
    expect(spendBoth.supply.get('Oil')).toBe(1);
    const pendingBoth = pendingSupply(fallbackFix.view, fUpBoth, []);
    expect(pendingBoth.net.get('Silicon') ?? 0).toBe(0);
    expect(pendingBoth.net.get('Oil')).toBe(1);
    expect(pendingBoth.queued.get('Oil')).toBe(1);
    expect(pendingBoth.microchipsEntries.map(e => e.label)).toEqual(['Upgrading Cavalry to Autonomous Armour']);
    expect(pendingBoth.entries.filter((e) => e.resource === 'Oil' && e.delta === 1).map((e) => e.label)).toEqual([
      'Upgrading Cavalry to Main Battle Tank',
    ]);
    // Both already-queued units remain cancellable/accurate when checked via available(order, index).
    const fb1Queued = spendBoth.available({ type: 'UpgradeUnit', unit: fCav1Id }, 0);
    expect(upgradeCheck(fCav1, fallbackFix.view, fb1Queued.gold, fb1Queued.supply, fb1Queued.machines, fb1Queued.steel, fb1Queued.munitions, fb1Queued.microchips)).toMatchObject({
      to: 'AutonomousArmour',
      cost: fullCost,
      blocker: null,
    });
    const fb2Queued = spendBoth.available({ type: 'UpgradeUnit', unit: fCav2Id }, 1);
    expect(upgradeCheck(fCav2, fallbackFix.view, fb2Queued.gold, fb2Queued.supply, fb2Queued.machines, fb2Queued.steel, fb2Queued.munitions, fb2Queued.microchips)).toMatchObject({
      to: 'MainBattleTank',
      cost: shorterCost,
      need: null,
      blocker: null,
    });

    const rustBoth = clientCall<{ chip: { resource: string; summary: string }; spare: number; queued?: { label: string; count: number }[] }[]>(
      fallbackFix.view,
      { m: 'supply', orders: fUpBoth, errors: [] },
    );
    const rustSil = rustBoth.find((t) => t.chip.resource === 'Silicon')!;
    const rustOil = rustBoth.find((t) => t.chip.resource === 'Oil')!;
    expect(rustSil.spare).toBe(1);
    expect(rustSil.queued ?? []).toEqual([]);
    expect(rustOil.spare).toBe(0);
    expect(rustOil.queued?.map((p) => p.label)).toEqual(['Upgrading Cavalry to Main Battle Tank']);

    // Tight treasury (exact fullCost + shorterCost < 2 * fullCost): both WASM and clients accept both upgrades.
    const tightFix = buildUpgradeFixture('700021', 2, 1, ['Cavalry', 'Cavalry'], fullCost + shorterCost);
    const tightView = tightFix.view;
    expect(tightView.economy.gold).toBe(fullCost + shorterCost);
    expect(tightFix.wasm.validate(0, fUpBoth)).toEqual([]);
    const tightFb2 = pendingSpend(tightView, fUp1, []).available({ type: 'UpgradeUnit', unit: fCav2Id });
    expect(tightFb2.gold).toBe(shorterCost);
    expect(upgradeCheck(tightView.units.find((u) => u.id === fCav2Id)!, tightView, tightFb2.gold, tightFb2.supply, tightFb2.machines, tightFb2.steel, tightFb2.munitions, tightFb2.microchips)).toMatchObject({
      to: 'MainBattleTank',
      cost: shorterCost,
      blocker: null,
    });
    expect(pendingSpend(tightView, fUpBoth, []).gold).toBe(0);
    expect(pendingSupply(tightView, fUpBoth, []).net.get('Oil')).toBe(1);
    expect(pendingSupply(tightView, fUpBoth, []).net.get('Silicon') ?? 0).toBe(0);
    expect(
      clientCall<{ chip: { resource: string }; spare: number; queued: { label: string }[] }[]>(tightView, { m: 'supply', orders: fUpBoth, errors: [] })
        .find((t) => t.chip.resource === 'Oil')?.queued.map((p) => p.label),
    ).toEqual([
      'Upgrading Cavalry to Main Battle Tank',
    ]);

    // Undo / rejection of Cav 1 restores Cav 2's full AutonomousArmour target and cost.
    const rejCav1: OrderError[] = [{ index: 0, message: 'Unit already acted' }];
    const fb2Rej = pendingSpend(fallbackFix.view, fUp1, rejCav1).available({ type: 'UpgradeUnit', unit: fCav2Id });
    expect(upgradeCheck(fCav2, fallbackFix.view, fb2Rej.gold, fb2Rej.supply, fb2Rej.machines, fb2Rej.steel, fb2Rej.munitions, fb2Rej.microchips)).toMatchObject({
      to: 'AutonomousArmour',
      cost: fullCost,
      need: null,
      blocker: null,
      heldBack: null,
    });

    // 4. Reverse direction: 2 Combat Drones consume both Microchips (0 spare), so Cavalry starts held back at
    // MainBattleTank (shorterCost). Disbanding Drone 1 BEFORE upgrading Cavalry unlocks AutonomousArmour (fullCost)
    // and leaves 0 spare Microchips. Upgrading first keeps MainBattleTank and leaves 1 spare Microchip.
    const unlockFix = buildUpgradeFixture('700021', 2, 2, ['Cavalry']);
    const [uCavId] = unlockFix.ids as [number];
    const uCav = unlockFix.view.units.find((u) => u.id === uCavId)!;
    const drone1 = unlockFix.view.units.find((u) => u.kind === 'CombatDrone')!;
    const uSil = unlockFix.view.supply!.find((s) => s.resource === 'Silicon')!;
    expect(uSil.spare).toBe(1);
    expect(uCav.upgrade_to).toBe('MainBattleTank');
    expect(uCav.upgrade_held_back).toMatchObject({ to: 'AutonomousArmour', supply_need: 'Microchips' });
    expect(uCav.upgrade_full_plan?.to).toBe('AutonomousArmour');
    expect(uCav.upgrade_full_plan?.breakdown.total).toBe(fullCost);

    const disbandDrone: Order[] = [{ type: 'DisbandUnit', unit: drone1.id }];
    const disbandThenUp: Order[] = [{ type: 'DisbandUnit', unit: drone1.id }, { type: 'UpgradeUnit', unit: uCavId }];
    const upThenDisband: Order[] = [{ type: 'UpgradeUnit', unit: uCavId }, { type: 'DisbandUnit', unit: drone1.id }];
    expect(unlockFix.wasm.validate(0, disbandThenUp)).toEqual([]);
    expect(unlockFix.wasm.validate(0, upThenDisband)).toEqual([]);

    // Confirm WASM resolution for both orderings.
    const resUnlock = makeCore();
    resUnlock.load(unlockFix.wasm.save());
    resUnlock.endTurn({ 0: disbandThenUp, 1: [], 2: [] });
    const unlockedNext = resUnlock.view(0);
    expect(unlockedNext.units.find((u) => u.id === uCavId)?.kind).toBe('AutonomousArmour');
    expect(unlockedNext.supply!.find((s) => s.resource === 'Silicon')?.spare).toBe(1);

    const resKeepShort = makeCore();
    resKeepShort.load(unlockFix.wasm.save());
    resKeepShort.endTurn({ 0: upThenDisband, 1: [], 2: [] });
    const shortNext = resKeepShort.view(0);
    expect(shortNext.units.find((u) => u.id === uCavId)?.kind).toBe('MainBattleTank');
    expect(shortNext.supply!.find((s) => s.resource === 'Silicon')?.spare).toBe(1);

    // Ordering A (Disband -> Upgrade): after disbanding Drone 1, upgradeCheck advertises AutonomousArmour (fullCost, no heldBack).
    const afterDisband = pendingSpend(unlockFix.view, disbandDrone, []).available({ type: 'UpgradeUnit', unit: uCavId });
    const unlockedCheck = upgradeCheck(uCav, unlockFix.view, afterDisband.gold, afterDisband.supply, afterDisband.machines, afterDisband.steel, afterDisband.munitions, afterDisband.microchips)!;
    expect(unlockedCheck).toMatchObject({
      to: 'AutonomousArmour',
      cost: fullCost,
      need: null,
      blocker: null,
      heldBack: null,
    });
    expect(unlockedCheck.steps).toEqual(['EarlyTank', 'Tank', 'MainBattleTank', 'AutonomousArmour']);
    expect(upgradeStepBreakdown(unlockedCheck.breakdown!, uCav.kind, unlockedCheck.steps!, 'Athens').total).toBe(fullCost);

    const spendDisbandThenUp = pendingSpend(unlockFix.view, disbandThenUp, []);
    expect(spendDisbandThenUp.gold).toBe(unlockFix.view.economy.gold - fullCost);
    const queuedAt1 = spendDisbandThenUp.available({ type: 'UpgradeUnit', unit: uCavId }, 1);
    expect(upgradeCheck(uCav, unlockFix.view, queuedAt1.gold, queuedAt1.supply, queuedAt1.machines, queuedAt1.steel, queuedAt1.munitions, queuedAt1.microchips)).toMatchObject({
      to: 'AutonomousArmour',
      cost: fullCost,
      blocker: null,
      heldBack: null,
    });
    const pendingDisbandThenUp = pendingSupply(unlockFix.view, disbandThenUp, []);
    expect(pendingDisbandThenUp.net.get('Silicon') ?? 0).toBe(0);
    expect(pendingDisbandThenUp.effectiveSupply(uSil).spare).toBe(1);
    expect(pendingDisbandThenUp.microchipsEntries.map(e => [e.label, e.count])).toEqual([
      ['Disbanding Combat Drone', -1],
      ['Upgrading Cavalry to Autonomous Armour', 1],
    ]);
    const rustDisbandThenUp = clientCall<{ chip: { resource: string; summary: string }; spare: number; queued?: { label: string; count: number }[] }[]>(
      unlockFix.view,
      { m: 'supply', orders: disbandThenUp, errors: [] },
    );
    const rustUnlockSil = rustDisbandThenUp.find((t) => t.chip.resource === 'Silicon')!;
    expect(rustUnlockSil.spare).toBe(1);
    expect(rustUnlockSil.queued ?? []).toEqual([]);

    // Ordering B (Upgrade -> Disband): upgrade executes before disband, stays MainBattleTank (shorterCost), leaves 1 spare Silicon.
    const spendUpThenDisband = pendingSpend(unlockFix.view, upThenDisband, []);
    expect(spendUpThenDisband.gold).toBe(unlockFix.view.economy.gold - shorterCost);
    const queuedAt0 = spendUpThenDisband.available({ type: 'UpgradeUnit', unit: uCavId }, 0);
    expect(upgradeCheck(uCav, unlockFix.view, queuedAt0.gold, queuedAt0.supply, queuedAt0.machines, queuedAt0.steel, queuedAt0.munitions, queuedAt0.microchips)).toMatchObject({
      to: 'MainBattleTank',
      cost: shorterCost,
      need: null,
      blocker: null,
      heldBack: { to: 'AutonomousArmour', supply_need: 'Microchips' },
    });
    const pendingUpThenDisband = pendingSupply(unlockFix.view, upThenDisband, []);
    expect(pendingUpThenDisband.net.get('Silicon') ?? 0).toBe(0);
    expect(pendingUpThenDisband.microchipsDelta).toBe(-1);
    expect(pendingUpThenDisband.effectiveSupply(uSil).spare).toBe(1);
    expect(pendingUpThenDisband.entries.filter((e) => e.resource === 'Oil').map((e) => e.label)).toEqual([
      'Upgrading Cavalry to Main Battle Tank',
    ]);
    const rustUpThenDisband = clientCall<{ chip: { resource: string }; spare: number; queued?: { label: string; count: number }[] }[]>(
      unlockFix.view,
      { m: 'supply', orders: upThenDisband, errors: [] },
    );
    const rustReturnSil = rustUpThenDisband.find((t) => t.chip.resource === 'Silicon')!;
    expect(rustReturnSil.spare).toBe(1);
    expect(rustReturnSil.queued ?? []).toEqual([]);
    expect(rustUpThenDisband.find((t) => t.chip.resource === 'Oil')?.queued?.map((q) => q.label)).toEqual([
      'Upgrading Cavalry to Main Battle Tank',
    ]);

    // Gold gating: treasury between shorterCost and fullCost (fullCost - 1) rejects Disband -> Upgrade in WASM & UI,
    // while Upgrade -> Disband remains affordable.
    const midGoldFix = buildUpgradeFixture('700021', 2, 2, ['Cavalry'], fullCost - 1);
    const [mCavId] = midGoldFix.ids as [number];
    const mCav = midGoldFix.view.units.find((u) => u.id === mCavId)!;
    const mDrone1 = midGoldFix.view.units.find((u) => u.kind === 'CombatDrone')!;
    const mDisband: Order[] = [{ type: 'DisbandUnit', unit: mDrone1.id }];
    expect(midGoldFix.wasm.validate(0, [...mDisband, { type: 'UpgradeUnit', unit: mCavId }])).toHaveLength(1);
    expect(midGoldFix.wasm.validate(0, [{ type: 'UpgradeUnit', unit: mCavId }, ...mDisband])).toEqual([]);
    const mBal = pendingSpend(midGoldFix.view, mDisband, []).available({ type: 'UpgradeUnit', unit: mCavId });
    expect(upgradeCheck(mCav, midGoldFix.view, mBal.gold, mBal.supply, mBal.machines, mBal.steel, mBal.munitions, mBal.microchips)).toMatchObject({
      to: 'AutonomousArmour',
      cost: fullCost,
      blocker: `Needs ${fullCost} Gold (you have ${fullCost - 1})`,
    });
    expect(pendingSpend(midGoldFix.view, [{ type: 'UpgradeUnit', unit: mCavId }, ...mDisband], []).gold).toBe(fullCost - 1 - shorterCost);

    // Undo / rejection of DisbandUnit reverts Cavalry back to MainBattleTank with its held-back hint.
    const rejDisbandDrone: OrderError[] = [{ index: 0, message: 'Unit locked' }];
    const afterUndo = pendingSpend(unlockFix.view, [], []).available({ type: 'UpgradeUnit', unit: uCavId });
    expect(upgradeCheck(uCav, unlockFix.view, afterUndo.gold, afterUndo.supply, afterUndo.machines, afterUndo.steel, afterUndo.munitions, afterUndo.microchips)).toMatchObject({
      to: 'MainBattleTank',
      cost: shorterCost,
      need: null,
      blocker: null,
      heldBack: { to: 'AutonomousArmour', supply_need: 'Microchips' },
    });
    const afterRej = pendingSpend(unlockFix.view, disbandDrone, rejDisbandDrone).available({ type: 'UpgradeUnit', unit: uCavId });
    expect(upgradeCheck(uCav, unlockFix.view, afterRej.gold, afterRej.supply, afterRej.machines, afterRej.steel, afterRej.munitions, afterRej.microchips)).toMatchObject({
      to: 'MainBattleTank',
      cost: shorterCost,
      need: null,
      blocker: null,
      heldBack: { to: 'AutonomousArmour', supply_need: 'Microchips' },
    });

    // 5. Command-level dispatch (`upgradeSelected` / U key) for a unit whose turn-start `upgrade_cost`
    // was null due to a Machines shortage until an earlier Tank disband frees the only Machine.
    const machFix = buildUpgradeFixture('700021', 1, 0, ['Tank', 'Cavalry']);
    const [mTankId, mCav2Id] = machFix.ids as [number, number];
    const mCav2 = machFix.view.units.find((u) => u.id === mCav2Id)!;
    expect(mCav2.upgrade_cost).toBeNull();
    expect(mCav2.upgrade_supply_blocker).toContain('Machines');
    const disbandTank: Order[] = [{ type: 'DisbandUnit', unit: mTankId }];
    expect(machFix.wasm.validate(0, [...disbandTank, { type: 'UpgradeUnit', unit: mCav2Id }])).toEqual([]);
    expect(machFix.wasm.validate(0, [{ type: 'UpgradeUnit', unit: mCav2Id }, ...disbandTank])).toHaveLength(1);

    const prevGame = useGame.getState();
    try {
      // Before disbanding Tank: upgradeSelected refuses with the Machines blocker and queues nothing.
      useGame.setState({
        client: machFix.wasm,
        views: [machFix.view],
        humans: [0],
        seat: 0,
        orders: [[]],
        errors: [[]],
        selection: { kind: 'unit', id: mCav2Id },
        error: null,
      });
      upgradeSelected();
      expect(useGame.getState().orders[0]).toEqual([]);
      expect(useGame.getState().error).toContain('Machines');

      // After queuing DisbandUnit(Tank): upgradeSelected queues UpgradeUnit(Cavalry), stays error-free on re-issue, and cancelSelected clears it cleanly.
      useGame.setState({ orders: [disbandTank], errors: [[]], error: null });
      upgradeSelected();
      expect(useGame.getState().orders[0]).toEqual([...disbandTank, { type: 'UpgradeUnit', unit: mCav2Id }]);
      expect(useGame.getState().error).toBeNull();
      upgradeSelected();
      expect(useGame.getState().orders[0]).toEqual([...disbandTank, { type: 'UpgradeUnit', unit: mCav2Id }]);
      expect(useGame.getState().error).toBeNull();
      cancelSelected();
      expect(useGame.getState().orders[0]).toEqual(disbandTank);

      // Same scenario for moneyless Inca standing in its own city: disband clears null-cost Machines refusal without blaming city location.
      const incaFix = buildUpgradeFixture('700021', 1, 0, ['Tank', 'Cavalry'], 0, 'Inca', true);
      const [iTankId, iCavId] = incaFix.ids as [number, number];
      const iCav = incaFix.view.units.find((u) => u.id === iCavId)!;
      expect(iCav.upgrade_cost).toBeNull();
      expect(iCav.upgrade_supply_blocker).toContain('Machines');
      const disbandIncaTank: Order[] = [{ type: 'DisbandUnit', unit: iTankId }];
      expect(incaFix.wasm.validate(0, [...disbandIncaTank, { type: 'UpgradeUnit', unit: iCavId }])).toEqual([]);
      const iBal = pendingSpend(incaFix.view, disbandIncaTank, []).available({ type: 'UpgradeUnit', unit: iCavId });
      expect(upgradeCheck(iCav, incaFix.view, iBal.gold, iBal.supply, iBal.machines, iBal.steel, iBal.munitions, iBal.microchips)).toMatchObject({
        to: 'AutonomousArmour',
        cost: 0,
        blocker: null,
      });
      useGame.setState({
        client: incaFix.wasm,
        views: [incaFix.view],
        humans: [0],
        seat: 0,
        orders: [disbandIncaTank],
        errors: [[]],
        selection: { kind: 'unit', id: iCavId },
        error: null,
      });
      upgradeSelected();
      expect(useGame.getState().orders[0]).toEqual([...disbandIncaTank, { type: 'UpgradeUnit', unit: iCavId }]);
      expect(useGame.getState().error).toBeNull();
    } finally {
      useGame.setState(prevGame, true);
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

  it('tracks queued production builds in pendingSupply, pendingSpend, and liveResourceBlocker (#3347)', () => {
    const { client } = fixture();
    const view = client.view(0);
    const niter = view.supply!.find((entry) => entry.resource === 'Niter')!;
    niter.revealed = true;
    niter.supplied = { total: 2, parts: [['Niter near City 1', 2]] };
    niter.used = { total: 0, parts: [] };
    niter.held = [];
    niter.spare = 2;
    const musket: ProductionItem = { kind: 'Unit', unit: 'Musketman' };
    const arquebus: ProductionItem = { kind: 'Unit', unit: 'Arquebusier' };
    const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
    const c1 = view.cities.find((c) => c.id === 1)!;
    const c2 = view.cities.find((c) => c.id === 2)!;
    const c1Musket = c1.detail!.options.find((o) => sameItem(o.item, musket))!;
    const c1Arquebus = c1.detail!.options.find((o) => sameItem(o.item, arquebus))!;
    const c2Musket = c2.detail!.options.find((o) => sameItem(o.item, musket))!;
    c1Musket.resource_blocker = null;
    c1Arquebus.resource_blocker = null;
    c2Musket.resource_blocker = null;

    // Commit both spare Niter via a city build in City 1 + a BuyItem in City 1.
    const orders: Order[] = [
      { type: 'SetProductionQueue', city: 1, queue: [musket] },
      { type: 'BuyItem', city: 1, item: musket },
    ];
    const pending = pendingSupply(view, orders, []);
    expect(pending.effectiveSupply(niter).spare).toBe(0);
    expect(pendingSpend(view, orders, []).supply.get('Niter')).toBe(2);
    // City 2 sees no Niter left to spare; City 1 can still switch its own build to Arquebusier (reusing its own 1 Niter).
    expect(liveResourceBlocker(view, c2, c2Musket, pending)).toBe('No Niter to spare after your queued orders.');
    expect(liveResourceBlocker(view, c1, c1Arquebus, pending)).toBeNull();

    // Freeing a start-of-turn held build in City 1 unblocks City 2, while preserving idle-prerequisite blockers.
    niter.spare = 0;
    c1.detail!.producing = musket;
    c2Musket.resource_blocker = 'No Niter to spare.';
    const freed = pendingSupply(view, [{ type: 'SetProductionQueue', city: 1, queue: [granary] }], []);
    expect(freed.effectiveSupply(niter).spare).toBe(1);
    expect(liveResourceBlocker(view, c2, c2Musket, freed)).toBeNull();
    const idlePrereq = { ...c2Musket, resource_blocker: "This city's Forge is idle (no Iron). A Factory needs a working Forge" };
    expect(liveResourceBlocker(view, c2, idlePrereq, freed)).toBe(idlePrereq.resource_blocker);
  });

  it('blocks a second remote city purchase when the last strategic resource is already committed, while keeping cancellation and active-building buys open (#3347)', () => {
    const { client, s } = fixture();
    s.cities[0]!.buildings.push('Workshop');
    const view = client.view(0);
    view.economy.gold = 2000;
    const niter = view.supply!.find((entry) => entry.resource === 'Niter')!;
    niter.revealed = true;
    niter.supplied = { total: 1, parts: [['Niter near City 1', 1]] };
    niter.used = { total: 0, parts: [] };
    niter.held = [];
    niter.spare = 1;
    const musket: ProductionItem = { kind: 'Unit', unit: 'Musketman' };
    const c1 = view.cities.find((c) => c.id === 1)!;
    const c2 = view.cities.find((c) => c.id === 2)!;
    const c1Musket = c1.detail!.options.find((o) => sameItem(o.item, musket))!;
    const c2Musket = c2.detail!.options.find((o) => sameItem(o.item, musket))!;
    c1Musket.buy_blocker = null;
    c1Musket.buy_block = undefined;
    c1Musket.resource_blocker = null;
    c2Musket.buy_blocker = null;
    c2Musket.buy_block = undefined;
    c2Musket.resource_blocker = null;

    const buyC1: Order[] = [{ type: 'BuyItem', city: 1, item: musket }];
    // Before buying in City 1, City 2 can buy Musketman.
    expect(purchasePreviews(remote(), c2, view, [], []).options.get(itemKey(musket))?.reason).toBeNull();
    // After queueing BuyItem in City 1, City 2's Buy is blocked, while City 1's selected Buy stays cancellable.
    expect(purchasePreviews(remote(), c2, view, buyC1, []).options.get(itemKey(musket))?.reason).toBe('No Niter to spare after your queued orders.');
    expect(purchasePreviews(remote(), c1, view, buyC1, []).options.get(itemKey(musket))).toMatchObject({ selected: true, reason: null });
    // Cancelling City 1's Buy restores City 2's Buy.
    expect(purchasePreviews(remote(), c2, view, [], []).options.get(itemKey(musket))?.reason).toBeNull();

    // Active-building exception: buying a Forge that City 1 is already queued to build does not self-block.
    const iron = view.supply!.find((entry) => entry.resource === 'Iron')!;
    iron.revealed = true;
    iron.supplied = { total: 1, parts: [['Iron near City 1', 1]] };
    iron.used = { total: 0, parts: [] };
    iron.held = [];
    iron.spare = 1;
    const forge: ProductionItem = { kind: 'Building', building: 'Forge' };
    const c1Forge = c1.detail!.options.find((o) => sameItem(o.item, forge))!;
    c1Forge.buy_blocker = null;
    c1Forge.buy_block = undefined;
    c1Forge.resource_blocker = null;
    const buildForge: Order[] = [{ type: 'SetProductionQueue', city: 1, queue: [forge] }];
    expect(purchasePreviews(remote(), c1, view, buildForge, []).options.get(itemKey(forge))?.reason).toBeNull();
  });
});
