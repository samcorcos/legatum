// Map resources and stockpiles through the real WASM core: income, blockers, builds in progress, purchases,
// upgrades, resource fog, announcements, border pull and settlement scores.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { FACTIONS, TECHS } from '../data';
import { distance, fromOffset, tileIndex, within } from '../hex';
import type { Event, Order, PlayerView, ProductionItem, Resource, SupplyKind, TechId, UnitView } from '../types';
import { RESOURCE_INFO } from '../resources';
import { FixtureClient, blankMap } from './fixtureEngine';
import { idxOf } from './fixtureEngine';
import { settlementSites } from './../settlement';
import { createState, makeStandardSetup, spawnUnit } from './fixtureEngine';
import type { MCity, MState } from './fixtureState';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
type Game = {
  settlement_sites(view: string, unit: number, reserved: string): string;
  settlement_site(view: string, unit: number, q: number, r: number, reserved: string): string;
  site_blocker(view: string, q: number, r: number): string;
  new(setup: string): { view(p: number): string; free(): void };
  standard_setup(...args: string[]): string;
};
let Game: Game;

const PIKEMAN: ProductionItem = { kind: 'Unit', unit: 'Pikeman' };
const SPEARMAN: ProductionItem = { kind: 'Unit', unit: 'Spearman' };
const WALLS: ProductionItem = { kind: 'Building', building: 'Walls' };
type Turn = Record<number, Order[]>;

