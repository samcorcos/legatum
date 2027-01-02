import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { renderToStaticMarkup } from 'react-dom/server';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import type { GameClient } from '../client';
import { itemKey, itemName, sameItem, TECHS, treeTechs } from '../data';
import { fromOffset, hexEq, neighbors } from '../hex';
import { FixtureClient, beginWonder, blankMap } from '../test/fixtureEngine';
import { idxOf } from '../test/fixtureEngine';
import { connectForTrade, createState, makeStandardSetup, meetAll, spawnUnit } from '../test/fixtureEngine';
import type { MCity, MState } from '../test/fixtureState';
import { RemoteClient } from '../remote';
import { coreFixture } from '../test/coreFixture';
import { FakeSocket } from '../test/fakeSocket';
import type { BuildingKind, CityView, Event, Hex, Order, OrderError, PlayerView, ProductionItem, SupplyKind, UnitKind } from '../types';
import { cancelSelected, upgradeSelected } from '../commands';
import { setUnitOrder } from '../orders';
import { useGame } from '../store';
import { WasmClient } from '../wasmClient';
import { SMALL_COST, freeStock, materialShortage, shortAmount, shortKind } from '../stockpile';
import { freeNow, setHandOrder, withoutHandOrder } from '../market';
import { itemCosts } from '../resources';
import { stockRow } from '../test/stockFixture';
import { cityProductionWarning, saleStopsBuilds, waitingBuild } from './forecastWarnings';
import { cityAdvised, cityNow, liveResourceBlocker, pendingSpend, purchasePreviews, tilePurchasePreview } from './productionPurchases';
import { cityRows, DEFAULT_CITY_SORT } from '../citiesOverview';
import { sectionGroups } from '../empireCities';
import { pendingDecisions } from '../turnFlow';
import { whereToBuild } from '../whereToBuild';
import { strategyTip, type TipLog } from './advisorTips';
import { advisorSuggestion, type AdvisorContext } from './advisorModel';
import { DISCOVERY_IDS, discoverySuggestion, type DiscoveryId } from './advisorDiscovery';
import { QUESTIONS } from './ask/questions';
import { cityPlansFor } from '../map/orderMarks';
import { stockpileChips } from './SupplyChips';
import { siegeBlocker, upgradeCheck, upgradeStepBreakdown } from './UnitImprovements';

const SELL_IRON: Order = { type: 'MarketSell', kind: 'Iron', amount: 10 }, ACCEPT: Order = { type: 'RespondToProposal', proposal: 2, accept: true };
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
  blankMap(initial, 'Grassland');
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

