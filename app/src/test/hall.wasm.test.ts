import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { FACTIONS, UNIT_KINDS } from '../data';
import { missionTree } from '../missions/catalog';
import { missionsLaid } from '../missions/model';
import { canEnter, automaticExit } from '../diplomacy';
import { reachTiles } from '../map/reach';
import { unitsNeedingOrders } from '../orders';
import { damage } from '../combat';
import { distance, fromOffset, hexEq, neighbors, within } from '../hex';
import type { CityView, Faction, Order, ProductionItem, UnitKind } from '../types';
import { WasmClient } from '../wasmClient';
import { idxOf, productionCost, loadFixturePair, blankMap } from './fixtureEngine';
import { beginGreatDeed, scoreMissions, createState, makeStandardSetup, spawnUnit } from './fixtureEngine';
import type { MCity, MState } from './fixtureState';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;

const HALL: ProductionItem = { kind: 'Building', building: 'YamRelayStation' };
const isHall = (item: ProductionItem) => (item.kind === 'Building' || item.kind === 'Wonder') && item.building === 'YamRelayStation';
const hallItem = (c: Pick<MCity, 'pos'>): ProductionItem => ({ kind: 'Wonder', building: 'YamRelayStation', tile: neighbors(c.pos)[0] });

function fixture(first: Faction, second: Faction, turn = 1) {
  const setup = makeStandardSetup('90211', first, second, 'A', 'B');
  setup.width = setup.height = 20;
  setup.players = setup.players.slice(0, 2).map((p, team) => ({ ...p, team, is_human: true }));
  const s = createState(setup);
  s.turn = turn;
  s.units = []; s.nextUnitId = 0; s.cities = []; s.nextCityId = 0;
  blankMap(s, 'Grassland'); s.ruin.fill(0); s.owner.fill(-1); s.tileCity.fill(-1);
  for (const relation of s.diplomacy?.relations ?? []) relation.state = 'Peace';
  return s;
}

function city(s: MState, owner: number, col: number, row: number, extra: Partial<MCity> = {}) {
  const c: MCity = {
    id: ++s.nextCityId, owner, founder: owner, name: `C${s.nextCityId}`, pos: fromOffset(col, row),
    population: 2, food: 0, prod: 0, producing: null, bought: null, buildings: [],
    hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: s.cities.every((o) => o.owner !== owner), foundedTurn: 1, resistance: 0,
    ...extra,
  };
  s.cities.push(c);
  for (const h of within(c.pos, 1)) { const i = idxOf(s, h); s.owner[i] = owner; s.tileCity[i] = c.id; }
  return c;
}

function placeHall(s: MState, c: MCity, of: number) {
  const tile = neighbors(c.pos)[0];
  s.landmark ??= Array(s.terrain.length).fill(null);
  s.landmark[idxOf(s, tile)] = { building: 'YamRelayStation', city: c.id, of };
}

/** A Yam Relay Station of Mongols empire `of`, standing in a new city of `owner` (the holder). */
function hallCity(s: MState, of: number, owner: number, col: number, row: number, extra: Partial<MCity> = {}) {
  const c = city(s, owner, col, row, { buildings: ['YamRelayStation'], ...extra });
  placeHall(s, c, of);
  s.players[of].hallCity = c.id;
  return c;
}

/** Loads the scene with the mission that asks for the Yam Relay Station under way for every Mongols empire. */
const load = (s: MState) => {
  for (const p of s.players) if (p.faction === 'Mongols' && s.cities.some((c) => c.owner === p.id)) beginGreatDeed(s, p.id);
  return loadFixturePair(s, makeCore).core;
};

const cityOf = (view: { cities: CityView[] }, id: number) => view.cities.find((c) => c.id === id)!;
/** What a city's production list says about the Yam Relay Station: whether it is offered, its price and the reason it is held back. */
const listing = (view: { cities: CityView[] }, id: number) => {
  const d = cityOf(view, id).detail!;
  return { options: d.options.filter((o) => isHall(o.item)), unavailable: d.unavailable.filter((o) => isHall(o.item)) };
};
const hallOrders = (city: Pick<MCity, 'id' | 'pos'>): Order[] => [{ type: 'SetProduction', city: city.id, item: hallItem(city) }];