/** Grassland, three human empires (P0 and P1 allied), P0 knowing the first 25 techs. P0's city A owns an Iron tile with a Mine (+1 Iron a turn). `stock` is what P0 has saved. */
function fixture(stock: NonNullable<MState['players'][number]['stock']> = {}) {
  const setup = makeStandardSetup('700011', 'Athens', 'India', 'P0', 'P1');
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
  for (const p of s.players) {
    p.gold = 10_000;
    p.techs = p.id === 0 ? [...new Set<TechId>([...TECHS.slice(0, 25), 'BronzeWorking', 'Feudalism'])] : [];
    p.explored.fill(0);
  }
  s.cities = [[0, 4, 4], [0, 13, 4], [1, 4, 13], [2, 13, 13]].map(([owner, col, row], i): MCity => ({
    id: i + 1, owner, founder: owner, name: ['A', 'B', 'Ally', 'Enemy'][i], pos: fromOffset(col, row),
    population: 3, food: 0, prod: 0, producing: null, bought: null, productionQueue: [],
    buildings: [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: i !== 1, foundedTurn: 1, resistance: 0,
  }));
  s.nextCityId = s.cities.length;
  for (const c of s.cities) for (const h of within(c.pos, 1)) {
    s.owner[idxOf(s, h)] = c.owner;
    s.tileCity[idxOf(s, h)] = c.id;
  }
  s.players[0].stock = stock;
  const [a, b] = s.cities;
  const iron = fromOffset(5, 4);
  put(s, iron, 'Iron');
  mine(s, iron);
  return { s, a, b, iron };
}

const put = (s: MState, h: { q: number; r: number }, r: Resource | null) => { s.resource![idxOf(s, h)] = r; };
const mine = (s: MState, h: { q: number; r: number }, on = 1) => { (s.improved ??= s.terrain.map(() => 0))[idxOf(s, h)] = on; };
const stockOf = (v: PlayerView, kind: SupplyKind) => v.stockpiles!.find((x) => x.kind === kind)!;
const RELEVANT = ['ResourcesRevealed', 'OrderFailed', 'ItemBought', 'UnitUpgraded', 'ProductionCompleted', 'TileClaimed'];
const relevant = (events: Event[]) => events.filter((e) => RELEVANT.includes(e.type));

function start(s: MState) {
  const client = new FixtureClient();
  client.load(JSON.stringify(s));
  return client;
}

/** Resolve a turn, go through a save, and return the resource events. */
function turn(client: FixtureClient, orders: Turn): Event[] {
  const { events } = client.endTurn(orders);
  client.load(client.save());
  return relevant(events);
}

describe.skipIf(!available)('WASM resource behavior', () => {
  beforeAll(async () => {
    const path = '../wasm-pkg/legatum.js';
    const mod = await import(/* @vite-ignore */ path);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    Game = mod.Game;
  });

  const option = (v: PlayerView, city: number, unit = 'Pikeman') => v.cities.find((c) => c.id === city)!.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === unit)!;

  it('income needs the tech, the border and a Mine', () => {
    const { s, iron } = fixture();
    s.players[0].techs = s.players[0].techs.filter((t) => t !== 'IronWorking' && t !== 'Feudalism');
    let client = start(s);
    expect(stockOf(client.view(0), 'Iron')).toMatchObject({ revealed: false, held: 0 });

    s.players[0].techs.push('IronWorking');
    client = start(s);
    expect(stockOf(client.view(0), 'Iron')).toMatchObject({ revealed: true, held: 0, income: { total: 1, parts: [['Iron near A, with a Mine', 1]] } });
    // It piles up turn after turn.
    turn(client, {});
    turn(client, {});
    expect(stockOf(client.view(0), 'Iron').held).toBe(2);

    // Without the Mine it pays nothing, and says why.
    mine(s, iron, 0);
    client = start(s);
    expect(stockOf(client.view(0), 'Iron').income).toEqual({ total: 0, parts: [['Iron near A (needs a Mine)', 0]] });
    mine(s, iron);

    // A second deposit in B's territory and one outside every border.
    for (const h of [fromOffset(12, 4), fromOffset(8, 8)]) { put(s, h, 'Iron'); mine(s, h); }
    client = start(s);
    expect(stockOf(client.view(0), 'Iron').income).toEqual({ total: 2, parts: [['Iron near A, with a Mine', 1], ['Iron near B, with a Mine', 1]] });
    // Losing the first deposit stops its income, not what was saved.
    turn(client, {});
    const lost = structuredClone(client.debugState());
    lost.owner[idxOf(lost, iron)] = -1;
    lost.tileCity[idxOf(lost, iron)] = -1;
    client = start(lost);
    expect(stockOf(client.view(0), 'Iron')).toMatchObject({ held: 2, income: { total: 1 } });
  });

  it('a Pikeman starts only with 10 Iron, and the reason says when it will be ready', () => {
    const { s, a, b } = fixture({ Iron: 4 });
    let client = start(s);
    expect(option(client.view(0), a.id).supply_need).toBe('Iron');
    expect(option(client.view(0), a.id).resource_blocker).toBe('Needs 10 Iron: you have 4. +1\u00a0a\u00a0turn, ready in 6 turns.');
    const errors = client.validate(0, [{ type: 'SetProduction', city: a.id, item: PIKEMAN }, { type: 'SetProductionQueue', city: b.id, queue: [PIKEMAN, SPEARMAN] }]);
    expect(errors.map((e) => e.index)).toEqual([0, 1]);
    expect(errors[0].message).toMatch(/^A cannot start Pikeman: Needs 10 Iron: you have 4\./);

    put(s, fromOffset(5, 4), null);
    client = start(s);
    expect(option(client.view(0), a.id).resource_blocker).toBe('Needs 10 Iron: you have 4. Bring an Iron deposit inside your borders and build a Mine on it.');
  });

  it('a build in progress sets its Iron aside, gives it back when replaced, and spends it when done', () => {
    const { s, a, b } = fixture({ Iron: 12 });
    put(s, fromOffset(5, 4), null); // No income, so every change is the build's.
    let client = start(s);
    expect(option(client.view(0), a.id).resource_blocker).toBeUndefined();
    turn(client, { 0: [{ type: 'SetProduction', city: a.id, item: PIKEMAN }] });
    const v = client.view(0);
    expect(stockOf(v, 'Iron')).toMatchObject({ held: 12, set_aside: 10 });
    expect(option(v, b.id).resource_blocker).toBe('Needs 10 Iron: you have 2 free. Bring an Iron deposit inside your borders and build a Mine on it.');
    // The city's own build doesn't count against it; replacing it gives the Iron back.
    expect(option(v, a.id).resource_blocker).toBeUndefined();
    turn(client, { 0: [{ type: 'SetProduction', city: a.id, item: WALLS }, { type: 'SetProduction', city: b.id, item: PIKEMAN }] });
    expect(stockOf(client.view(0), 'Iron')).toMatchObject({ held: 12, set_aside: 10 });

    const done = structuredClone(client.debugState());
    done.cities[1].prod = 1000;
    client = start(done);
    expect(turn(client, {})).toContainEqual({ type: 'ProductionCompleted', city: b.id, owner: 0, item: PIKEMAN });
    expect(stockOf(client.view(0), 'Iron').held).toBe(2);
    expect(stockOf(client.view(0), 'Iron').set_aside ?? 0).toBe(0);
  });

  it('a queued Pikeman waits for its Iron and starts when it is there', () => {
    const { s, a } = fixture({ Iron: 2 });
    let client = start(s);
    turn(client, { 0: [{ type: 'SetProductionQueue', city: a.id, queue: [SPEARMAN, PIKEMAN] }] });
    const waiting = structuredClone(client.debugState());
    waiting.cities[0].prod = 140;
    client = start(waiting);
    expect(turn(client, {}).filter((e) => e.type === 'OrderFailed')).toEqual([
      { type: 'OrderFailed', player: 0, reason: expect.stringMatching(/^A skipped queued Pikeman: Needs 10 Iron.*; kept in queue$/) },
    ]);
    // Notified once: the next turn keeps waiting silently.
    expect(turn(client, {}).filter((e) => e.type === 'OrderFailed')).toEqual([]);
    const saved = structuredClone(client.debugState());
    saved.players[0].stock = { Iron: 10 };
    saved.cities[0].prod = 1000;
    client = start(saved);
    expect(turn(client, {})).toContainEqual(expect.objectContaining({ type: 'ProductionCompleted', item: PIKEMAN }));
  });

  it('buying a Pikeman spends 10 Iron at once, and never the Iron a build has set aside', () => {
    const { s, a, b } = fixture({ Iron: 9 });
    put(s, fromOffset(5, 4), null);
    let client = start(s);
    const buy: Order[] = [{ type: 'BuyItem', city: a.id, item: PIKEMAN }];
    expect(client.validate(0, buy)[0].message).toMatch(/Needs 10 Iron: you have 9\./);

    // B sets 10 Iron aside for its build: no city can buy a Pikeman with it, not even B.
    s.players[0].stock = { Iron: 10 };
    client = start(s);
    turn(client, { 0: [{ type: 'SetProduction', city: b.id, item: PIKEMAN }] });
    expect(client.validate(0, buy)[0].message).toMatch(/Needs 10 Iron: you have 0 free\./);
    expect(client.validate(0, [{ type: 'BuyItem', city: b.id, item: PIKEMAN }])[0].message).toMatch(/you have 0 free\./);

    const more = structuredClone(client.debugState());
    more.players[0].stock = { Iron: 20 };
    client = start(more);
    expect(client.validate(0, buy)).toEqual([]);
    turn(client, { 0: buy });
    expect(stockOf(client.view(0), 'Iron')).toMatchObject({ held: 10, set_aside: 10 });
  });

  it('Pikeman to Musketman upgrades spend Niter in list order', () => {
    const { s, a } = fixture({ Niter: 20 });
    // Rifling would make one order reach Rifleman and cost Coal instead.
    s.players[0].techs = s.players[0].techs.filter((tech) => tech !== 'Rifling');
    const u1 = spawnUnit(s, 0, 'Pikeman', fromOffset(4, 3), false);
    const u2 = spawnUnit(s, 0, 'Pikeman', fromOffset(3, 4), false);
    const u3 = spawnUnit(s, 0, 'Pikeman', fromOffset(3, 3), false);
    let client = start(s);
    const unit = (v: PlayerView, id: number) => v.units.find((u) => u.id === id)! as UnitView;
    // 20 Niter pays for two upgrades, not three.
    expect(unit(client.view(0), u1.id).upgrade_need).toBe('Niter');
    const os: Order[] = [{ type: 'UpgradeUnit', unit: u1.id }, { type: 'UpgradeUnit', unit: u2.id }, { type: 'UpgradeUnit', unit: u3.id }];
    const errors = client.validate(0, os);
    expect(errors.map((e) => e.index)).toEqual([2]);
    expect(errors[0].message).toMatch(/^upgrading to Musketman: needs 10 Niter: you have 0\./);
    // Upgrades spend their Niter before production starts.
    const late = client.validate(0, [...os.slice(0, 2), { type: 'SetProduction', city: a.id, item: { kind: 'Unit', unit: 'Musketman' } }]);
    expect(late.map((e) => e.index)).toEqual([2]);
    expect(late[0].message).toMatch(/^A cannot start Musketman: Needs 10 Niter: you have 0\./);
    turn(client, { 0: os.slice(0, 2) });
    expect(client.view(0).units.find((u) => u.id === u1.id)!.kind).toBe('Musketman');
    expect(stockOf(client.view(0), 'Niter').held).toBe(0);

    // With no Niter left the unit shows no upgrade price and the order says why.
    client = start(client.debugState());
    expect(unit(client.view(0), u3.id).upgrade_cost).toBeNull();
    expect(client.validate(0, os.slice(2))[0].message).toMatch(/^upgrading to Musketman: needs 10 Niter: you have 0\./);
  });

  it('a Bank costs Niter, never Copper', () => {
    const { s, a } = fixture({ Niter: 10 });
    a.buildings = ['Market'];
    a.population = 5;
    const client = start(s);
    const bank: Order[] = [{ type: 'SetProduction', city: a.id, item: { kind: 'Building', building: 'Bank' } }];
    expect(client.validate(0, bank)).toEqual([]);
    turn(client, { 0: bank });
    expect(stockOf(client.view(0), 'Niter')).toMatchObject({ held: 10, set_aside: 10 });
    expect(client.view(0).stockpiles!.some((row) => (row.kind as string) === 'Copper')).toBe(false);
  });

  it('shows strategic resources only to empires that know them, and remembers them in fog', () => {
    const { s } = fixture();
    put(s, fromOffset(3, 5), 'Wheat');
    put(s, fromOffset(15, 15), 'Coal');
    for (const p of s.players) p.explored.fill(1);
    s.players[0].techs = s.players[0].techs.filter((t) => t !== 'Industrialization');
    let client = start(s);
    const at = (v: PlayerView, col: number, row: number) => v.tiles[tileIndex(fromOffset(col, row), v.width, v.height)].resource ?? null;
    expect([at(client.view(0), 5, 4), at(client.view(0), 3, 5), at(client.view(0), 15, 15)]).toEqual(['Iron', 'Wheat', null]);
    expect([at(client.view(2), 5, 4), at(client.view(2), 3, 5)]).toEqual([null, 'Wheat']);
    s.players[2].techs = ['IronWorking', 'Industrialization'];
    client = start(s);
    expect([at(client.view(2), 5, 4), at(client.view(2), 15, 15)]).toEqual(['Iron', 'Coal']);
    turn(client, {});
  });

  it('announces a new source and a reveal with no deposit to its team only', () => {
    const { s } = fixture();
    const p0 = s.players[0];
    p0.techs = ['Irrigation', 'BronzeWorking', 'Masonry', 'Currency', 'Writing'];
    p0.research = 'IronWorking';
    p0.research_queue = ['IronWorking'];
    p0.science = 5000;
    let client = start(s);
    const events = turn(client, {});
    expect(events.filter((e) => e.type === 'ResourcesRevealed')).toEqual([
      { type: 'ResourcesRevealed', player: 0, resource: 'Iron', city: 1, sources: 1, supply: 1 },
    ]);
    put(s, fromOffset(5, 4), null);
    client = start(s);
    expect(turn(client, {})).toContainEqual({ type: 'ResourcesRevealed', player: 0, resource: 'Iron', city: null, sources: 0, supply: 0 });
  });

  it('growth leans toward a known deposit and its neighbours', () => {
    const { s, a } = fixture();
    const deposit = fromOffset(6, 5);
    a.population = 4; // Three claims, all by population growth.
    // How far from the deposit city A's first two claims are: it is three tiles out, so they reach for its neighbours.
    const firstTwo = (iron: Resource | null) => {
      put(s, fromOffset(5, 4), null);
      put(s, deposit, iron);
      return turn(start(s), {}).flatMap((e) => (e.type === 'TileClaimed' && e.city === a.id ? [distance(e.tile, deposit)] : [])).slice(0, 2);
    };
    expect(firstTwo('Iron')).toEqual([1, 1]);
    expect(firstTwo(null)).not.toEqual([1, 1]);
  });

  it.each(FACTIONS)('settlement scores and breakdowns count known resources for %s', (faction) => {
    // Rules 45's founded capital changes starting sight and the known land around this
    // synthetic Settler; the site-score snapshots are repinned for that opening.
    const game = new Game(Game.standard_setup('42', faction, 'India', 'A', 'B'));
    try {
      const v: PlayerView = JSON.parse(game.view(0));
      const u = v.units.find((x) => x.owner === v.me && x.kind !== 'Scout')!;
      u.pos = { ...v.cities.find((city) => city.owner === v.me && city.is_capital)!.pos };
      u.kind = 'Settler'; u.military = false;
      v.cities = []; v.city_gap_blocked = [];
      v.tiles.forEach((tile) => { if (tile.owner === v.me) tile.owner = null; });
      const near = within(u.pos, 3).map((h) => tileIndex(h, v.width, v.height)).filter((i) => i >= 0 && v.tiles[i].explored);
      near.forEach((i, k) => { if (k % 4 !== 1) return; const r = (['Iron', 'Coal', 'Wheat', 'Copper'] as Resource[])[k % 3]; v.tiles[i].resource = r; v.tiles[i].ground = r === 'Wheat' ? null : { size: 'Large', left: 90 }; });
      const expected = settlementSites(v, u, []);
      expect(JSON.parse(Game.settlement_sites(JSON.stringify(v), u.id, '[]')))
        .toEqual(expected.map(({ pos, score, quality, band, border_risk, rank, travel_turns }) => ({ pos, score, quality, band, border_risk, rank, travel_turns })));
      const strategic = expected.filter((site) => site.breakdown.some((p) => p.label.startsWith('Known strategic deposits')));
      expect(strategic.length).toBeGreaterThan(0);
      for (const site of [expected[0], strategic[0], expected.find((x) => x.rank === 1)].filter((x) => !!x)) {
        expect(JSON.parse(Game.settlement_site(JSON.stringify(v), u.id, site.pos.q, site.pos.r, '[]'))).toEqual({ ...site, rank: null });
      }
    } finally { game.free(); }
  });

  it('a generated map shows its resources, except the ones a technology still hides', () => {
    const s = createState(makeStandardSetup('4242', 'Byzantium', 'Sparta', 'A', 'B'));
    expect(s.resource!.some((r) => r === 'Iron')).toBe(true);
    for (const p of s.players) p.explored.fill(1);
    s.players[0].techs = ['BronzeWorking'];
    const shown = start(s).view(0).tiles.map((tile) => tile.resource ?? null);
    const known = (r: Resource) => { const tech = RESOURCE_INFO[r].revealedBy; return tech === null || tech === 'BronzeWorking'; };
    expect(shown).toEqual(s.resource!.map((r) => (r && known(r) ? r : null)));
  });
});