/** `fixture` with one free tile beside the city, so a bought unit has room. */
function roomyFixture() {
  const f = fixture();
  f.s.terrain[idxOf(f.s, neighbors(f.city.pos)[0])] = 'Grassland';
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
    view.stock_plan = null; // The rows are this test's own.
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
    const { client, disband } = roomyFixture();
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

  it('a works starts, and is bought, only with all of its cost', () => {
    const { client } = fixture();
    const view = client.view(0);
    view.economy.gold = 5000;
    view.rule_experiments = { ...view.rule_experiments, industry: true };
    const works: ProductionItem = { kind: 'Building', building: 'MunitionsWorks' };
    const start = (city: number): Order => ({ type: 'SetProductionQueue', city, queue: [works] });
    const buy = (city: number): Order => ({ type: 'BuyItem', city, item: works });
    const builds = (city: number, ...orders: Order[]) => pendingSpend(view, orders).effectiveProducing.get(city);
    const buys = (...orders: Order[]) => pendingSpend(view, orders).entries.length;
    view.stockpiles = [stockRow('Niter', 39, { income: 1 }), stockRow('Iron', 40)];
    expect(builds(1, start(1))).not.toEqual(works);
    expect(buys(buy(1))).toBe(0);
    view.stockpiles = [stockRow('Niter', 40), stockRow('Iron', 40)];
    expect(builds(1, start(1))).toEqual(works);
    expect(buys(buy(1))).toBe(1);
    // Enough for one, not two.
    expect(builds(1, start(2), start(1))).not.toEqual(works);
    expect(buys(buy(2), buy(1))).toBe(1);
  });

  it('a purchase this turn can take what a new works costs', () => {
    const { client } = fixture();
    const view = client.view(0);
    view.economy.gold = 5000;
    view.rule_experiments = { ...view.rule_experiments, industry: true };
    view.stockpiles = [stockRow('Machines', 40), stockRow('Silicon', 50), stockRow('Oil', 10)];
    const city = view.cities.find((c) => c.id === 1)!;
    const fab = { ...city.detail!.options[0]!, item: { kind: 'Building', building: 'ChipFab' } as ProductionItem, supply_need: null, supply_needs: undefined, resource_blocker: null };
    const buyTank: Order[] = [{ type: 'BuyItem', city: 2, item: { kind: 'Unit', unit: 'Tank' } }];
    expect(liveResourceBlocker(view, city, fab, pendingSpend(view, []))).toBeNull();
    expect(liveResourceBlocker(view, city, fab, pendingSpend(view, buyTank))).toMatch(/^Needs 30 Machines: you have 10/);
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
  it('keeps the no-room refusal when the unit on the tile is disbanding: it stays until after combat', () => {
    const { client, disband, buy } = fixture();
    const view = client.view(0);
    for (const orders of [[disband, buy], [buy, disband]]) {
      expect(client.validate(0, orders)).toEqual([{ index: orders.indexOf(buy), message: spawnBlocker }]);
      expect(previews(remote(), view, orders).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
      expect(previews(client, view, orders).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
    }
    expect(previews(remote(), view, [disband]).get(itemKey(spearman))?.reason).toBe(spawnBlocker);
  });

  it('still requires gold, including for a selected purchase with no cached errors', () => {
    const { client, s, disband, buy } = roomyFixture();
    s.players[0].gold = 0;
    expect(client.validate(0, [disband, buy])).toEqual([{ index: 1, message: expect.stringContaining('Not enough Gold:') }]);
    for (const orders of [[disband], [disband, buy]]) {
      expect(previews(remote(), client.view(0), orders).get(itemKey(spearman))?.reason).toMatch(/^Costs \d+ Gold\. You have \d+\.$/);
    }
  });

  it('retains population, resistance and already-purchased restrictions', () => {
    const { client, city, s, disband } = roomyFixture();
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
    const { client, s, disband } = roomyFixture();
    s.players[0].techs = [];
    const pikeman: ProductionItem = { kind: 'Unit', unit: 'Pikeman' };
    expect(previews(remote(), client.view(0), [disband]).has(itemKey(pikeman))).toBe(false);
    expect(client.validate(0, [disband, { type: 'BuyItem', city: 1, item: pikeman }])).toHaveLength(1);
    s.players[0].techs = [...TECHS];
  });

  it('does not make Great Works purchasable', () => {
    const { client, s, city, disband } = roomyFixture();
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
    const { client, disband, buy } = roomyFixture();
    const orders = [disband, buy];
    const options = previews(remote(), client.view(0), orders);
    expect(options.get(itemKey(spearman))?.reason).toBeNull();
    expect(options.get(itemKey(settler))?.reason).toBe('One purchase per city per turn; cancel the current purchase first.');
    expect(client.validate(0, [...orders, { type: 'BuyItem', city: 1, item: settler }])).toHaveLength(1);
  });

  it('preserves every unrelated snapshot blocker and selected server error', () => {
    const { client, disband, buy } = roomyFixture();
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
    const { client, disband, buy } = roomyFixture();
    const view = client.view(0);
    expect(previews(client, view, [disband, buy], [{ index: 1, message: 'stale' }]).get(itemKey(spearman))?.reason).toBeNull();
  });

  it('does not send orders, query remote validation, or mutate the asynchronous validation cache during previews', () => {
    const { client, disband, buy } = roomyFixture();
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

  it.each(['Spearman', 'Settler'] as UnitKind[])('refuses a %s purchase onto the tile of a disbanding one, in either order', (kind) => {
    for (const disbandFirst of [true, false]) {
      const { client, s, unit, disband } = fixture();
      unit.kind = kind;
      const core = makeCore();
      core.load(coreFixture(s));
      const item: ProductionItem = { kind: 'Unit', unit: kind };
      const buy: Order = { type: 'BuyItem', city: 1, item };
      const orders = disbandFirst ? [disband, buy] : [buy, disband];
      for (const engine of [core, client]) {
        expect(engine.validate(0, orders)).toEqual([{ index: orders.indexOf(buy), message: spawnBlocker }]);
        expect(previews(engine, engine.view(0), orders).get(itemKey(item))?.reason).toBe(spawnBlocker);
        const { events } = engine.endTurn({ 0: orders });
        expect(events.some((e) => e.type === 'ItemBought')).toBe(false);
        expect(events).toContainEqual(expect.objectContaining({ type: 'UnitDisbanded', unit: unit.id }));
      }
    }
  });

  /** Two cities, no units and nothing in reach but what `stock` holds, so every shortage is about the stockpile. */
  const world = (stock: Partial<Record<SupplyKind, number>>, { industry = false, buildings = [[], []], producing = [null, null], queues = [[], []], units = [], rivals = false }: {
    /** Everyone on a team of their own. */ rivals?: boolean; industry?: boolean; buildings?: BuildingKind[][]; producing?: (ProductionItem | null)[]; queues?: ProductionItem[][]; units?: { kind: UnitKind; pos: Hex }[];
  } = {}) => {
    const setup = makeStandardSetup('700001', 'Athens', 'India', 'P0', 'P1');
    setup.width = setup.height = 20;
    setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
    if (rivals) Object.assign(setup, { players: setup.players.map((p, team) => ({ ...p, team })), deals: true });
    if (industry) setup.rule_experiments = { ...setup.rule_experiments, industry: true };
    const s = createState(setup);
    s.units = [];
    s.nextUnitId = 0;
    blankMap(s, 'Grassland');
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
    if (rivals) s.cities.push(...[1, 2].map((owner): MCity => ({ ...s.cities[0]!, id: owner + 2, owner, founder: owner, name: `City ${owner + 2}`, pos: fromOffset(owner * 9 - 5, 10), producing: null, productionQueue: [], buildings: [], grownTiles: [], isCapital: true })));
    s.nextCityId = s.cities.length + 1;
    for (const c of s.cities) for (const h of [c.pos, ...neighbors(c.pos)]) {
      s.owner[idxOf(s, h)] = c.owner;
      s.tileCity[idxOf(s, h)] = c.id;
    }
    if (rivals) connectForTrade(s);
    const ids = units.map((u) => spawnUnit(s, 0, u.kind, u.pos, false).id);
    return { s, ids };
  };
  /** The projected queue agrees with the core: it buys `item` in city 2 exactly when the app says it can. */
  const agree = (core: WasmClient, orders: Order[], item: ProductionItem, kind: SupplyKind, free: number, producing: ProductionItem | null, cost = SMALL_COST) => {
    const view = core.view(0), pending = pendingSpend(view, orders, []);
    expect(pending.effectiveProducing.get(1) ?? null).toEqual(producing);
    expect(freeStock(pending.stock.find((r) => r.kind === kind)!)).toBe(free);
    const city = view.cities.find((c) => c.id === 2)!;
    const can = free >= cost;
    expect(core.validate(0, orders)).toEqual([]);
    expect(core.validate(0, [...orders, { type: 'BuyItem', city: 2, item }]).map((e) => e.index)).toEqual(can ? [] : [orders.length]);
    for (const client of [core, remote()]) {
      const reason = purchasePreviews(client, city, view, orders, []).options.get(itemKey(item))?.reason;
      if (can) expect(reason).toBeNull(); else expect(reason).toContain(`Needs ${cost} ${kind}`);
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

  it('a disband makes no room this turn for the unit waiting in the queue', () => {
    const centre = fromOffset(4, 4), spots = [centre, ...neighbors(centre)];
    const core = makeCore(), { s, ids } = world({ Iron: 10 }, { units: spots.map((pos) => ({ kind: 'Spearman', pos })) });
    core.load(coreFixture(s));
    const orders: Order[] = [{ type: 'SetProductionQueue', city: 1, queue: [building('Workshop'), pikeman] }, { type: 'BuyItem', city: 1, item: building('Workshop') }];
    agree(core, orders, pikeman, 'Iron', 10, null);
    agree(core, [{ type: 'DisbandUnit', unit: ids.at(-1)! }, ...orders], pikeman, 'Iron', 10, null);
  });

  it('a Factory bought this turn lets the Tank queued behind it start', () => {
    const core = makeCore();
    core.load(coreFixture(world({ Machines: 30, Oil: 10, Steel: 50, Coal: 50 }, { industry: true, buildings: [['Workshop', 'Forge'], ['Workshop', 'Forge', 'Factory']] }).s));
    const tank: ProductionItem = { kind: 'Unit', unit: 'Tank' };
    const queue: Order = { type: 'SetProductionQueue', city: 1, queue: [building('Factory'), tank] };
    agree(core, [queue], tank, 'Machines', 30, building('Factory'), 30);
    agree(core, [queue, { type: 'BuyItem', city: 1, item: building('Factory') }], tank, 'Machines', 0, tank, 30);
  });

  it('refuses new works in the core’s words', () => {
    const refusal = (Steel: number) => {
      const core = makeCore();
      core.load(coreFixture(world({ Steel, Coal: 50 }, { industry: true, buildings: [['Workshop', 'Forge'], ['Workshop']] }).s));
      const view = core.view(0), option = view.cities.find((c) => c.id === 1)!.detail!.options.find((o) => sameItem(o.item, building('Factory')))!;
      return [option.resource_blocker ?? null, materialShortage(view.stockpiles!, itemCosts(view, option.item))];
    };
    const [core, app] = refusal(49);
    expect(core).toMatch(/^Needs 50 Steel: you have 49/);
    expect(app).toBe(core);
    expect(refusal(50)).toEqual([null, null]);
  });

  it.each([false, true])('every build costs the materials the core charges (Industry %s)', (industry) => {
    const core = makeCore();
    core.load(coreFixture(world({}, { industry, buildings: [['Workshop', 'Forge', 'Factory', 'Granary', 'Mill', 'Library'], ['Workshop']] }).s));
    const view = core.view(0);
    const options = view.cities.flatMap((c) => c.detail!.options);
    expect(options.filter((o) => o.supply_needs?.length || o.supply_need).length).toBeGreaterThan(3);
    for (const o of options) expect([itemKey(o.item), itemCosts(view, o.item)]).toEqual([itemKey(o.item), o.supply_needs ?? (o.supply_need ? [o.supply_need] : [])]);
    // The app words a shortage exactly as the core does.
    for (const o of options.filter((x) => /^Needs \d+ /.test(x.resource_blocker ?? ''))) {
      expect(materialShortage(view.stockpiles!, itemCosts(view, o.item))).toBe(o.resource_blocker);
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

  it('material a city frees covers a sale first, so an upgrade or Siege the core accepts is offered (#4798)', () => {
    const { s, ids } = world({ Munitions: 20 }, { industry: true, producing: [musketman, null], units: [{ kind: 'Pikeman', pos: fromOffset(4, 5) }] });
    const core = makeCore();
    core.load(coreFixture(s));
    const view = core.view(0), unit = view.units.find((u) => u.id === ids[0])!, upgrade = { type: 'UpgradeUnit' as const, unit: unit.id };
    const sale: Order = { type: 'MarketSell', kind: 'Munitions', amount: 10 }, freed: Order = { type: 'SetProduction', city: 1, item: building('Granary') };
    const free = (orders: Order[], index?: number) => freeStock(pendingSpend(view, orders).available(upgrade, index).stock.find((r) => r.kind === 'Munitions')!);
    expect(free([])).toBe(10);
    // Without the city's order the sale needs the last 10.
    expect(free([sale])).toBe(0);
    expect(core.validate(0, [freed, sale, upgrade])).toEqual([]);
    expect(free([freed, sale])).toBe(10);
    expect(free([freed, sale, upgrade], 2)).toBe(10);
    expect(upgradeCheck(unit, view, 20000, pendingSpend(view, [freed, sale]).available(upgrade).stock)?.blocker).toBeNull();
    core.endTurn({ 0: [freed, sale, upgrade] });
    expect(core.view(0).units.find((u) => u.id === unit.id)!.kind).not.toBe('Pikeman');
    expect(core.view(0).stockpiles!.find((r) => r.kind === 'Munitions')!.held).toBe(0);
  });

  it('U upgrades a unit when a city frees the material that a sale takes (#4798)', () => {
    const { s, ids } = world({ Munitions: 20 }, { industry: true, producing: [musketman, null], units: [{ kind: 'Pikeman', pos: fromOffset(4, 5) }] });
    const core = makeCore();
    core.load(coreFixture(s));
    const earlier: Order[] = [{ type: 'SetProduction', city: 1, item: building('Granary') }, { type: 'MarketSell', kind: 'Munitions', amount: 10 }], saved = useGame.getState();
    try {
      useGame.setState({ client: core, views: [core.view(0)], humans: [0], seat: 0, orders: [earlier], errors: [[]], selection: { kind: 'unit', id: ids[0]! }, error: null });
      upgradeSelected();
      expect(useGame.getState().error).toBeNull();
      expect(useGame.getState().orders[0]).toEqual([...earlier, { type: 'UpgradeUnit', unit: ids[0] }]);
    } finally { useGame.setState(saved, true); }
  });

  it('only an upgrade leaves promised Gold alone: a city purchase may still spend it, as in the core (#4798)', () => {
    const { client } = fixture();
    const view = client.view(0), gift: Order = { type: 'GiveGold', to: 1, amount: 400 };
    const spend = pendingSpend(view, [gift]);
    expect(spend.gold).toBe(1000);
    expect(spend.available({ type: 'BuyItem', city: 1, item: spearman }).gold).toBe(1000);
    expect(spend.available({ type: 'UpgradeUnit', unit: 1 })).toMatchObject({ gold: 600, kept: 400 });
    expect(pendingSpend(view, [gift], [{ index: 0, message: 'No.' }]).available({ type: 'UpgradeUnit', unit: 1 }).gold).toBe(1000);
  });

  it('takes the upgrade the engine would pick, and refuses it when a sale needs its material (#4798)', () => {
    const { s, ids } = world({ Microchips: 30, Machines: 30, Oil: 20 }, { industry: true, units: [{ kind: 'Cavalry', pos: fromOffset(4, 5) }] });
    const core = makeCore();
    core.load(coreFixture(s));
    const view = core.view(0), unit = view.units.find((u) => u.id === ids[0])!, upgrade: Order = { type: 'UpgradeUnit', unit: unit.id }, sale: Order = { type: 'MarketSell', kind: 'Microchips', amount: 30 };
    const check = (orders: Order[]) => { const left = pendingSpend(view, orders).available({ type: 'UpgradeUnit', unit: unit.id }); return upgradeCheck(unit, view, left.gold, left.stock)!; };
    expect(core.validate(0, [sale])).toEqual([]);
    expect(core.validate(0, [sale, upgrade]).map((e) => e.index)).toEqual([0]);
    expect(check([])).toMatchObject({ to: 'AutonomousArmour', blocker: null });
    expect(check([sale])).toMatchObject({ to: 'AutonomousArmour', blocker: expect.stringMatching(/^Needs 30 Microchips: you have 0 left after your queued orders\./) });
  });

  it('an older open offer counts only when this turn sells or offers the same material (#4798)', () => {
    const { s, ids } = world({ Munitions: 20 }, { industry: true, units: [{ kind: 'Pikeman', pos: fromOffset(4, 5) }] });
    s.diplomacy.relations.forEach((r) => { r.state = 'Peace'; });
    s.diplomacy.proposals = [{ id: 1, from: 0, to: 1, proposer: 0, kind: 'Trade', created_turn: s.turn, respond_by: s.turn + 2, relation_version: 0, resources: [{ resource: 'Munitions', amount: 10 }] }];
    const core = makeCore();
    core.load(coreFixture(s));
    const view = core.view(0), upgrade = { type: 'UpgradeUnit' as const, unit: ids[0]! }, sale: Order = { type: 'MarketSell', kind: 'Munitions', amount: 10 };
    const free = (orders: Order[]) => freeStock(pendingSpend(view, orders).available(upgrade).stock.find((r) => r.kind === 'Munitions')!);
    expect(core.validate(0, [sale])).toEqual([]);
    expect(core.validate(0, [sale, upgrade]).map((e) => e.index)).toEqual([0]);
    const gift: Order = { type: 'ProposeTreaty', to: 2, kind: 'Trade', resources: [{ resource: 'Munitions', amount: 10 }] }, other: Order = { type: 'MarketSell', kind: 'Steel', amount: 10 };
    expect([free([sale]), free([gift]), free([other]), free([])]).toEqual([0, 0, 20, 20]);
    expect(core.validate(0, [upgrade])).toEqual([]);
  });

  it('Steel that removing Siege gives back can make the upgrade a newer unit, unless it is for sale (#4798)', () => {
    for (const held of [0, 10]) {
      const { s, ids } = world({ Steel: held }, { industry: true, units: [{ kind: 'Archer', pos: fromOffset(4, 5) }, { kind: 'Spearman', pos: fromOffset(4, 3) }] });
      s.units.find((u) => u.id === ids[1])!.siege = true;
      const core = makeCore();
      core.load(coreFixture(s));
      const view = core.view(0), archer = view.units.find((u) => u.id === ids[0])!, upgrade: Order = { type: 'UpgradeUnit', unit: archer.id };
      const remove: Order = { type: 'RemoveSiege', unit: ids[1]! }, sale: Order = { type: 'MarketSell', kind: 'Steel', amount: held + 10 };
      const check = (orders: Order[], index?: number) => { const left = pendingSpend(view, orders).available(upgrade, index); return upgradeCheck(archer, view, left.gold, left.stock)!; };
      const offer = check([remove]);
      expect([check([]).to, offer.to, offer.blocker]).toEqual([held ? 'Crossbowman' : 'CompositeArcher', 'Crossbowman', null]);
      // With the Steel for sale the engine would still make the Crossbowman and then refuse the sale.
      expect(core.validate(0, [remove, sale])).toEqual([]);
      expect(core.validate(0, [remove, sale, upgrade]).map((e) => e.index)).toEqual([1]);
      expect(check([remove, sale])).toMatchObject({ to: 'Crossbowman', blocker: expect.stringContaining('you have 0 left after your queued orders') });
      // Removed after the upgrade, the Steel comes too late for it.
      expect(check([upgrade, remove], 0).to).toBe(check([]).to);
      // The quoted price and the top bar's forecast are what the engine takes.
      const forecast = pendingSpend(view, [remove, upgrade]);
      expect(view.economy.gold - forecast.gold).toBe(offer.cost);
      const { events } = core.endTurn({ 0: [remove, upgrade] });
      expect(events.find((e) => e.type === 'UnitUpgraded')).toMatchObject({ to: 'Crossbowman', gold: offer.cost });
    }
  });

  it.each<[string, { iron: number; orders?: Order[]; deal?: number; peace?: number; building?: boolean }, string]>([
    ['a sale by hand', { iron: 10, orders: [SELL_IRON] }, '+6\u00a0a\u00a0turn, ready in 2 turns.'],
    ['a deal you accept', { iron: 10, deal: 10, orders: [ACCEPT] }, '+6\u00a0a\u00a0turn, ready in 2 turns.'],
    ['a sale and a deal', { iron: 20, deal: 10, orders: [SELL_IRON, ACCEPT] }, '+6\u00a0a\u00a0turn, ready in 2 turns.'],
    ['a signed Peace that takes 4 a turn', { iron: 2, peace: 4 }, '+2\u00a0a\u00a0turn, ready in 4 turns.'],
    ['a signed Peace and a sale', { iron: 12, peace: 4, orders: [SELL_IRON] }, '+2\u00a0a\u00a0turn, ready in 4 turns.'],
    ['a signed Peace, a sale and a deal', { iron: 22, peace: 4, deal: 10, orders: [SELL_IRON, ACCEPT] }, '+2\u00a0a\u00a0turn, ready in 4 turns.'],
    ['a sale of the last Iron, already too little', { iron: 4, orders: [{ type: 'MarketSell', kind: 'Iron', amount: 4 }] }, '+6\u00a0a\u00a0turn, ready in 2 turns.'],
    ['a build given up, which frees its Iron after the unit orders', { iron: 10, building: true, orders: [{ type: 'SetProduction', city: 2, item: { kind: 'Building', building: 'Granary' } }] }, 'Ready in 1 turn.'],
    ['the same and a sale', { iron: 10, building: true, orders: [{ type: 'SetProduction', city: 2, item: { kind: 'Building', building: 'Granary' } }, SELL_IRON] }, '+6\u00a0a\u00a0turn, ready in 2 turns.'],
  ])('the wait for an upgrade or Siege takes each promise off once, and is what the next turns bring: %s', (_, { iron, orders = [], deal, peace, building: busy }, wait) => {
    const { s, ids } = world({ Iron: iron }, { rivals: true, producing: [null, busy ? pikeman : null], units: [{ kind: 'Spearman', pos: fromOffset(4, 4) }] });
    for (const h of neighbors(fromOffset(4, 4))) {
      const i = idxOf(s, h);
      s.resource![i] = 'Iron';
      s.improved![i] = 1;
      (s.land ??= [])[i] = { ...s.land![i], terrain_improvement: 'Mine' };
    }
    meetAll(s);
    s.diplomacy.relations.forEach((r) => Object.assign(r, { state: 'Peace' }));
    if (deal) s.diplomacy.proposals = [{ id: 2, from: 1, to: 0, proposer: 1, kind: 'Trade', created_turn: s.turn, respond_by: s.turn + 2, relation_version: 0, resources: [{ resource: 'Iron', amount: -deal }] }];
    if (peace) Object.assign(s.diplomacy, { concessions: [{ proposal: 1, signed_turn: s.turn - 1, payer: 0, recipient: 2, resource: { resource: 'Iron', amount: peace }, returned: [2] }] });
    s.diplomacy.next_proposal_id = 3;
    const core = makeCore();
    core.load(coreFixture(s));
    const view = core.view(0), unit = view.units.find((u) => u.id === ids[0])!;
    expect(core.validate(0, orders)).toEqual([]);
    const rows = (['UpgradeUnit', 'UpgradeSiege'] as const).map((type) => pendingSpend(view, orders).available({ type, unit: unit.id }));
    const ahead = rows.map(({ stock }) => { const r = stock.find((x) => x.kind === 'Iron')!; return [1, 2, 3, 4, 5].map((turn) => freeStock(r) + r.coming[turn - 1]!); });
    expect(upgradeCheck(unit, view, rows[0]!.gold, rows[0]!.stock)!.blocker).toContain(wait);
    expect(siegeBlocker(unit, view, rows[1]!.gold, rows[1]!.stock)).toContain(wait);
    const real = [1, 2, 3, 4, 5].map((turn) => { core.endTurn({ 0: turn === 1 ? orders : [] }); return freeStock(core.view(0).stockpiles!.find((r) => r.kind === 'Iron')!); });
    expect(ahead).toEqual([real, real]);
    // The card's turns are the first at which the engine has the 10.
    expect(Number(/ready in (\d)/i.exec(wait)![1])).toBe(1 + real.findIndex((n) => n >= SMALL_COST));
  });

  it('Siege taken off one unit pays for Siege on another, and only after it is off (#4798)', () => {
    const { s, ids } = world({}, { units: [{ kind: 'Spearman', pos: fromOffset(4, 5) }, { kind: 'Spearman', pos: fromOffset(4, 3) }] });
    s.units.find((u) => u.id === ids[0])!.siege = true;
    const core = makeCore();
    core.load(coreFixture(s));
    const view = core.view(0), unit = view.units.find((u) => u.id === ids[1])!, remove: Order = { type: 'RemoveSiege', unit: ids[0]! }, equip = { type: 'UpgradeSiege' as const, unit: unit.id };
    const why = (orders: Order[], index?: number) => { const left = pendingSpend(view, orders).available(equip, index); return siegeBlocker(unit, view, left.gold, left.stock); };
    expect(why([])).toBe(unit.siege_offer!.blocker);
    expect(why([])).toContain('needs 10 Iron: you have 0');
    expect(why([remove])).toBeNull();
    expect(why([remove, equip], 1)).toBeNull();
    // Ordered too early it fails, and the card offers it again: a new order goes to the end of the list, after the Siege is off.
    expect(why([equip, remove], 0)).toBeNull();
    expect(setUnitOrder([equip, remove], equip)).toEqual([remove, equip]);
    // A refusal that isn't about a material stands.
    const away = { ...unit, siege_offer: { ...unit.siege_offer!, blocker: 'Siege is equipped only in your own territory' } };
    expect(siegeBlocker(away, view, 0, pendingSpend(view, [remove]).available(equip).stock)).toBe(away.siege_offer.blocker);
    expect(core.validate(0, [remove, equip])).toEqual([]);
    expect(core.validate(0, [equip, remove]).map((e) => e.index)).toEqual([0]);
    core.endTurn({ 0: [remove, equip] });
    expect(ids.map((id) => !!core.view(0).units.find((u) => u.id === id)!.siege)).toEqual([false, true]);
  });

  it('the newer unit an upgrade stops short of is told with what this turn’s orders leave (#4798)', () => {
    const { s, ids } = world({ Microchips: 20, Machines: 30, Oil: 20 }, { industry: true, units: [{ kind: 'Cavalry', pos: fromOffset(4, 5) }] });
    const core = makeCore();
    core.load(coreFixture(s));
    const view = core.view(0), unit = view.units.find((u) => u.id === ids[0])!, sale: Order = { type: 'MarketSell', kind: 'Microchips', amount: 20 };
    const held = (orders: Order[]) => { const left = pendingSpend(view, orders).available({ type: 'UpgradeUnit', unit: unit.id }); return upgradeCheck(unit, view, left.gold, left.stock)!.heldBack; };
    expect(held([])).toMatchObject({ to: 'AutonomousArmour', reason: unit.upgrade_held_back!.reason });
    expect(held([])!.reason).toContain('Needs 30 Microchips: you have 20');
    expect(held([sale])).toMatchObject({ to: 'AutonomousArmour', reason: expect.stringContaining('Needs 30 Microchips: you have 0 left after your queued orders.') });
  });

  it('over many mixes of orders, offers an upgrade or Siege exactly when the engine carries it out and no promise breaks (#4798)', () => {
    let seed = Number(process.env.SEED ?? 4798);
    const roll = (n: number) => { seed = (Math.imul(seed, 1103515245) + 12345) >>> 0; return (seed >>> 8) % n; };
    const pick = <T,>(list: readonly T[]): T => list[roll(list.length)]!;
    const kinds = ['Steel', 'Munitions', 'Machines', 'Microchips', 'Oil'] as const, seen = { offered: 0, refused: 0, kinds: new Set<string>() }, wrong: string[] = [];
    for (let mix = 0; mix < 60; mix++) {
      const builds = [null, pikeman, musketman];
      const { s, ids } = world(Object.fromEntries(kinds.map((k) => [k, pick(k === 'Steel' ? [0, 0, 10, 30] : [0, 10, 20, 30, 40])])), { industry: true, rivals: true, producing: [pick(builds), pick(builds)],
        units: [{ kind: pick(['Cavalry', 'Pikeman', 'Archer', 'Archer'] as const), pos: fromOffset(4, 5) }, { kind: pick(['Pikeman', 'Cavalry'] as const), pos: fromOffset(4, 3) }, { kind: 'Spearman', pos: fromOffset(5, 4) }] });
      s.units.find((u) => u.id === ids[2])!.siege = true;
      for (const p of s.players) p.gold = pick([250, 400, 700, 20000]);
      s.players[1]!.stock = { Steel: 50, Munitions: 50, Machines: 50, Microchips: 50, Oil: 50 };
      const gives = () => ({ ...(roll(2) ? { gold: pick([50, 150, 300]) } : {}), ...(roll(2) ? { resources: [{ resource: pick(kinds), amount: 10 }] } : {}) });
      meetAll(s);
      s.diplomacy.relations.forEach((r) => Object.assign(r, { state: 'Peace' }));
      Object.assign(s.diplomacy.relations.find((r) => r.a === 0 && r.b === 2)!, { state: 'Alliance', effective_turn: 1, security: { id: 1, started_turn: 1, protected_until: 90 } });
      s.diplomacy.next_treaty_id = 2;
      const offer = (id: number, from: number, to: number, terms: ReturnType<typeof gives>, sign: number) => ({ id, from, to, proposer: from, kind: 'Trade' as const, created_turn: s.turn, respond_by: s.turn + 2, relation_version: 0,
        ...(terms.gold ? { gold: sign * terms.gold } : {}), ...(terms.resources ? { resources: terms.resources.map((t) => ({ ...t, amount: sign * t.amount })) } : {}) });
      // An offer of ours from an earlier turn to one empire, and one of theirs that asks us to pay.
      s.diplomacy.proposals = [...(roll(2) ? [offer(1, 0, 2, { resources: [{ resource: pick(kinds), amount: 10 }] }, 1)] : []), offer(2, 1, 0, gives(), -1)];
      s.diplomacy.next_proposal_id = 3;
      const save = coreFixture(s), core = makeCore(), played = makeCore();
      core.load(save);
      const view = core.view(0);
      const draw = (): Order => pick<() => Order>([
        () => ({ type: 'MarketSell', kind: pick(kinds), amount: pick([10, 20, 30]) }), () => ({ type: 'GiveGold', to: 1, amount: pick([50, 200]) }),
        () => ({ type: 'ProposeTreaty', to: 1, kind: 'Trade', ...gives() }), () => ({ type: 'RespondToProposal', proposal: 2, accept: true }),
        () => ({ type: 'BuyItem', city: pick([1, 2]), item: pick([pikeman, musketman]) }), () => ({ type: 'BreakTreaty', with: 2, agreement: 'Security' }),
        () => ({ type: 'SetProduction', city: pick([1, 2]), item: pick([pikeman, musketman, building('Granary')]) }), () => ({ type: 'UpgradeUnit', unit: ids[1]! }),
      ])();
      // Half the queues start by taking Siege off: its Steel comes back before the upgrade.
      let orders: Order[] = roll(2) ? [{ type: 'RemoveSiege', unit: ids[2]! }] : [];
      for (let i = 0; i < 6; i++) {
        const next = [...orders, draw()];
        // One order of a kind for each empire, city and unit, as the app queues them; only lists the engine accepts.
        if (new Set(next.map((o) => `${o.type === 'RespondToProposal' ? 'ProposeTreaty' : o.type}${'city' in o ? o.city : ''}${'kind' in o && o.type === 'MarketSell' ? o.kind : ''}`)).size === next.length && !core.validate(0, next).length) orders = next;
      }
      const accepts = (list: Order[]) => list.some((o) => o.type === 'RespondToProposal');
      /** What the turn leaves us, and the Gold and materials the empire we deal with has then: less if a gift or deal failed. */
      const play = (list: Order[]) => {
        played.load(save);
        const { events } = played.endTurn({ 0: list }), after = played.view(0), them = played.view(1);
        return { after, reasons: events.flatMap((e) => ((e.type === 'OrderFailed' && e.player === 0) || (e.type === 'ProposalInvalidated' && e.proposal.id === 2 && accepts(list)) ? [e.reason] : [])), paid: JSON.stringify([them.economy.gold, them.stockpiles!.map((x) => x.held)]),
          sold: events.reduce((n, e) => (e.type === 'MarketSold' && e.player === 0 ? n + e.gold : n), 0) };
      };
      const income = play([]).after.economy.gold - view.economy.gold, plain = play(orders);
      const promises = orders.find((o) => o.type === 'ProposeTreaty'), owed = promises?.type === 'ProposeTreaty' ? promises : null;
      /** An offer made this turn can still be paid once it is accepted. */
      const covered = (t: ReturnType<typeof play>) => t.after.economy.gold - income - t.sold >= (owed?.gold ?? 0)
        && (owed?.resources ?? []).every((r) => freeStock(t.after.stockpiles!.find((x) => x.kind === r.resource)!) >= r.amount);
      if (plain.reasons.length || !covered(plain)) continue;
      const unit = view.units.find((u) => u.id === ids[0])!;
      for (const order of [{ type: 'UpgradeUnit', unit: unit.id }, { type: 'UpgradeSiege', unit: unit.id }] as const) {
        const left = pendingSpend(view, orders).available(order), check = upgradeCheck(unit, view, left.gold, left.stock);
        if (order.type === 'UpgradeSiege' ? !unit.siege_offer : !check) continue;
        const blocker = order.type === 'UpgradeUnit' ? check!.blocker : siegeBlocker(unit, view, left.gold, left.stock);
        const list = [...orders, order], valid = !core.validate(0, list).length, t = play(list);
        const fine = valid && !t.reasons.length && t.paid === plain.paid && covered(t);
        const became = t.after.units.find((u) => u.id === unit.id)!.kind;
        if (fine !== !blocker || (fine && order.type === 'UpgradeUnit' && became !== check!.to)) wrong.push(JSON.stringify({ mix, app: blocker ?? check?.to, fine, became, errors: core.validate(0, list), failed: t.reasons, covered: covered(t), order: order.type, orders, stock: s.players[0]!.stock, gold: view.economy.gold, builds: s.cities.map((c) => c.producing) }));
        seen[fine ? 'offered' : 'refused']++;
        for (const o of orders) seen.kinds.add(o.type);
      }
    }
    expect(wrong).toEqual([]);
    // The mixes reach both answers and every kind of order.
    expect(seen.offered).toBeGreaterThan(20);
    expect(seen.refused).toBeGreaterThan(20);
    expect([...seen.kinds].sort()).toEqual(['BreakTreaty', 'BuyItem', 'GiveGold', 'MarketSell', 'ProposeTreaty', 'RemoveSiege', 'RespondToProposal', 'SetProduction', 'UpgradeUnit']);
  }, 60_000);

  /** What the interface says about a city's first queued build, in the words of the turn's list, and whether the engine then starts it. */
  const waits = (core: WasmClient, orders: Order[], city = 1) => {
    const view = core.view(0), named = pendingDecisions(view, orders).find((d) => d.kind === 'city' && d.id === city)?.label ?? 'starts';
    expect(core.validate(0, orders)).toEqual([]);
    const marked = stockpileChips(view, orders).filter((c) => c.blocked).map((c) => c.kind);
    // The Empire view and the comparison of cities for a technology's unit say the same.
    const row = sectionGroups(view, orders, pendingDecisions(view, orders), [], DEFAULT_CITY_SORT).flatMap((g) => g.rows).find((x) => x.id === city)!;
    expect(row.need?.text ?? 'starts').toBe(named === 'starts' ? 'starts' : '10 Iron short');
    expect(whereToBuild(view, pikeman, orders).sites.find((x) => x.cityId === city)!.reason).toBe(named === 'starts' ? null : 'Needs 10 Iron');
    core.endTurn({ 0: orders });
    return { named, marked, started: core.view(0).cities.find((c) => c.id === city)!.detail!.production_queue!.length === 0 };
  };

  it('says what the builds that wait take, and which of them a sale stops (#5136)', () => {
    const core = makeCore(), sale = (amount: number) => ({ type: 'MarketSell' as const, kind: 'Iron' as const, amount });
    const at = (iron: number, queues: ProductionItem[][], orders: Order[] = []) => {
      core.load(coreFixture(world({ Iron: iron }, { queues }).s));
      const view = core.view(0), tip = renderToStaticMarkup(stockpileChips(view, orders).find((c) => c.kind === 'Iron')!.tip);
      const started = (list: Order[]) => {
        core.load(coreFixture(world({ Iron: iron }, { queues }).s));
        expect(core.validate(0, list)).toEqual([]);
        core.endTurn({ 0: list });
        return core.view(0).cities.filter((c) => c.owner === 0 && sameItem(c.detail!.producing, pikeman)).map((c) => c.name);
      };
      const take = pendingSpend(view, orders).buildsTake('Iron');
      expect(take).toBe(10 * started(orders).length);
      expect(/Waiting builds will take<\/span><span>(\d+)/.exec(tip)?.[1] ?? '0').toBe(String(take));
      return { take, stops: (amount: number) => {
        const list = setHandOrder(orders, sale(amount)), text = saleStopsBuilds(view, orders, sale(amount));
        // The engine: exactly the cities named start without the sale and not with it.
        const now = started(list), lost = started(withoutHandOrder(orders, 'Iron')).filter((c) => !now.includes(c));
        for (const c of ['City 1', 'City 2']) expect(!!text?.includes(c), `${c}: ${text}`).toBe(lost.includes(c));
        return text;
      } };
    };
    // Nothing waits, one city, both.
    const none = at(20, [[], []]), one = at(20, [[pikeman], []]), two = at(20, [[pikeman], [pikeman]]);
    expect([none.take, one.take, two.take]).toEqual([0, 10, 20]);
    expect(none.stops(20)).toBeNull();
    expect(one.stops(10)).toBeNull();
    expect(one.stops(11)).toBe('If you sell 11 Iron, City 1 can’t start its Pikeman this turn.');
    expect(two.stops(10)).toBe('If you sell 10 Iron, City 2 can’t start its Pikeman this turn.');
    expect(two.stops(20)).toBe('If you sell 20 Iron, these builds can’t start this turn: Pikeman in City 1, Pikeman in City 2.');
    // A build that waits without the sale too is not the sale's doing.
    const short = at(10, [[pikeman], [pikeman]]);
    expect(short.take).toBe(10);
    expect(short.stops(10)).toBe('If you sell 10 Iron, City 1 can’t start its Pikeman this turn.');
    expect(at(5, [[pikeman], []]).stops(5)).toBeNull();
    // Changing an order says what the new amount does, whatever the old one did, and the row counts the order.
    const changed = at(20, [[pikeman], []], [sale(20)]);
    expect(changed.take).toBe(0);
    expect(changed.stops(10)).toBeNull();
    expect(changed.stops(15)).toContain('City 1');
  });

  it.each<[string, { stock: Partial<Record<SupplyKind, number>>; kind: 'Iron' | 'Niter'; queue: ProductionItem[]; orders?: Order[]; change?: (s: MState) => void; build: ProductionItem }]>([
    ['that starts because the one before it lacks another material', { stock: { Niter: 10 }, kind: 'Niter', queue: [pikeman, musketman], build: musketman }],
    ['in a city that finishes its build this turn', { stock: { Iron: 10 }, kind: 'Iron', queue: [pikeman], build: pikeman, change: (s) => { s.cities[0]!.producing = building('Granary'); s.cities[0]!.prod = 500; } }],
    ['that a purchase keeps from the rule that sells', { stock: { Iron: 10 }, kind: 'Iron', queue: [pikeman], build: pikeman, orders: [{ type: 'MarketBuy', kind: 'Iron', amount: 10 }], change: (s) => { s.players[0]!.sell_above = { Iron: 0 }; } }],
  ])('a sale says it stops a build %s (#5136)', (_, { stock, kind, queue, orders = [], change, build }) => {
    const core = makeCore(), { s } = world(stock, { queues: [queue, []] });
    change?.(s);
    core.load(coreFixture(s));
    const view = core.view(0), list = setHandOrder(orders, { type: 'MarketSell', kind, amount: 10 });
    expect(pendingSpend(view, orders).buildsTake(kind)).toBe(10);
    expect(saleStopsBuilds(view, orders, { type: 'MarketSell', kind, amount: 10 })).toBe(`If you sell 10 ${kind}, City 1 can’t start its ${itemName(build, 'India')} this turn.`);
    const makes = (given: Order[]) => {
      core.load(coreFixture(s));
      expect(core.validate(0, given)).toEqual([]);
      core.endTurn({ 0: given });
      return core.view(0).cities.find((c) => c.id === 1)!.detail!.producing;
    };
    expect(makes(orders)).toEqual(build);
    expect(makes(list)).toBeNull();
  });

  it('a city whose Iron you sell this turn waits for it (#5098)', () => {
    const core = makeCore(), { s } = world({ Iron: 10 }, { queues: [[pikeman], []] });
    core.load(coreFixture(s));
    expect(waits(core, [])).toEqual({ named: 'starts', marked: [], started: true });
    core.load(coreFixture(s));
    expect(waits(core, [SELL_IRON])).toEqual({ named: "City 1 can't start its Pikeman: needs 10 Iron", marked: ['Iron'], started: false });
  });

  it.each<[string, { gift?: boolean; open?: boolean; deal?: boolean; sale?: boolean }]>([
    ['in an offer of this turn', { gift: true }], ['in an open offer from an earlier turn', { open: true }], ['in a deal you accept', { deal: true }],
    ['in both offers', { gift: true, open: true }], ['in an offer, beside a sale', { gift: true, sale: true }],
  ])('Iron promised %s and Iron a build chosen this turn takes both come off what is free, once each (#5098)', (_, { gift, open, deal, sale }) => {
    const core = makeCore(), promises = 10 * [gift, open, deal, sale].filter(Boolean).length;
    // `left`: what nothing takes. At 0 another Pikeman is no advice, though the engine would take the order and let the promise fail.
    for (const left of [0, 10]) for (const queued of [false, true]) {
      const { s } = world({ Iron: 10 + promises + (queued ? 10 : 0) + left }, { rivals: true, queues: [[], queued ? [pikeman] : []] });
      meetAll(s);
      s.diplomacy.relations.forEach((r) => Object.assign(r, { state: 'Peace' }));
      const trade = (id: number, from: number, to: number, amount: number) => ({ id, from, to, proposer: from, kind: 'Trade' as const, created_turn: s.turn, respond_by: s.turn + 2, relation_version: 0, resources: [{ resource: 'Iron' as const, amount }] });
      s.diplomacy.proposals = [...(open ? [trade(1, 0, 1, 10)] : []), ...(deal ? [trade(2, 1, 0, -10)] : [])];
      s.diplomacy.next_proposal_id = 3;
      core.load(coreFixture(s));
      const view = core.view(0), build: Order = { type: 'SetProduction', city: 1, item: pikeman };
      const given: Order[] = [...(gift ? [{ type: 'ProposeTreaty', to: 2, kind: 'Trade', resources: [{ resource: 'Iron', amount: 10 }] } as Order] : []), ...(deal ? [{ type: 'RespondToProposal', proposal: 2, accept: true } as Order] : []), ...(sale ? [SELL_IRON] : [])];
      const orders = [...given, build], spend = pendingSpend(view, orders);
      expect(core.validate(0, orders)).toEqual([]);
      const iron = <T extends { kind: SupplyKind }>(rows: readonly T[]): T => rows.find((r) => r.kind === 'Iron')!;
      const before = freeNow(view, given, [], 'Iron'), free = freeNow(view, orders, [], 'Iron');
      // The build takes 10 more than the promises alone, and the top bar shows the same figure.
      expect([before, free]).toEqual([free + 10, left + (queued ? 10 : 0)]);
      expect(iron(stockpileChips(view, orders)).free).toBe(free);
      // What advice may use is that figure less what the other city's queue is about to start with.
      expect(freeStock(iron(spend.spare(1)))).toBe(left);
      const choice = (c: CityView) => c.detail!.options.find((o) => sameItem(o.item, pikeman))!.resource_blocker ?? null;
      const second = view.cities.find((c) => c.id === 2)!;
      if (!queued) expect(choice(cityAdvised(view, second, spend)) === null).toBe(left >= 10);
      // The engine agrees: every promise still stands after the turn, and this much is left beside them.
      const { events } = core.endTurn({ 0: orders }), after = core.view(0);
      expect(events.filter((e) => e.type === 'OrderFailed' || e.type === 'ProposalInvalidated')).toEqual([]);
      expect(after.cities.find((c) => c.id === 1)!.detail!.producing).toEqual(pikeman);
      expect(freeNow(after, [], [], 'Iron')).toBe(left);
    }
  });

  it('the build list says how much of what you have is in your sales and offers, as the top bar counts it (#5098)', () => {
    const core = makeCore();
    const sell = (amount: number): Order => ({ type: 'MarketSell', kind: 'Munitions', amount }), give = (amount: number): Order => ({ type: 'ProposeTreaty', to: 2, kind: 'Trade', resources: [{ resource: 'Munitions', amount }] });
    const musket = (munitions: number, orders: Order[], open = 0) => {
      const { s } = world({ Munitions: munitions }, { industry: true, rivals: true });
      meetAll(s);
      s.diplomacy.relations.forEach((r) => Object.assign(r, { state: 'Peace' }));
      if (open) s.diplomacy.proposals = [{ id: 1, from: 0, to: 1, proposer: 0, kind: 'Trade', created_turn: s.turn, respond_by: s.turn + 2, relation_version: 0, resources: [{ resource: 'Munitions', amount: open }] }];
      core.load(coreFixture(s));
      const view = core.view(0), city = view.cities.find((c) => c.id === 2)!;
      expect(core.validate(0, orders)).toEqual([]);
      const card = cityNow(view, city, pendingSpend(view, orders)).detail!.options.find((o) => sameItem(o.item, musketman))!.resource_blocker!;
      // The Buy button says the same, here and online.
      for (const client of [core, remote()]) expect(purchasePreviews(client, city, view, orders, []).options.get(itemKey(musketman))!.reason).toBe(card);
      const kept = Number(/but (\d+) of it/.exec(card)?.[1] ?? (card.includes('all of it') ? munitions : 0));
      expect(shortKind(card)).toBe('Munitions');
      expect(shortAmount(card)).toBe(10 - munitions);
      // What is left beside the promises is the top bar's figure.
      expect(munitions - kept).toBe(freeNow(view, orders, [], 'Munitions'));
      return card.split('. ')[0];
    };
    expect(musket(8, [])).toMatch(/^Needs 10 Munitions: you have 8( free)?$/);
    expect(musket(8, [give(3)])).toBe('Needs 10 Munitions: you have 8, but 3 of it is in your sales and offers');
    expect(musket(8, [sell(3)])).toBe('Needs 10 Munitions: you have 8, but 3 of it is in your sales and offers');
    expect(musket(8, [sell(3), give(2)])).toBe('Needs 10 Munitions: you have 8, but 5 of it is in your sales and offers');
    expect(musket(8, [sell(3), give(5)])).toBe('Needs 10 Munitions: you have 8, all of it in your sales and offers');
    expect(musket(8, [], 8)).toBe('Needs 10 Munitions: you have 8, all of it in your sales and offers');
  });

  it('a promise a build of this turn has taken from counts only up to what is left (#5098)', () => {
    const core = makeCore(), { s } = world({ Iron: 15 }, { rivals: true });
    meetAll(s);
    s.diplomacy.relations.forEach((r) => Object.assign(r, { state: 'Peace' }));
    core.load(coreFixture(s));
    const view = core.view(0), city = view.cities.find((c) => c.id === 2)!;
    const offer: Order = { type: 'ProposeTreaty', to: 2, kind: 'Trade', resources: [{ resource: 'Iron', amount: 10 }] }, build: Order = { type: 'SetProduction', city: 1, item: pikeman };
    const says = (orders: Order[]) => cityNow(view, city, pendingSpend(view, orders)).detail!.options.find((o) => sameItem(o.item, pikeman))!.resource_blocker;
    expect(says([offer, build])).toMatch(/^Needs 10 Iron: you have 5, all of it in your sales and offers\. /);
    expect(says([build])).toMatch(/^Needs 10 Iron: you have 5 free\. /);
  });

  it('no advice tells you to buy with Iron you sell this turn, or that a city is about to start with (#5098)', () => {
    const core = makeCore(), { s } = world({ Iron: 10 }, { queues: [[pikeman], []] });
    s.turn = 30;
    // No city is short of Food, which would be the first advice.
    for (const c of s.cities) c.population = 1;
    const plan: Order[] = [{ type: 'BuyItem', city: 2, item: pikeman }];
    const tip = (orders: Order[]) => { core.load(coreFixture(s)); return strategyTip(core.view(0), {}, false, null, orders, null, {}, [], plan)?.why ?? ''; };
    // City 1 is about to start its own Pikeman with the last Iron.
    expect(tip([])).not.toContain('Pikeman');
    s.cities[0]!.productionQueue = [];
    expect(tip([])).toContain('Buy a Pikeman in City 2');
    expect(tip([SELL_IRON])).not.toContain('Pikeman');
  });

  /** What each place says about City 1's first waiting build, and what the engine starts there. */
  const places = (core: WasmClient, orders: Order[]) => {
    const view = core.view(0), city = view.cities.find((c) => c.id === 1)!, decisions = pendingDecisions(view, orders);
    expect(core.validate(0, orders)).toEqual([]);
    const row = sectionGroups(view, orders, decisions, [], DEFAULT_CITY_SORT).flatMap((g) => g.rows).find((x) => x.id === 1)!;
    const inTable = cityRows(view, orders).find((r) => r.id === 1)!;
    // The Cities section names the same build, or calls the city idle.
    expect(inTable.waits?.item ?? null).toEqual(waitingBuild(view, city, pendingSpend(view, orders))?.item ?? null);
    expect(inTable.idle).toBe(decisions.some((d) => d.kind === 'city' && d.id === 1));
    const said = { turn: decisions.find((d) => d.kind === 'city' && d.id === 1)?.label ?? null, warning: cityProductionWarning(city, orders, 'India', view), empire: row.need?.text ?? row.next ?? null,
      chips: stockpileChips(view, orders).filter((c) => c.blocked).map((c) => c.kind), map: cityPlansFor(view, orders).get(1)?.city.detail!.production_queue ?? city.detail!.production_queue };
    core.endTurn({ 0: orders });
    const after = core.view(0).cities.find((c) => c.id === 1)!.detail!;
    return { said, engine: { producing: after.producing ?? null, waits: after.production_queue } };
  };
  const BUY_FORGE: Order = { type: 'BuyItem', city: 1, item: { kind: 'Building', building: 'Forge' } };
  it.each([
    ['alone', [building('Forge')], 10, { turn: 'Choose what City 1 builds', warning: null, empire: 'Choose a build', chips: [], map: [] }, { producing: null, waits: [] }],
    ['with a build behind it that lacks Iron', [building('Forge'), pikeman], 10, { turn: "City 1 can't start its Pikeman: needs 10 Iron", warning: expect.stringMatching(/^Pikeman is waiting: needs 10 Iron: you have 0/i), empire: '10 Iron short', chips: ['Iron'], map: [pikeman] }, { producing: null, waits: [pikeman] }],
    ['with a build behind it that can start', [building('Forge'), building('Granary')], 10, { turn: null, warning: 'Granary starts by itself when the turn ends.', empire: 'Granary', chips: [], map: [building('Granary')] }, { producing: building('Granary'), waits: [] }],
  ] as const)('a waiting Forge you buy, %s, is no longer what the city waits for (#5098)', (_, queue, iron, said, engine) => {
    const core = makeCore(), { s } = world({ Iron: iron }, { queues: [[...queue], []], buildings: [['Workshop'], []] });
    core.load(coreFixture(s));
    expect(places(core, [BUY_FORGE])).toEqual({ said, engine });
  });

  it('a build that needs the one you buy can start behind it (#5098)', () => {
    const core = makeCore(), { s } = world({ Iron: 10 }, { queues: [[building('Workshop'), building('Forge')], []] });
    core.load(coreFixture(s));
    const buy: Order = { type: 'BuyItem', city: 1, item: building('Workshop') };
    expect(places(core, [buy])).toMatchObject({ said: { turn: null, empire: 'Forge', chips: [] }, engine: { producing: building('Forge') } });
    core.load(coreFixture(s));
    expect(places(core, [buy, SELL_IRON])).toMatchObject({ said: { turn: "City 1 can't start its Forge: needs 10 Iron", empire: '10 Iron short', chips: ['Iron'] }, engine: { producing: null, waits: [building('Forge')] } });
  });

  /**
   * Every place that recommends a build or a purchase, each in a game where it names one for City 2 that costs the last 10 Iron. `said`:
   * what it names, if anything. `buys`: it spends Gold as well.
   */
  interface Adviser { war?: 'near' | 'far'; set?: (s: ReturnType<typeof world>['s']) => void; craft?: (v: PlayerView, city: CityView) => void; buys?: boolean; said: (v: PlayerView, orders: Order[], city: CityView) => string | null | undefined }
  const last = (s: { steps: { target?: unknown }[] } | null | undefined) => (s?.steps.at(-1)?.target as { value?: string } | null | undefined)?.value;
  const tip = (id: string, plan: Order[] = [], events: Event[] = [], log: TipLog = {}) => (v: PlayerView, orders: Order[]) => {
    const t = strategyTip(v, log, false, null, orders, null, {}, events, plan);
    return t?.id.startsWith(`tip:${id}`) ? last(t) ?? 'any' : null;
  };
  const asked = (id: string) => (v: PlayerView, orders: Order[], city: CityView) => {
    const d = city.detail!, a = QUESTIONS.find((q) => q.id === id)!.answer({ view: v, orders, errors: [], city,
      production: { view: v, cityId: city.id, orders, surplus: 5, faction: 'India', yields: d.yields, idle: d.idle_yields ?? d.yields, options: d.options, queue: [], producing: null, turns: null, warning: null } });
    const ring = a.show?.ring;
    return (ring?.kind === 'control' && ring.name === 'build' ? ring.value : null) ?? a.text.find((t) => t.startsWith('You can train these now'));
  };
  const advised = (more: Partial<AdvisorContext>) => (v: PlayerView, orders: Order[]): AdvisorContext => ({ view: v, orders, selection: { kind: 'city', id: 2 }, humans: 1, touch: false, plan: [], ...more });
  const only = (...items: ProductionItem[]) => (_: PlayerView, city: CityView) => { city.detail!.options = city.detail!.options.filter((o) => items.some((i) => sameItem(i, o.item))); };
  /** The city's first build, as if it were `item`. */
  const as = (item: ProductionItem) => (_: PlayerView, city: CityView) => { city.detail!.options = [{ ...city.detail!.options[0]!, item }]; };
  const build = (item: ProductionItem): Order => ({ type: 'SetProduction', city: 2, item });
  const DECLARED = [{ type: 'WarDeclared', relation: { a: 0, b: 2, declarers: [2], state: 'War' } }] as unknown as Event[];
  const lesson = (id: DiscoveryId, more: Partial<AdvisorContext> = {}) => (v: PlayerView, orders: Order[]) => { const t = discoverySuggestion(advised(more)(v, orders), DISCOVERY_IDS.filter((x) => x !== id), [], {}); return t?.id === id ? last(t) : null; };
  const ADVISERS: Record<string, Adviser> = {
    'the Gold tip, with a plan': { buys: true, said: tip('gold', [{ type: 'BuyItem', city: 2, item: pikeman }]) },
    'the Gold tip, without one': { buys: true, said: tip('gold') },
    'the defender tip, to buy': { buys: true, war: 'near', said: tip('defender', [{ type: 'BuyItem', city: 2, item: pikeman }]) },
    'the defender tip, to build': { war: 'near', said: tip('defender', [build(pikeman)]) },
    // City 2 stands empty, and a unit further out sees the enemy.
    'the War tip': { war: 'far', set: (s) => { s.units = s.units.filter((u) => !hexEq(u.pos, s.cities[1]!.pos)); spawnUnit(s, 0, 'Spearman', fromOffset(12, 8), false); }, said: (v, orders) => { const t = tip('war', [build(pikeman)])(v, orders); return t === 'any' ? null : t; } },
    'the card for a declared War': { war: 'far', said: (v, orders) => { const t = tip('war:declared', [], DECLARED)(v, orders); return t === 'any' ? null : t; } },
    'the air defence tip': { war: 'far', craft: (v, city) => { v.air_contacts = [{ owner: 2, turn: v.turn, kind: 'Bomber' }] as never; as({ kind: 'Unit', unit: 'Fighter' })(v, city); }, said: tip('airDefense') },
    'the Food tip': { craft: (_, city) => { city.detail!.yields.total.food = 0; only(building('Granary'))(_, city); }, said: tip('food') },
    'the turn’s build': { said: (v, orders) => last(advisorSuggestion(advised({ plan: [build(pikeman)] })(v, orders), ['welcome', 'report', 'howToWin', ...DISCOVERY_IDS], [])) },
    'the lesson on tiles': { craft: (v, city) => as({ kind: 'Improvement', improvement: 'Farm', tile: neighbors(city.pos)[0]! })(v, city), said: lesson('tileImprovements') },
    'the lesson on the queue': { craft: (v, city) => { city.detail!.producing = { kind: 'Unit', unit: 'Scout' }; only(pikeman)(v, city); }, said: lesson('productionQueue') },
    'Ask: Siege': { craft: only(pikeman), said: asked('siege') },
    'Ask: Gold': { craft: only(building('Market')), said: asked('gold') },
    'Ask: defend': { craft: only(building('Walls')), said: asked('defend') },
    'Ask: production': { craft: only(building('Workshop')), said: asked('production') },
  };
  const OFFER_IRON: Order = { type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Iron', amount: 10 }] };
  it.each(Object.entries(ADVISERS))('%s never spends what a sale, an offer, a gift or another city needs this turn (#5098)', (_, { war, set, craft, buys, said }) => {
    const ask = (orders: Order[], competing = false, gold = 20000) => {
      const { s } = world({ Iron: 10 }, { rivals: true, queues: [competing ? [pikeman] : [], []], units: [{ kind: 'Spearman', pos: fromOffset(4, 4) }, { kind: 'Spearman', pos: fromOffset(13, 4) }] });
      s.turn = 30;
      for (const c of s.cities) c.population = 3;
      s.players[0]!.gold = gold;
      meetAll(s);
      s.diplomacy.relations.forEach((r) => Object.assign(r, { state: 'Peace' }));
      if (war) {
        s.diplomacy.relations.forEach((r) => { if (r.a === 0 && r.b === 2) Object.assign(r, { state: 'War' }); });
        for (const at of [11, 12].map((col) => fromOffset(col, war === 'near' ? 7 : 10))) spawnUnit(s, 2, 'Spearman', at, false);
      }
      // Enough of an army that no tip asks for a bigger one.
      if (war === 'far') for (const at of [fromOffset(4, 5), fromOffset(4, 3), fromOffset(3, 4)]) spawnUnit(s, 0, 'Spearman', at, false);
      set?.(s);
      const core = makeCore();
      core.load(coreFixture(s));
      expect(core.validate(0, orders)).toEqual([]);
      const view = core.view(0), city = view.cities.find((c) => c.id === 2)!;
      // No tile to buy, City 1 has only its own Pikeman, and every build of City 2 costs the same 10 Iron, so whatever is named takes the last of it.
      only(pikeman)(view, view.cities.find((c) => c.id === 1)!);
      for (const c of view.cities.filter((x) => x.owner === 0)) c.detail!.buyable_tiles = [];
      craft?.(view, city);
      for (const c of view.cities.filter((x) => x.owner === 0)) c.detail!.options = c.detail!.options.map((o) => ({ ...o, supply_needs: [{ kind: 'Iron', amount: 10 }] }));
      return said(view, orders, city) || null;
    };
    const rows = { free: ask([]), sale: ask([SELL_IRON]), offer: ask([OFFER_IRON]), queue: ask([], true), ...(buys ? { gift: ask([{ type: 'GiveGold', to: 1, amount: 200 }], false, 330) , paid: ask([{ type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: 200 }], false, 330), plenty: ask([{ type: 'GiveGold', to: 1, amount: 200 }]) } : {}) };
    expect(rows).toEqual({ free: expect.any(String), sale: null, offer: null, queue: null, ...(buys ? { gift: null, paid: null, plenty: expect.any(String) } : {}) });
  });

  const RULE: Order = { type: 'SetSellAbove', kind: 'Iron', above: 0 }, sell = (amount: number): Order => ({ type: 'MarketSell', kind: 'Iron', amount });
  const SOLD = (have: number) => `Needs 10 Iron: you have ${have} left after this turn's sales. Sell less and it starts when the turn ends.`;
  const TAKEN = (have: number) => expect.stringMatching(new RegExp(`^Needs 10 Iron: you have ${have} left after your other cities' builds\\. Bring an Iron deposit`));
  it.each<[string, number, ProductionItem[][], Order[], (string | null | ReturnType<typeof expect.stringMatching>)[]]>([
    ['a sale by hand', 10, [[pikeman], []], [sell(10)], [SOLD(0), null]],
    ['part of it sold by hand', 15, [[pikeman], []], [sell(10)], [SOLD(5), null]],
    ['the rule', 10, [[pikeman], []], [RULE], [SOLD(0), null]],
    ['a sale by hand and the rule', 25, [[pikeman], []], [sell(10), RULE], [SOLD(0), null]],
    ['the city before it', 10, [[pikeman], [pikeman]], [], [null, TAKEN(0)]],
    ['the city before it, though some is sold', 15, [[pikeman], [pikeman]], [sell(5)], [null, TAKEN(0)]],
    // Without the sale the second city could start as well, so the sale is what it lacks.
    ['a sale and the city before it', 20, [[pikeman], [pikeman]], [sell(10)], [null, SOLD(0)]],
    // Selling less helps the first city only: the second would still have nothing.
    ['a sale that the city before it also lacks', 10, [[pikeman], [pikeman]], [sell(10)], [SOLD(0), expect.stringMatching(/^Needs 10 Iron: you have 0 left after your queued orders\. Bring an Iron deposit/)]],
    ['neither', 0, [[pikeman], []], [], [expect.stringMatching(/^Needs 10 Iron: you have 0\. Bring an Iron deposit/), null]],
    ['an offer you make', 10, [[pikeman], []], [{ type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Iron', amount: 10 }] }], [null, null]],
  ])('says what took the Iron that a waiting build lacks: %s (#5098)', (_, iron, queues, orders, why) => {
    const core = makeCore(), { s } = world({ Iron: iron }, { queues, rivals: true });
    meetAll(s);
    s.diplomacy.relations.forEach((r) => Object.assign(r, { state: 'Peace' }));
    const starts = (list: Order[]) => {
      core.load(coreFixture(s));
      expect(core.validate(0, list)).toEqual([]);
      core.endTurn({ 0: list });
      return core.view(0).cities.filter((c) => c.owner === 0).map((c) => c.detail!.producing !== null);
    };
    core.load(coreFixture(s));
    const view = core.view(0), spend = pendingSpend(view, orders), cities = view.cities.filter((c) => c.owner === 0), waiting = cities.map((c) => waitingBuild(view, c, spend));
    expect(waiting.map((w) => (w?.block?.kind === 'resource' ? w.block.why : null))).toEqual(why);
    // The engine starts each build that nothing is said of, and the ones "sell less" promises once nothing is sold.
    expect(starts(orders)).toEqual(waiting.map((w) => !!w && !w.block));
    const unsold = starts(orders.filter((o) => o.type !== 'MarketSell' && o.type !== 'SetSellAbove'));
    why.forEach((w, i) => { if (typeof w === 'string') expect(unsold[i]).toBe(true); });
    // The build list and advice keep their own words.
    for (const c of cities) for (const d of [cityNow(view, c, spend), cityAdvised(view, c, spend)]) expect(JSON.stringify(d.detail!.options)).not.toMatch(/this turn's sales|other cities' builds/);
  });

  it('a city that waits for Iron starts once you take Siege off a unit (#5098)', () => {
    const { s, ids } = world({}, { queues: [[pikeman], []], units: [{ kind: 'Spearman', pos: fromOffset(4, 5) }] });
    s.units[0]!.siege = true;
    const core = makeCore();
    core.load(coreFixture(s));
    expect(waits(core, [])).toEqual({ named: "City 1 can't start its Pikeman: needs 10 Iron", marked: ['Iron'], started: false });
    core.load(coreFixture(s));
    expect(waits(core, [{ type: 'RemoveSiege', unit: ids[0]! }])).toEqual({ named: 'starts', marked: [], started: true });
  });

  it.each([false, true])('over many mixes of orders, says what each city build lacks exactly as the engine has it (#5098, Industry %s)', (industry) => {
    let seed = Number(process.env.SEED ?? 5098) + Number(industry);
    const roll = (n: number) => { seed = (Math.imul(seed, 1103515245) + 12345) >>> 0; return (seed >>> 8) % n; };
    const pick = <T,>(list: readonly T[]): T => list[roll(list.length)]!;
    const kinds: SupplyKind[] = industry ? ['Steel', 'Munitions'] : ['Iron', 'Niter'];
    const metal: ProductionItem[] = industry ? [{ kind: 'Unit', unit: 'Crossbowman' }] : [pikeman, building('Forge')], costly = [...metal, musketman], works = [...metal.filter((i) => i.kind === 'Building'), building('Granary')], builds = [...costly, building('Granary')];
    const kindOf: Partial<Record<SupplyKind, ProductionItem[]>> = { [kinds[0]!]: metal, [kinds[1]!]: [musketman] };
    const seen = { bought: 0, chips: 0, sales: 0, cities: 0, starts: 0, waits: 0, can: 0, cannot: 0, advised: 0, against: 0, kinds: new Set<string>() }, wrong: string[] = [];
    const count = (list: readonly ProductionItem[], item: ProductionItem) => list.filter((q) => sameItem(q, item)).length;
    // One fixed case for everything the test has to meet, before the random ones, so that no SEED can miss it. `sees`: what the case must add to.
    type Counter = Exclude<keyof typeof seen, 'kinds'>;
    const [main, other] = kinds as [SupplyKind, SupplyKind], unit = metal[0]!, granary = building('Granary');
    const fixed: { orders: Order[]; sees: Counter[]; stock?: number; queues?: ProductionItem[][]; asks?: number }[] = [
      { orders: [{ type: 'MarketSell', kind: main, amount: 10 }], queues: [[unit], []], sees: ['sales', 'waits', 'chips', 'against'] },
      { orders: [{ type: 'SetSellAbove', kind: main, above: 0 }], queues: [[unit], []], sees: ['sales', 'waits'] },
      { orders: [{ type: 'ProposeTreaty', to: 2, kind: 'Trade', resources: [{ resource: main, amount: 10 }] }], sees: ['can', 'against'] },
      { orders: [{ type: 'RespondToProposal', proposal: 2, accept: true }], asks: -10, sees: ['can', 'against'] },
      { orders: [], queues: [[unit], [unit]], sees: ['cities', 'starts', 'waits'] },
      { orders: [{ type: 'BuyItem', city: 1, item: granary }], queues: [[granary, unit], []], sees: ['bought', 'starts'] },
      { orders: [{ type: 'MarketBuy', kind: main, amount: 10 }], stock: 0, queues: [[unit], []], sees: ['waits', 'cannot'] },
      { orders: [{ type: 'RemoveSiege', unit: 0 }], stock: 0, queues: [[unit], []], sees: industry ? [] : ['starts'] },
      { orders: [{ type: 'UpgradeUnit', unit: 1 }], stock: 30, sees: ['can', 'advised'] },
      { orders: [{ type: 'SetProduction', city: 1, item: unit }], stock: 20, sees: ['can', 'advised'] },
      { orders: [{ type: 'SetProductionQueue', city: 1, queue: [granary, unit] }], sees: ['can', 'advised'] },
    ];
    for (let mix = -fixed.length; mix < 45; mix++) {
      const given = fixed[mix + fixed.length], had = { ...seen };
      const queue = () => pick([[], [pick(builds)], [pick(costly)], [pick(works), pick(costly)], [pick(costly), pick(builds)]]).filter((q, i, all) => count(all.slice(0, i), q) === 0);
      // Every fourth mix has both cities wait for the same metal, and every fourth buys what a city waits for, whatever else happens.
      const rush = !given && mix % 4 === 0, buys = !given && mix % 4 === 1, producing = given ? [null, null] : [pick([null, null, pick(builds)]), pick([null, null, pick(builds)])].map((x) => (rush || buys ? null : x));
      // A build under way has its materials set aside.
      const aside = (k: SupplyKind) => 10 * producing.filter((p) => kindOf[k]!.some((i) => sameItem(i, p))).length;
      const { s, ids } = world(Object.fromEntries(kinds.map((k) => [k, given ? given.stock ?? 10 : aside(k) + (rush ? pick([10, 15, 20]) : pick([0, 5, 10, 10, 20, 30]))])), { industry, rivals: true, buildings: [['Workshop'], ['Workshop']],
        producing, queues: given ? given.queues ?? [[], []] : [0, 1].map(() => (rush ? [metal[0]!] : buys ? [pick(works), pick(costly)] : queue())),
        units: [{ kind: 'Spearman', pos: fromOffset(5, 4) }, { kind: 'Archer', pos: fromOffset(4, 5) }] });
      s.units.find((u) => u.id === ids[0])!.siege = true;
      if (!given && !roll(3)) s.players[0]!.sell_above = { [pick(kinds)]: pick([0, 10]) };
      s.players[1]!.stock = Object.fromEntries(kinds.map((k) => [k, 50]));
      meetAll(s);
      s.diplomacy.relations.forEach((r) => Object.assign(r, { state: 'Peace' }));
      s.diplomacy.proposals = [{ id: 2, from: 1, to: 0, proposer: 1, kind: 'Trade', created_turn: s.turn, respond_by: s.turn + 2, relation_version: 0, resources: [given ? { resource: given.asks ? main : other, amount: given.asks ?? 10 } : { resource: pick(kinds), amount: pick([10, -10, -10]) }] }];
      s.diplomacy.next_proposal_id = 3;
      const save = coreFixture(s), core = makeCore(), played = makeCore();
      core.load(save);
      const view = core.view(0);
      for (const k of kinds) for (const i of kindOf[k]!) expect(itemCosts(view, i)).toEqual([{ kind: k, amount: 10 }]);
      const draw = (): Order => pick<() => Order>([
        () => ({ type: 'MarketSell', kind: pick(kinds), amount: pick([5, 10, 20]) }), () => ({ type: 'MarketBuy', kind: pick(kinds), amount: 10 }), () => ({ type: 'SetSellAbove', kind: pick(kinds), above: pick([null, 0, 10]) }),
        () => ({ type: 'ProposeTreaty', to: 2, kind: 'Trade', resources: [{ resource: pick(kinds), amount: 10 }] }), () => ({ type: 'RespondToProposal', proposal: 2, accept: true }),
        () => ({ type: 'BuyItem', city: pick([1, 2]), item: pick(builds) }),
        // What waits first in a city, if anything: bought, it makes way for the next. And the metal both cities want most, sold.
        () => { const c = pick([1, 2]); return { type: 'BuyItem', city: c, item: view.cities.find((x) => x.id === c)!.detail!.production_queue![0] ?? pick(builds) }; }, () => ({ type: 'MarketSell', kind: kinds[0]!, amount: pick([5, 10]) }), () => ({ type: 'SetProduction', city: pick([1, 2]), item: pick(builds) }),
        () => ({ type: 'SetProductionQueue', city: pick([1, 2]), queue: [pick(builds), pick(costly)] }), () => ({ type: 'UpgradeUnit', unit: ids[1]! }), () => ({ type: 'RemoveSiege', unit: ids[0]! }),
      ])();
      let orders: Order[] = buys ? [{ type: 'BuyItem', city: 1, item: view.cities.find((c) => c.id === 1)!.detail!.production_queue![0]! }] : [];
      if (core.validate(0, orders).length) orders = [];
      const slot = (o: Order) => `${o.type === 'SetProductionQueue' ? 'SetProduction' : o.type === 'MarketBuy' ? 'MarketSell' : o.type}${'city' in o ? o.city : ''}${o.type === 'MarketSell' || o.type === 'MarketBuy' || o.type === 'SetSellAbove' ? o.kind : ''}`;
      for (let i = 0, most = given ? 0 : roll(7); i < most; i++) {
        const next = [...orders, draw()];
        if (new Set(next.map(slot)).size === next.length && !core.validate(0, next).length) orders = next;
      }
      if (given) {
        // A unit is given by its place in the list.
        orders = given.orders.map((o) => (o.type === 'UpgradeUnit' || o.type === 'RemoveSiege' ? { ...o, unit: ids[o.unit]! } : o));
        expect(core.validate(0, orders)).toEqual([]);
      }
      for (const o of orders) seen.kinds.add(o.type);
      const play = (list: Order[]) => {
        played.load(save);
        const { events } = played.endTurn({ 0: list }), after = played.view(0);
        return { events, after, failed: events.flatMap((e) => ((e.type === 'OrderFailed' && e.player === 0 && !/skipped queued/.test(e.reason)) || (e.type === 'ProposalInvalidated' && e.proposal.id === 2) ? [e.reason] : [])) };
      };
      const offer = orders.find((o) => o.type === 'ProposeTreaty'), gives = offer?.type === 'ProposeTreaty' ? offer.resources! : [];
      const covered = (t: Pick<ReturnType<typeof play>, 'after'>, kind: SupplyKind) => gives.every((r) => r.resource !== kind || freeStock(t.after.stockpiles!.find((x) => x.kind === r.resource)!) >= r.amount);
      const plain = play(orders), spend = pendingSpend(view, orders), decisions = pendingDecisions(view, orders), chips = stockpileChips(view, orders);
      const report = (what: string, more: object) => wrong.push(JSON.stringify({ mix, what, ...more, orders, offers: s.diplomacy.proposals, stock: s.players[0]!.stock, rule: s.players[0]!.sell_above, builds: s.cities.slice(0, 2).map((c) => [c.producing, c.productionQueue]) }));
      for (const city of view.cities.filter((c) => c.owner === 0)) {
        // The first build, worked out here from the orders alone: the city's queue, without the buildings it buys.
        const order = orders.find((o) => (o.type === 'SetProductionQueue' || o.type === 'SetProduction') && o.city === city.id);
        const chosen = order?.type === 'SetProductionQueue' ? order.queue : order?.type === 'SetProduction' ? [order.item] : null;
        const under = chosen ? chosen[0]! : city.detail!.producing, bought = orders.flatMap((o) => (o.type === 'BuyItem' && o.city === city.id && o.item.kind === 'Building' ? [o.item] : []));
        const queued = chosen ? chosen.slice(1) : city.detail!.production_queue!, left = queued.filter((q) => !bought.some((b) => sameItem(b, q)));
        // Buying the build under way starts the next that can at once, so what waits then is the engine's choice: one of the rest, or none once it builds.
        const finished = bought.some((b) => sameItem(b, under)), told = waitingBuild(view, city, spend), ends = plain.after.cities.find((c) => c.id === city.id)!.detail!;
        const head = !finished ? (under ? null : left[0] ?? null) : told && left.some((q) => sameItem(q, told.item)) ? told.item : null;
        if (head ? !told || !sameItem(told.item, head) : told) report('first build', { city: city.id, head, told });
        if (finished && !told && !ends.producing && left.length) report('bought', { city: city.id, left });
        // What is said to start is what the engine starts, in a city that finishes its build too.
        const begins = spend.starts().filter((x) => x.city === city.id).at(-1)?.item ?? null, runs = spend.effectiveProducing.get(city.id) ?? null;
        if (begins ? !sameItem(ends.producing, begins) : !runs && ends.producing) report('starts', { city: city.id, begins, ends: ends.producing });
        seen.bought += Number(!under && bought.some((b) => sameItem(b, queued[0] ?? null)));
        const idle = !city.detail!.producing && !order, decides = decisions.some((d) => d.kind === 'city' && d.id === city.id), warning = cityProductionWarning(city, orders, 'India', view) ?? '';
        // Nothing left to start: the city asks for a build, and nothing is said to wait or start.
        if (idle && !head && (!decides || /is waiting: |starts by itself/.test(warning))) report('empty', { city: city.id, decides, warning });
        // It starts, or lacks exactly what the engine says it lacks.
        if (head && told) {
          const why = told.block?.kind === 'resource' ? told.block.why : null;
          const started = sameItem(ends.producing, head) || count(ends.production_queue!, head) < count(left, head);
          const skip = plain.events.flatMap((e) => (e.type === 'OrderFailed' && e.player === 0 && e.reason.startsWith(`${city.name} skipped queued ${itemName(head, 'India')}: `) ? [e.reason] : []))[0];
          if (started !== !told.block || (skip && why && (shortKind(skip) !== shortKind(why) || shortAmount(skip) !== shortAmount(why)))) report('queue', { city: city.id, head, why, started, skip });
          // Every place that names it agrees: the turn's list, the chips and the city's own warning.
          if (idle && decides !== !started) report('decision', { city: city.id, started });
          if (idle && !warning.startsWith(`${itemName(head, 'India')} ${started ? 'starts by itself' : 'is waiting: '}`)) report('warning', { city: city.id, started });
          // Its material has a chip even when you hold none and make none (#5136).
          const chip = why && chips.find((c) => c.kind === shortKind(why));
          if (why && !(chip && chip.blocked)) report('chip', { city: city.id, why });
          seen.chips += Number(!!chip);
          // What is said to have taken it: with nothing sold this turn the build starts, or a city before it has what is missing.
          const unsold = why?.includes("this turn's sales") && play([...orders.filter((o) => o.type !== 'MarketSell' && o.type !== 'SetSellAbove'), ...kinds.map((k): Order => ({ type: 'SetSellAbove', kind: k, above: null }))]);
          if (unsold) {
            const c = unsold.after.cities.find((x) => x.id === city.id)!.detail!;
            if (!sameItem(c.producing, head) && count(c.production_queue!, head) >= count(left, head)) report('sales', { city: city.id, why });
            seen.sales++;
          }
          if (why?.includes("other cities' builds")) {
            if (city.id === 1 || !kindOf[shortKind(why)!]!.some((i) => sameItem(i, plain.after.cities.find((c) => c.id === 1)!.detail!.producing))) report('cities', { city: city.id, why });
            seen.cities++;
          }
          seen[started ? 'starts' : 'waits']++;
        }
        const listed = cityNow(view, city, spend).detail!.options, advice = cityAdvised(view, city, spend).detail!.options;
        for (const item of builds) {
          const now = listed.find((o) => sameItem(o.item, item)), list: Order[] = [...orders, { type: 'SetProduction', city: city.id, item }];
          if (!now) continue;
          const errors = core.validate(0, list), can = !errors.some((e) => e.index === orders.length);
          // The build list: the material the engine lacks. It may refuse for another reason ("The Granary already stands in this city").
          const lacks = errors.flatMap((e) => (e.index === orders.length ? [shortKind(e.message)] : []))[0] ?? null;
          if ((can || lacks) && lacks !== (now.resource_blocker ? shortKind(now.resource_blocker) : null)) report('build', { city: city.id, item, app: now.resource_blocker, errors });
          seen[lacks ? 'cannot' : 'can']++;
          // Advice: it also leaves each sale and deal of this turn its materials, and what the other cities are about to start.
          const kind = kinds.find((k) => kindOf[k]!.some((i) => sameItem(i, item))), advised = !advice.find((o) => sameItem(o.item, item))!.resource_blocker;
          if (!kind || !can) {
            // Refused for a reason that isn't a material, a build is no advice whatever it lacks.
            if (can ? !advised : lacks && advised) report('advice', { city: city.id, item, advised, errors });
            continue;
          }
          const t = play(list);
          // Each order the engine refuses, and each material of the offer that is no longer there, is a promise of its own. Amounts left differ between the two plays.
          const broken = (x: ReturnType<typeof play>) => [...x.failed.map((why) => why.replace(/\d+/g, '#')), ...gives.flatMap((r) => (covered(x, r.resource as SupplyKind) ? [] : [`offer of ${r.resource}`]))];
          // Another city keeps its build, or starts one from further up its queue.
          const others = (x: ReturnType<typeof play>) => x.after.cities.filter((c) => c.owner === 0 && c.id !== city.id).map((c) => {
            const set = orders.find((o) => o.type === 'SetProductionQueue' && o.city === c.id), from = set?.type === 'SetProductionQueue' ? set.queue : view.cities.find((v) => v.id === c.id)!.detail!.production_queue!;
            return c.detail!.producing ? from.findIndex((q) => sameItem(q, c.detail!.producing)) : Infinity;
          });
          // A promise the queues break without this build too is no fault of the advice.
          const before = broken(plain), fine = !errors.length && broken(t).every((b) => { const at = before.indexOf(b); if (at >= 0) before.splice(at, 1); return at >= 0; }) && others(plain).every((p, i) => others(t)[i]! <= p);
          // It is held back only for a material that is short, or that a sale, a deal or another city's queue takes this turn.
          const pays = orders.some((o) => (o.type === 'MarketSell' && o.kind === kind) || (o.type === 'RespondToProposal' && view.diplomacy.proposals.find((p) => p.id === o.proposal)!.resources!.some((r) => r.resource === kind && r.amount < 0))) || gives.some((r) => r.resource === kind);
          const taken = plain.after.cities.some((c) => c.owner === 0 && c.id !== city.id && !sameItem(c.detail!.producing, spend.effectiveProducing.get(c.id) ?? null) && kindOf[kind]!.some((i) => sameItem(i, c.detail!.producing)));
          if (advised ? !fine : !pays && !taken) report('advice', { city: city.id, item, advised, errors, failed: t.failed, before: plain.failed, others: [others(plain), others(t)] });
          seen[advised ? 'advised' : 'against']++;
        }
      }
      for (const key of given?.sees ?? []) expect(seen[key], `${key} in ${JSON.stringify(given)}`).toBeGreaterThan(had[key]);
    }
    expect(wrong).toEqual([]);
    // The usual seed also has to meet each of these often among the random mixes. Another seed may not.
    if (!process.env.SEED) for (const n of [seen.bought, seen.chips, seen.starts, seen.waits, seen.can, seen.cannot, seen.advised, seen.against]) expect(n).toBeGreaterThan(3);
    expect([...seen.kinds].sort()).toEqual(['BuyItem', 'MarketBuy', 'MarketSell', 'ProposeTreaty', 'RemoveSiege', 'RespondToProposal', 'SetProduction', 'SetProductionQueue', 'SetSellAbove', 'UpgradeUnit']);
  }, 60_000);

  it('Recursive AI again pays its Microchips once however often it is ordered', () => {
    const { s, ids } = world({ Microchips: 60, Machines: 20, Oil: 10 }, { industry: true, units: [{ kind: 'Cavalry', pos: fromOffset(4, 5) }] });
    s.players[0].techs = treeTechs(true);
    const core = makeCore();
    core.load(coreFixture(s));
    const again: Order = { type: 'SetResearch', tech: 'RecursiveAi' };
    const orders: Order[] = [again, again, { type: 'UpgradeUnit', unit: ids[0] }];
    const free = (view = core.view(0), list = orders) => freeStock(pendingSpend(view, list).stock.find((r) => r.kind === 'Microchips')!);
    expect(core.validate(0, orders)).toEqual([{ index: 1, message: expect.stringContaining('already researching') }]);
    expect(free()).toBe(0);
    expect(free(core.view(0), [again, again])).toBe(30);
    core.endTurn({ 0: orders });
    const after = core.view(0);
    expect(after.research.again?.under_way).toBe(true);
    expect(after.units.find((u) => u.id === ids[0])!.kind).toBe('AutonomousArmour');
    expect(freeStock(after.stockpiles!.find((r) => r.kind === 'Microchips')!)).toBe(0);
  });

  it('an upgrade held back by a material stops at the last step it can pay for, at that step’s price', () => {
    const { s, ids } = world({ Microchips: 30, Machines: 30, Oil: 20 }, { industry: true, units: [{ kind: 'Cavalry', pos: fromOffset(4, 5) }, { kind: 'Cavalry', pos: fromOffset(4, 3) }] });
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
    view.stock_plan = null; // The rows are this test's own.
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