describe.skipIf(!available)('Yam Relay Station and the Mongols goal: WASM behavior', () => {
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ '../wasm-pkg/legatum.js');
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it('greys out Mongols Walls and upgrades with the reason', () => {
    const s = fixture('Mongols', 'India', 200);
    const home = city(s, 0, 4, 4); city(s, 1, 16, 16);
    s.players[0].techs.push('Masonry', 'Feudalism', 'Chivalry', 'Mathematics');
    s.players[0].gold = 5000;
    const core = load(s);
    for (const item of [
      { kind: 'Building', building: 'Walls' },
      { kind: 'Building', building: 'UpgradeWalls' },
    ] as ProductionItem[]) {
      const detail = cityOf(core.view(0), home.id).detail!;
      const same = (o: { item: ProductionItem }) => JSON.stringify(o.item) === JSON.stringify(item);
      expect(detail.options.filter(same)).toEqual([]);
      expect(detail.unavailable.find(same)?.reason).toContain('The Mongols never build Walls');
      for (const order of [{ type: 'SetProduction', city: home.id, item }, { type: 'BuyItem', city: home.id, item }] as Order[]) {
        expect(core.validate(0, [order])).not.toEqual([]);
      }
    }
  });

  it.each(['Spearman', 'Archer'] as UnitKind[])('does not halve a Mongols %s hit on an open city (only Walls do)', (kind) => {
    const s = fixture('Mongols', 'India');
    city(s, 0, 4, 4); const target = city(s, 1, 10, 8);
    const attacker = spawnUnit(s, 0, kind, fromOffset(kind === 'Archer' ? 8 : 9, 8), false);
    for (const relation of s.diplomacy!.relations) relation.state = 'War';
    const core = load(s);
    const order: Order = kind === 'Archer'
      ? { type: 'RangedAttack', unit: attacker.id, target: target.pos }
      : { type: 'MoveUnit', unit: attacker.id, to: target.pos };
    const b = core.endTurn({ 0: [order] });
    const hit = b.events.find((e) => e.type === 'Battle' && e.attacker === attacker.id);
    expect(hit?.type).toBe('Battle');
    if (hit?.type === 'Battle') {
      expect(hit.damage_to_defender).toBe(damage(hit.attacker_strength.total, hit.defender_strength.total, hit.attacker_roll));
      expect(cityOf(core.view(0), target.id).hp).toBe(target.hp - hit.damage_to_defender);
    }
  });

  describe('production', () => {
    it.each(FACTIONS.filter((f) => f !== 'Egypt'))('is offered to Mongols only, and says so to the others (%s)', (faction) => {
      const s = fixture(faction, faction === 'Mongols' ? 'India' : 'Mongols', 200);
      const a = city(s, 0, 4, 4); city(s, 1, 16, 16);
      s.players[0].gold = 5000;
      const core = load(s);
      const l = listing(core.view(0), a.id);
      const errors = core.validate(0, hallOrders(a));
      const buy: Order[] = [{ type: 'BuyItem', city: a.id, item: hallItem(a) }];
      if (faction === 'Mongols') {
        expect(l.options.length).toBeGreaterThan(0);
        expect(errors).toEqual([]);
        expect(core.validate(0, buy)).toEqual([]);
      } else {
        expect(l.options).toEqual([]);
        expect(core.validate(0, buy)).not.toEqual([]);
        expect(errors.map((e) => e.message)).toEqual([`${a.name} cannot produce Yam Relay Station: Only Mongols can build the Yam Relay Station`]);
      }
    });

    it('costs 600, buyable with Gold at the usual price', () => {
      const s = fixture('Mongols', 'India', 200);
      const a = city(s, 0, 4, 4); city(s, 1, 16, 16);
      s.players[0].gold = 5000;
      const core = load(s);
      const [option] = listing(core.view(0), a.id).options;
      expect(option.cost).toBe(600);
      expect(productionCost(s, 0, HALL)).toBe(600);
      expect(option.buy_cost).toBe(600 * 2);
    });

    it('no faction price modifier touches it', () => {
      for (const faction of ['Byzantium', 'Germany'] as const) {
        // They cannot build it; the price table the core uses for a Mongols city is the listed figure.
        const s = fixture(faction, 'Mongols', 200);
        expect(productionCost(s, 0, HALL)).toBe(600);
      }
    });

    it('says why not: it stands, it stands in a captured city, it is being built or queued elsewhere, and a razed Hall can be rebuilt', () => {
      const cases: { name: string; build: (s: MState) => void; reason: string | null }[] = [
        { name: 'it stands in your other city', build: (s) => { hallCity(s, 0, 0, 4, 10); }, reason: 'The Yam Relay Station already stands in C2' },
        { name: 'a rival captured its city', build: (s) => { hallCity(s, 0, 1, 14, 14); }, reason: 'The Yam Relay Station stands in C2; retake the city instead' },
        { name: 'it is being built in another city', build: (s) => { city(s, 0, 4, 12, { producing: HALL }); }, reason: 'The Yam Relay Station is already being built in C2' },
        { name: 'it is queued in another city', build: (s) => { city(s, 0, 4, 12, { producing: { kind: 'Unit', unit: 'Spearman' }, productionQueue: [HALL] }); }, reason: 'The Yam Relay Station is already being built in C2' },
        { name: 'it was razed: the stale city id points at nothing', build: (s) => { s.players[0].hallCity = 99; }, reason: null },
        { name: 'its city no longer holds the building', build: (s) => { const c = city(s, 0, 4, 12); s.players[0].hallCity = c.id; }, reason: null },
      ];
      for (const c of cases) {
        const s = fixture('Mongols', 'India');
        const a = city(s, 0, 4, 4);
        c.build(s);
        city(s, 1, 17, 17);
        const core = load(s);
        const l = listing(core.view(0), a.id);
        if (c.reason) {
          expect(l.options, c.name).toEqual([]);
          expect(core.validate(0, hallOrders(a)).map((e) => e.message), c.name).toEqual([`${a.name} cannot produce Yam Relay Station: ${c.reason}`]);
        } else {
          expect(l.options.length, c.name).toBeGreaterThan(0);
          expect(core.validate(0, hallOrders(a)), c.name).toEqual([]);
        }
      }
    });

    it('a Hall already in the city is not offered again', () => {
      const s = fixture('Mongols', 'India');
      const a = hallCity(s, 0, 0, 4, 4); city(s, 1, 16, 16);
      const core = load(s);
      expect(core.validate(0, hallOrders(a))).not.toEqual([]);
    });
  });

  describe('completion and capture', () => {
    it('completes into hall_city: the Hall is public and the owner meter says where it stands', () => {
      const s = fixture('Mongols', 'India');
      const a = city(s, 0, 4, 4); a.producing = hallItem(a);
      a.prod = productionCost(s, 0, HALL);
      city(s, 1, 16, 16);
      const core = load(s);
      expect(core.view(0).faction_goal).toMatchObject({ value: 0, target: 1, label: 'The Yam Relay Station is not built', live: false, done: false });
      expect(core.view(1).courier_halls ?? []).toEqual([]);
      const y = core.endTurn({});
      expect(y.events.some((e) => e.type === 'ProductionCompleted')).toBe(true);
      for (const p of [0, 1]) {
        expect(core.view(p).courier_halls).toMatchObject([{ of: 0, holder: 0, city: a.id }]);
      }
      expect(core.view(0).faction_goal).toMatchObject({ value: 1, target: 1, label: `The Yam Relay Station stands in ${a.name}` });
    });

    it('buying it with Gold completes it the next turn', () => {
      const s = fixture('Mongols', 'India', 200);
      const a = city(s, 0, 4, 4); a.producing = hallItem(a); city(s, 1, 16, 16);
      s.players[0].gold = 5000;
      const core = load(s);
      const buy: Order[] = [{ type: 'BuyItem', city: a.id, item: hallItem(a) }];
      expect(core.validate(0, buy)).toEqual([]);
      const y = core.endTurn({ 0: buy });
      expect(y.events).toContainEqual(expect.objectContaining({ type: 'ProductionCompleted', city: a.id }));
      expect(cityOf(core.view(0), a.id).detail!.buildings).toContain('YamRelayStation');
      expect(core.view(1).courier_halls).toHaveLength(1);
    });

    it('a rival captures the Hall city by taking it, and the Mongols cannot build another', () => {
      const s = fixture('Mongols', 'India');
      city(s, 0, 4, 4);
      const hall = hallCity(s, 0, 0, 10, 10); hall.hp = 0;
      city(s, 1, 16, 16);
      for (const relation of s.diplomacy!.relations) relation.state = 'War';
      const spearman = spawnUnit(s, 1, 'Spearman', fromOffset(9, 10), false);
      const core = load(s);
      const capture: Order[] = [{ type: 'MoveUnit', unit: spearman.id, to: hall.pos }];
      const b = core.endTurn({ 1: capture });
      expect(b.events.some((e) => e.type === 'CityCaptured')).toBe(true);
      for (const p of [0, 1]) {
        expect(core.view(p).courier_halls).toMatchObject([{ of: 0, holder: 1, city: hall.id }]);
      }
      expect(core.view(0).faction_goal).toMatchObject({ value: 0, label: `A rival holds the Yam Relay Station in ${hall.name}`, done: false });
      // The Mongols may not build another while the captured one stands.
      const own = cityOf(core.view(0), 1);
      expect(listing(core.view(0), own.id).options).toEqual([]);
      expect(core.validate(0, hallOrders({ id: own.id, pos: own.pos })).map((e) => e.message)).toEqual([
        `${own.name} cannot produce Yam Relay Station: The Yam Relay Station stands in ${hall.name}; retake the city instead`,
      ]);
    });

    it('a Celtic capture sacks the Hall: the Mongols can rebuild', () => {
      const s = fixture('Mongols', 'Celts', 200);
      const home = city(s, 0, 4, 4);
      const hall = hallCity(s, 0, 0, 10, 10); hall.hp = 0;
      city(s, 1, 16, 16);
      for (const relation of s.diplomacy!.relations) relation.state = 'War';
      const celts = spawnUnit(s, 1, 'Spearman', fromOffset(9, 10), false);
      s.players[0].gold = 5000;
      const core = load(s);
      const capture: Order[] = [{ type: 'MoveUnit', unit: celts.id, to: hall.pos }];
      const b = core.endTurn({ 1: capture });
      expect(b.events.some((e) => e.type === 'CityRazed')).toBe(true);
      for (const p of [0, 1]) {
        expect(core.view(p).courier_halls ?? []).toEqual([]);
      }
      expect(core.view(0).faction_goal).toMatchObject({ value: 0, label: 'The Yam Relay Station is not built', done: false });
      // Rebuild: offered again, bought, and it stands again.
      expect(listing(core.view(0), home.id).options.length).toBeGreaterThan(0);
      const rebuild: Order[] = [{ type: 'SetProduction', city: home.id, item: hallItem(home) }, { type: 'BuyItem', city: home.id, item: hallItem(home) }];
      expect(core.validate(0, rebuild)).toEqual([]);
      core.endTurn({ 0: rebuild });
      expect(core.view(0).courier_halls).toMatchObject([{ of: 0, holder: 0, city: home.id }]);
    });

    it('two Mongols empires each have their own Hall; one empire can hold both', () => {
      const s = fixture('Mongols', 'Mongols');
      city(s, 0, 4, 4);
      const h0 = hallCity(s, 0, 1, 12, 12);
      const h1 = hallCity(s, 1, 1, 16, 4);
      const core = load(s);
      core.endTurn({});
      for (const p of [0, 1]) expect(core.view(p).courier_halls).toMatchObject([{ of: 0, holder: 1, city: h0.id }, { of: 1, holder: 1, city: h1.id }]);
    });
  });

  describe('the Station leaves borders closed', () => {
    it('starts the Station and walks out of foreign land on the same turn', () => {
      const s = fixture('Mongols', 'India', 200);
      city(s, 0, 4, 4);
      const home = city(s, 0, 12, 4, { population: 8 });
      const rival = city(s, 1, 16, 16);
      const scout = spawnUnit(s, 0, 'Scout', neighbors(rival.pos)[0]!, false);
      const { chapter, route } = missionTree('Mongols')!.missions.find((m) => m.great_deed !== undefined)!;
      scoreMissions(s, 0, 2 * (chapter - 1));
      s.world_age = chapter + 1;
      const { core } = loadFixturePair(s, makeCore);
      const view = core.view(0);
      const begin: Order = { type: 'PursueMission', chapter, route, city: home.id };
      const laid = missionsLaid(view, [begin]);
      const item = listing(laid, home.id).options[0]!.item;
      const orders: Order[] = [begin, { type: 'SetProduction', city: home.id, item }];
      const unit = laid.units.find((u) => u.id === scout.id)!;
      const exit = automaticExit(laid, unit)!;
      expect(exit).toEqual(view.units.find((u) => u.id === scout.id)!.exit_path);
      expect(exit).toHaveLength(1);
      expect(core.validate(0, orders)).toEqual([]);
      core.endTurn({ 0: orders, 1: [] });
      const after = core.view(0);
      expect(cityOf(after, home.id).detail!.producing).toEqual(item);
      expect(after.units.find((u) => u.id === scout.id)!.pos).toEqual(exit[0]);
      expect(canEnter(core.view(1), 'Scout', 0)).toBe(false);
    });

    /** Player 0 holds a city with (or without) a Yam Relay Station of the Mongols empire; a unit of player 1 stands two hexes outside it and is told to step one hex in. */
    function crossing(holder: 'Mongols' | 'India', kind: UnitKind, hall: boolean) {
      const mover = holder === 'Mongols' ? 'India' : 'Mongols';
      const s = fixture(holder, mover);
      const home = city(s, 0, 10, 10, { buildings: hall ? ['YamRelayStation'] : [] });
      if (hall) placeHall(s, home, 0);
      city(s, 0, 3, 3); city(s, 1, 16, 16);
      if (hall) s.players[holder === 'Mongols' ? 0 : 1].hallCity = home.id;
      const target = neighbors(home.pos)[0];
      const start = neighbors(target).find((h) => distance(h, home.pos) === 2)!;
      const unit = spawnUnit(s, 1, kind, start, false);
      return { s, unit, target };
    }
    const MOVERS = UNIT_KINDS;

    function cross(holder: 'Mongols' | 'India', kind: UnitKind, hall: boolean) {
      const { s, unit, target } = crossing(holder, kind, hall);
      const core = load(s);
      const order: Order[] = [{ type: 'MoveUnit', unit: unit.id, to: target }];
      const allowed = core.validate(1, order).length === 0;
      core.endTurn({ 1: order });
      const entered = hexEq(core.view(1).units.find((u) => u.id === unit.id)!.pos, target);
      // The view-side rule (diplomacy.canEnter) agrees with what the core did.
      // The core refuses a move order into closed land up front.
      expect(allowed, `${kind} hall=${hall}`).toBe(entered);
      expect(canEnter(core.view(1), kind, 0), `view ${kind} hall=${hall}`).toBe(entered);
      return entered;
    }

    it.each(MOVERS)('%s: an Indian unit stays outside Mongol land with or without a Station', (kind) => {
      expect(cross('Mongols', kind, false)).toBe(false);
      expect(cross('Mongols', kind, true)).toBe(false);
    });

    it.each(MOVERS)('%s: a Mongol unit stays outside Indian land with or without a Station', (kind) => {
      expect(cross('India', kind, false)).toBe(false);
      expect(cross('India', kind, true)).toBe(false);
    });

    it('shows the Scout a legal exit, excludes the way back and lets a trapped unit wait', () => {
      for (const trapped of [false, true]) {
        const { s, unit, target } = crossing('Mongols', 'Scout', true);
        unit.pos = target;
        if (trapped) for (const h of neighbors(target)) spawnUnit(s, 0, 'Spearman', h, false);
        const core = load(s);
        const v = core.view(1), scout = v.units.find((u) => u.id === unit.id)!;
        const stops = reachTiles(v, scout);
        expect(unitsNeedingOrders(v, []).some((u) => u.id === scout.id)).toBe(!trapped);
        expect(scout.exit_path).toBeDefined();
        expect(stops.size === 0).toBe(trapped);
        for (const h of neighbors(target)) {
          const order: Order = { type: 'MoveUnit', unit: unit.id, to: h };
          expect(stops.has(idxOf(s, h))).toBe(core.validate(1, [order]).length === 0);
        }
        const to = scout.exit_path?.at(-1) ?? target;
        core.endTurn({});
        expect(core.view(1).units.find((u) => u.id === unit.id)?.pos).toEqual(to);
      }
    });

    it('a captured Station leaves both borders closed', () => {
      const s = fixture('Mongols', 'India');
      city(s, 0, 3, 3);
      const hall = hallCity(s, 0, 1, 14, 14);
      const core = load(s);
      const v = core.view(1);
      expect(canEnter(v, 'Spearman', 0)).toBe(false);
      expect(canEnter(v, 'Spearman', 1)).toBe(true);
      const w = core.view(0);
      expect(canEnter(w, 'Spearman', 0)).toBe(true);
      expect(canEnter(w, 'Spearman', 1)).toBe(false);
      expect(w.courier_halls).toMatchObject([{ of: 0, holder: 1, city: hall.id }]);
    });
  });
});
