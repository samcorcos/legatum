// Tile improvements (playtest 8) through the real WASM core: options and previews, validation,
// completion, purchase, banking, upgrades, tile loss, the yield breakdown and what each viewer sees
// on the map.
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { fromOffset, within } from '../hex';
import type { Event, Order, PlayerView, ProductionItem, Resource, TechId } from '../types';
import { FixtureClient, blankMap } from './fixtureEngine';
import { idxOf } from './fixtureEngine';
import { createState, makeStandardSetup } from './fixtureEngine';
import type { MCity, MState } from './fixtureState';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));

type Turn = Record<number, Order[]>;
const farm = (col: number, row: number): ProductionItem => ({ kind: 'Improvement', improvement: 'Farm', tile: fromOffset(col, row) });
const mine = (col: number, row: number): ProductionItem => ({ kind: 'Improvement', improvement: 'Mine', tile: fromOffset(col, row) });
const SPEARMAN: ProductionItem = { kind: 'Unit', unit: 'Spearman' };

/** Two empires on grassland; A (P0, Byzantium: no terrain bonuses) owns radius 3 around (4,4) with Wheat, Copper and a hidden Iron. */
function fixture() {
  const setup = makeStandardSetup('700012', 'Byzantium', 'India', 'P0', 'P1');
  setup.width = setup.height = 20;
  setup.players = setup.players.slice(0, 3).map((p) => ({ ...p, is_human: true }));
  const s = createState(setup);
  delete (s as Partial<MState>).diplomacy;
  s.units = [];
  s.nextUnitId = 0;
  blankMap(s, 'Grassland');
  s.ruin.fill(0);
  s.owner.fill(-1);
  s.tileCity.fill(-1);
  s.resource = s.terrain.map(() => null);
  for (const p of s.players) { p.gold = 10_000; p.techs = []; p.explored.fill(0); }
  s.cities = [[0, 4, 4], [1, 4, 14], [2, 14, 14]].map(([owner, col, row], i): MCity => ({
    id: i + 1, owner, founder: owner, name: ['A', 'Ally', 'Enemy'][i], pos: fromOffset(col, row),
    population: 3, food: 0, prod: 0, producing: null, bought: null, productionQueue: [],
    buildings: [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: true, foundedTurn: 1, resistance: 0,
  }));
  s.nextCityId = s.cities.length;
  const [a, , enemy] = s.cities;
  for (const c of s.cities) for (const h of within(c.pos, c.id === a.id ? 3 : 1)) {
    s.owner[idxOf(s, h)] = c.owner;
    s.tileCity[idxOf(s, h)] = c.id;
  }
  put(s, 5, 4, 'Wheat');
  put(s, 6, 4, 'Copper');
  put(s, 4, 6, 'Iron');
  put(s, 7, 4, 'Wheat'); // ring 3
  put(s, 4, 8, 'Cattle'); // beyond the work radius (still unowned: only owned tiles are listed)
  s.terrain[idxOf(s, fromOffset(6, 4))] = 'Hills';
  return { s, a, enemy };
}

function put(s: MState, col: number, row: number, r: Resource | null) { s.resource![idxOf(s, fromOffset(col, row))] = r; }

const RELEVANT = ['OrderFailed', 'ItemBought', 'ProductionCompleted', 'TileReleased', 'TileClaimed'];
const relevant = (events: Event[]) => events.filter((e) => RELEVANT.includes(e.type));

/** The improved tiles one player can see, by tile index. */
const improved = (v: PlayerView) => v.tiles.flatMap((t, i) => (t.improvement ? [[i, t.improvement]] : []));

function start(s: MState) {
  const client = new FixtureClient();
  client.load(JSON.stringify(s));
  return client;
}

/** Resolve a turn of legal orders, go through a save, and return the improvement events. */
function turn(client: FixtureClient, orders: Turn): Event[] {
  for (const [p, own] of Object.entries(orders)) expect(client.validate(Number(p), own)).toEqual([]);
  const { events } = client.endTurn(orders);
  client.load(client.save());
  return relevant(events);
}

const option = (v: PlayerView, item: ProductionItem) =>
  v.cities.find((c) => c.owner === v.me)!.detail!.options.find((o) => JSON.stringify(o.item) === JSON.stringify(item));

describe.skipIf(!available)('WASM improvement behavior', () => {
  it('lists only owned, worked, known, matching resource tiles, with their previews', () => {
    const { s } = fixture();
    const client = start(s);
    const v = client.view(0);
    const items = v.cities[0].detail!.options.filter((o) => o.item.kind === 'Improvement');
    // Wheat twice and Copper; the Iron is hidden and the Cattle is not owned.
    expect(items.map((o) => o.item)).toEqual([farm(5, 4), mine(6, 4), farm(7, 4)]);
    expect(option(v, farm(5, 4))!.improvement).toMatchObject({ gain: { food: 2, production: 0, gold: 0, science: 0 }, upgrade: { name: 'Irrigated Farm', tech: 'CropRotation' } });
    expect(option(v, mine(6, 4))!.improvement).toMatchObject({ gain: { gold: 2 }, upgrade: { name: 'Deep Mine' } });
    expect(option(v, farm(5, 4))).toMatchObject({ cost: 30, buy_cost: 60 });
    expect(option(v, mine(6, 4))).toMatchObject({ cost: 40, buy_cost: 80 });
    turn(client, {});
  });

  it('refuses the wrong improvement, a hidden or bare tile, and land the city does not own', () => {
    const { s, a } = fixture();
    const client = start(s);
    const wrongKind: ProductionItem = { kind: 'Improvement', improvement: 'Mine', tile: fromOffset(5, 4) };
    const hidden: ProductionItem = { kind: 'Improvement', improvement: 'Mine', tile: fromOffset(4, 6) };
    const bare = farm(3, 4);
    const unowned: ProductionItem = { kind: 'Improvement', improvement: 'Pasture', tile: fromOffset(4, 8) };
    const orders: Order[] = [wrongKind, hidden, bare, unowned, farm(5, 4)].map((item) => ({ type: 'SetProduction', city: a.id, item }));
    const errors = client.validate(0, orders);
    expect(errors).toEqual([
      'A cannot produce Mine: Wheat needs a Farm, not a Mine',
      // Nothing gives away the Iron under it.
      'A cannot produce Mine: That tile needs a Farm, not a Mine',
      'A cannot produce Farm: Requires Irrigation to build Farm',
      "A cannot produce Pasture: That tile isn't owned by A",
    ].map((message, index) => ({ index, message })));
    // Another empire's city can't improve A's tile.
    expect(client.validate(2, [{ type: 'SetProduction', city: 3, item: farm(5, 4) }]))
      .toEqual([{ index: 0, message: "Enemy cannot produce Farm: That tile isn't owned by Enemy" }]);
  });

  it('builds the improvement, yields its bonus only afterwards, and upgrades with technology', () => {
    const { s, a } = fixture();
    const base = start(s);
    const food = (v: PlayerView) => v.cities[0].detail!.yields.total.food;
    const before = food(base.view(0));
    const done = structuredClone(base.debugState());
    done.cities[0].producing = farm(5, 4);
    done.cities[0].prod = 1000;
    const d = start(done);
    const events = turn(d, {});
    expect(events).toContainEqual({ type: 'ProductionCompleted', city: a.id, owner: 0, item: farm(5, 4) });
    expect(d.view(0).tiles[idxOf(done, fromOffset(5, 4))].improvement).toEqual({ kind: 'Farm' });
    expect(d.view(0).cities[0].detail!.yields.sources.find((x) => x.label.startsWith('Resources'))!.label).toBe('Resources: Wheat (Farm)');
    expect(food(d.view(0)) - before).toBeGreaterThanOrEqual(1);
    // Only empires that see the tile see the Farm: the allied P1 does, the rival doesn't.
    expect([0, 1, 2].map((p) => improved(d.view(p)).length)).toEqual([1, 1, 0]);
    const upgraded = structuredClone(d.debugState());
    upgraded.players[0].techs = ['CropRotation' as TechId];
    const u = start(upgraded);
    expect(u.view(0).tiles[idxOf(done, fromOffset(5, 4))].improvement).toEqual({ kind: 'Farm', upgraded: true });
    expect(u.view(0).cities[0].detail!.yields.sources.find((x) => x.label.startsWith('Resources'))!.label).toBe('Resources: Wheat (Irrigated Farm)');
    turn(u, {});
  });

  it('buys an improvement, banks progress on a switch, and retains it when the tile is lost', () => {
    const { s, a } = fixture();
    const client = start(s);
    const events = turn(client, { 0: [{ type: 'BuyItem', city: a.id, item: farm(5, 4) }] });
    expect(events.some((e) => e.type === 'ItemBought')).toBe(true);
    expect(client.view(0).tiles[idxOf(s, fromOffset(5, 4))].improvement).toEqual({ kind: 'Farm' });

    const bank = structuredClone(client.debugState());
    bank.cities[0].producing = mine(6, 4);
    bank.cities[0].prod = 12;
    const b = start(bank);
    turn(b, { 0: [{ type: 'SetProduction', city: a.id, item: SPEARMAN }] });
    expect(b.view(0).cities[0].detail!.production_banked).toEqual([{ item: mine(6, 4), progress: 12 }]);
    turn(b, { 0: [{ type: 'SetProduction', city: a.id, item: mine(6, 4) }] });

    // A released tile keeps its improvement even though its city no longer works it.
    const lose = structuredClone(client.debugState());
    lose.cities[0].population = 1;
    lose.cities[0].grownTiles = [fromOffset(5, 4)];
    lose.cities[0].tilesClaimed = 1;
    lose.cities[0].resistance = 3; // no growth this turn, so population stays at 1
    lose.cities[0].producing = farm(7, 4);
    lose.cities[0].prod = 5;
    const l = start(lose);
    const lost = turn(l, {});
    expect(lost.some((e) => e.type === 'TileReleased')).toBe(true);
    expect(l.view(0).tiles[idxOf(lose, fromOffset(5, 4))].improvement).toEqual({ kind: 'Farm' });
  });
});
