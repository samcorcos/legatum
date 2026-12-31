// Parity of the shared Rust turn report (`crates/client/src/report`, through `Game.client_call`) with `format.ts`:
// every line's words, section, tone, weight, place, players and icon. Real turns come from the fixture saves; every event
// type is also constructed, alone and among others, since some never happen in a save. A `case` added to `format.ts`
// without a builder here, or without a line in Rust, fails.
import { currentGame } from './test/currentSave.mjs';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { BUILDING_NAME, FACTIONS, IMPROVEMENT_KINDS, TECH_NAME, UNIT_NAME } from './data';
import { contextFromViews, formatEvents, turnLines, type ReportLine } from './format';
import { distance, hexAt } from './hex';
import { CATEGORY_ICON } from './reportIcons';
import { RESOURCE_INFO } from './resources';
import type { BuildingKind, Event, Faction, Hex, MissionDrop, PlayerId, PlayerView, ProductionItem, Resource, TechId, UnitKind, Wonder } from './types';
import { WasmClient } from './wasmClient';
import { WONDER_INFO } from './wonders';

const pkg = new URL('./wasm-pkg/legatum.js', import.meta.url);
const available = existsSync(fileURLToPath(pkg));
type GameInstance = { view(player: number): string; free(): void };
type GameStatics = {
  new (setup: string): GameInstance;
  client_call(view: string, request: string): string;
  standard_setup(seed: string, f1: string, f2: string, n1: string, n2: string): string;
};
let Game: GameStatics;
let client: WasmClient;

type Type = Event['type'];
// Not Extract: some members of Event name several types.
type Of<T extends Type, E = Event> = E extends { type: infer U } ? (T extends U ? E : never) : never;
type Line = Pick<ReportLine, 'category' | 'text' | 'at' | 'players' | 'weight' | 'tone' | 'icon'>;
interface Turn { before: PlayerView | null; after: PlayerView; turns: Event[][] }

/** Compares both reports for every turn; the number of lines read. */
function compare({ before, after, turns }: Turn, label: string, seen?: Set<Type>): number {
  const rust = JSON.parse(Game.client_call(JSON.stringify(after), JSON.stringify({ m: 'report_lines', before, turns }))) as Line[][];
  const ctx = contextFromViews(before, after);
  let lines = 0;
  turns.forEach((events, i) => {
    const ts = formatEvents(events, ctx).map((l) => ({
      category: l.category, text: l.text, at: l.at ?? null, players: l.players, weight: l.weight, tone: l.tone, icon: l.icon ?? CATEGORY_ICON[l.category],
    } satisfies Line));
    expect(rust[i], `${label}, events ${JSON.stringify(events)}`).toEqual(ts);
    if (ts.length) for (const e of events) seen?.add(e.type);
    lines += ts.length;
  });
  return lines;
}

const plainSaves = new URL('../../crates/wasm/tests/fixtures/saves/', import.meta.url);
const zippedSaves = new URL('../e2e/saves/', import.meta.url);
/** Late positions whose turns the Rust report words differently, until #4591. */
const LATER = /^sim-9233-race-/;
/** Every current-rules fixture save's game. */
function saves(): { name: string; game: string }[] {
  const read = (dir: URL, end: string, text: (data: Buffer) => string) => readdirSync(fileURLToPath(dir)).filter((f) => f.endsWith(end) && !LATER.test(f))
    .map((name) => ({ name, game: (JSON.parse(text(readFileSync(fileURLToPath(new URL(name, dir))))) as { game: string }).game }));
  return [
    ...read(plainSaves, '.current.legatum', (d) => d.toString('utf8')),
    ...read(zippedSaves, '.current.legatum.gz', (d) => gunzipSync(d).toString('utf8')),
  ];
}
const living = (view: PlayerView) => view.players.filter((p) => p.alive && p.id < 64).map((p) => p.id);

/** The event types `format.ts` has a `case` for, read from its source. */
function formatCases(): Type[] {
  const source = readFileSync(fileURLToPath(new URL('./format.ts', import.meta.url)), 'utf8');
  const start = source.indexOf('function formatEventLine(');
  const body = source.slice(start, source.indexOf('\n}\n', start));
  // An event's case sits at the switch's own indent; the cases of a switch inside one sit deeper.
  const names = body.split('\n').filter((l) => /^ {4}case '/.test(l)).flatMap((l) => [...l.matchAll(/case '(\w+)':/g)].map((m) => m[1] as Type));
  return [...new Set(names)];
}

// ---- Constructed events -----------------------------------------------------------------------------------------

const BARBARIANS = 255;
const UNITS = Object.keys(UNIT_NAME) as UnitKind[];
const BUILDINGS = Object.keys(BUILDING_NAME) as BuildingKind[];
const TECHS = Object.keys(TECH_NAME) as TechId[];
const RESOURCES = Object.keys(RESOURCE_INFO) as Resource[];
const WONDERS = Object.keys(WONDER_INFO) as Wonder[];

/** Seeded choices among the things in a view, few of each, so events of one turn are about the same units and cities. */
class Chooser {
  readonly players: PlayerId[];
  readonly teams: number[];
  readonly units: { id: number; owner: PlayerId; kind: UnitKind; pos: Hex }[];
  readonly cities: { id: number; owner: PlayerId; name: string; pos: Hex }[];
  readonly tiles: Hex[];

  constructor(readonly view: PlayerView, before: PlayerView, private state: number) {
    const some = <T,>(all: T[], n: number) => [...all].sort(() => this.next() - 0.5).slice(0, n);
    this.players = view.players.map((p) => p.id);
    this.teams = [...new Set(view.players.map((p) => p.team))];
    const units = [...before.units, ...view.units];
    this.units = [...some(units.filter((u) => u.owner === view.me), 3), ...some(units.filter((u) => u.owner !== view.me), 3),
      { id: 999_999, owner: this.players[1], kind: 'Archer' as UnitKind, pos: { q: 0, r: 0 } }];
    this.cities = [...some(view.cities.filter((c) => c.owner === view.me), 2), ...some(view.cities.filter((c) => c.owner !== view.me), 2),
      { id: 999_998, owner: this.players[1], name: 'Nowhere', pos: { q: 1, r: 1 } }];
    const near = this.cities.flatMap((c) => view.tiles.map((_, i) => hexAt(i, view.width)).filter((h) => distance(h, c.pos) <= 3));
    this.tiles = [...some(near, 6), ...this.cities.map((c) => c.pos), ...this.units.map((u) => u.pos)];
  }

  next(): number {
    this.state = (this.state + 0x6d2b79f5) | 0;
    let t = Math.imul(this.state ^ (this.state >>> 15), 1 | this.state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }
  of<T>(all: readonly T[]): T { return all[Math.floor(this.next() * all.length)]; }
  int(max: number): number { return Math.floor(this.next() * (max + 1)); }
  chance(p = 0.5): boolean { return this.next() < p; }
  maybe<T>(value: T): T | undefined { return this.chance() ? value : undefined; }
  /** The viewer as often as anyone else. */
  player(barbarians = true): PlayerId {
    const roll = this.next();
    return roll < 0.4 ? this.view.me : barbarians && roll < 0.5 ? BARBARIANS : this.of(this.players);
  }
  team(): number { return this.chance(0.4) ? this.view.team : this.of(this.teams); }
  pair(): [number, number] {
    const a = this.team(), b = this.of(this.teams.filter((t) => t !== a));
    return a < b ? [a, b] : [b, a];
  }
  tile(): Hex { return { ...this.of(this.tiles) }; }
  city(): number { return this.of(this.cities).id; }
  cityName(): string { return this.of(this.cities).name; }
  unit(): number { return this.of(this.units).id; }
  kind(): UnitKind { return this.of(UNITS); }
  building(): BuildingKind { return this.of(BUILDINGS); }
  tech(): TechId { return this.of(TECHS); }
  turn(): number { return this.view.turn - 1 + this.int(1); }
  seat(): string { return this.of(this.view.players).name; }
  item(): ProductionItem {
    const roll = this.int(9);
    if (roll < 3) return { kind: 'Unit', unit: this.kind() };
    if (roll < 5) return { kind: 'Building', building: 'UpgradeWalls' };
    if (roll < 7) return { kind: 'Improvement', improvement: this.of(IMPROVEMENT_KINDS), tile: this.tile() } as ProductionItem;
    if (roll < 8) return { kind: 'Project', project: this.of(['Grow', 'Gold', 'Science', 'Food']) } as ProductionItem;
    return { kind: 'Building', building: this.chance(0.3) ? this.of(['ImperialDiwan', 'YamRelayStation'] as BuildingKind[]) : this.building() };
  }
  relation(state: 'Peace' | 'War' | 'Alliance') {
    const [a, b] = this.pair();
    const turn = this.turn();
    return {
      a, b, state, effective_turn: turn, guarantee_until: turn + 10, version: 1, war_id: state === 'War' ? 1 : null,
      security: state === 'Alliance' ? { id: 1 + this.int(3), started_turn: turn, protected_until: turn + 10 } : null,
      declarers: state === 'War' ? this.of([[a], [b], [a, b]]) : [],
    };
  }
  proposal() {
    const [a, b] = this.pair();
    const [from, to] = this.chance() ? [a, b] : [b, a];
    return {
      id: 1, kind: this.of(['Peace', 'Peace', 'Alliance', 'OpenBorders', 'Trade'] as const), from, to, proposer: this.of(this.players), created_turn: 1,
      respond_by: this.view.turn + 2, relation_version: 1, gold: this.of([0, 40, -40]), ...(this.chance() ? { required_teams: [from, to] } : {}),
      ...(this.chance(0.3) ? { settlement: { cities: [], claims: [], imposed: true } } : {}),
    };
  }
  call() {
    const [ally, team] = this.pair();
    return { id: 1, team, ally, target: this.of(this.teams), created_turn: 1, respond_by: this.view.turn + 1, alliance_version: 1, war_version: 1 };
  }
  food() { return { food: 10 + this.int(30), ...(this.chance() ? { city: this.city() } : {}) }; }
}

const breakdown = { total: 10, parts: [] };
const MOVE_REASONS = (p: Chooser): string[] => {
  const seat = p.seat();
  return [
    `blocked by ${seat}'s Scout`, 'Ranged units can\'t capture cities; move a melee unit in', `blocked by ${seat}'s Archer, which stayed put`, 'blocked by your Scout, which is fortified',
    `move stopped after 2 blocked turns: blocked by ${seat}'s Scout`, 'move stopped after 2 blocked turns: no route',
    'move stopped after 2 blocked turns: blocked at 32,18', `move stopped after 2 blocked turns: blocked by ${seat}'s Scout at 7,0`,
    'another of your units holds the city', 'enemies block the way to its target', `at Peace: ${seat}'s Pikeman`, 'at Peace: foreign city occupied',
    `outmatched: ${seat}'s Knight took the tile (27 against your -3, -2 wounded)`, `${seat}'s Horseman rode away before your Spearman reached it.`,
    `${seat}'s Scout took shelter in a city before your Archer reached it.`, 'hidden movement', '',
    'confirmed route is blocked', 'no route to the destination', 'enemy in the way', 'tile occupied', `Allied units can pass through ${p.cityName()} but can't stop there.`,
    'The Settler took shelter in the Mountains. Only Swiss units can enter.', `blocked by ${seat}'s Spearman, which stayed to attack`,
  ];
};
const ORDER_REASONS = (p: Chooser): string[] => {
  const city = p.cityName(), unit = p.unit(), seat = p.seat();
  return [
    `${city} can no longer produce Settler: Settler needs population 2 (currently 1); its 38 Production stays banked`,
    `${city} can no longer produce Bank: Requires population 6 (currently 4)`,
    `${city} can no longer produce Walls: Already built.`,
    `${city} skipped queued Pikeman: Needs 10 Iron, has 0; kept in queue`,
    `${city} skipped queued Archer: The city is full: move a unit away from the city; kept in queue`,
    `${city} skipped queued Field Cannon: Field Cannon needs population 4 (currently 2)`,
    `Settler ${unit} could not found a city: too close to ${city}`, `Unit ${unit}: no route`, `Unit ${unit} is not yours`,
    `Attack failed: unit ${unit} is out of range of Unit ${p.unit()}, not Unit 12a`, `${seat} was eliminated`, `${seat} could not pay`,
    `${seat}'s Scout and (${seat}'s Archer) are in the way`, 'Not enough Gold', `subunit ${unit} is unknown`,
  ];
};

const DROPS = ['gone', 'changed', 'yours', 'allied', 'missed', 'victor', 'fallen', 'barren'] as const satisfies readonly MissionDrop[];
/** One builder per event type: a type the app learns does not compile until it has one. */
const BUILD: { [T in Type]: (p: Chooser) => Omit<Of<T>, 'type'> } = {
  MissionBegun: (p) => ({ player: p.player(), chapter: p.of([1, 2, 5, 8]), route: p.of([1, 2]), city: p.city(), name: 'Tver', ...(p.chance() ? { asks: [p.player(), p.chance() ? { resource: 'Iron' as const, amount: 4 } : null] as [PlayerId, { resource: 'Iron'; amount: number } | null] } : {}) }),
  MissionCompleted: (p) => ({ player: p.player(), chapter: p.of([1, 2, 5, 8]), route: p.of([1, 2]), city: p.city(), name: p.chance() ? 'Tver' : '', vp: p.of([1, 2, 3]), ...(p.chance() ? { again: true } : { prize: p.of([{ kind: 'Gold', amount: 1300 }, undefined]) }) }),
  MissionTarget: (p) => ({ player: p.player(), chapter: p.of([1, 2, 5, 8]), route: p.of([1, 2]), ...(p.chance() ? { city: p.city(), name: 'Tver', owner: p.player(), why: 'found' as const } : { old: 'Kiev', why: p.of(DROPS) }) }),
  MissionCancelled: (p) => ({ player: p.player(), chapter: p.of([1, 2, 5, 8]), route: p.of([1, 2]), lost: p.of<[string, MissionDrop][]>([[['Kiev', p.of(DROPS)]], [['Kiev', p.of(DROPS)], ['Tver', p.of(DROPS)]], []]), ...(p.chance() ? { payer: [p.player(), p.of(['fallen', 'barren', 'allied'] as const)] as [PlayerId, MissionDrop] } : {}) }),
  MissionCutOff: (p) => ({ player: p.player(), chapter: p.of([1, 2, 5, 8]), route: p.of([1, 2]) }),
  MissionLost: (p) => ({ player: p.player(), chapter: p.of([1, 2, 5, 8]), route: p.of([1, 2]), name: p.chance() ? 'Tver' : '', vp: p.of([0, 2, 3]) }),
  WonderDiscovered: (p) => ({ owner: p.player(), at: p.tile(), wonder: p.of(WONDERS), ...(p.chance() ? { gold: 50, science: 0 } : { gold: 0, science: 40 }) }),
  WarSettled: (p) => {
    const row = (home: boolean) => { const legal = p.player(), holder = p.player(); return { city: p.city(), name: p.of(['Bern', 'Lyon', 'Nantes']), legal, holder, to: home ? legal : holder }; };
    return { ceded: [row(false), ...(p.chance() ? [row(false)] : [])], returned: p.chance() ? [row(true)] : [], forced: p.chance() };
  },
  ConcessionDelivered: (p) => {
    const due = p.int(6) + 1, paid = p.chance() ? due : p.int(due), gold = p.of([0, 40, 180]);
    const who = { proposal: p.int(4), from: p.player(), to: p.player() }, coins = { ...(gold ? { gold } : {}), ...(p.chance(0.3) ? { gold_due: gold + 60 } : {}) };
    const goods = { resource: p.of(['Iron', 'Niter', 'Coal'] as const), due, paid };
    return p.of([
      { ...who, ...coins, ...goods, at_once: true }, { ...who, gold: 180, at_once: true }, { ...who, ...coins, ...goods, first: true, through: 148 },
      { ...who, ...goods, through: 148 }, { ...who, ...goods, through: 148, total: p.int(118) },
    ]);
  },
  ConcessionCancelled: (p) => { const from = p.player(false), to = p.player(false); return { proposal: p.int(4), from, to, resource: p.of(['Iron', 'Coal'] as const), left: p.of([1, 2, 19, 30]), ...p.of([{}, { fallen: from }, { fallen: to }]) }; },
  ConquestsCounted: (p) => { const weight = p.of([25, 81, 100, 140]); return { team: p.view.team, conquest: { team: p.view.team, turn: p.turn(), points: 5 * weight, cities: 400, payments: 100, weight }, position: { power: 90, army: 120, cities: 100, average: 103, weight }, total: p.of([500, 1205, 560]) }; },
  WarWearied: (p) => { const [a, b] = p.pair(); return { a, b, tired: p.of([a, b]), ends_turn: 42 }; },
  TreatyActivated: (p) => ({ relation: p.relation('Alliance') }),
  TreatyEnded: (p) => {
    const [a, b] = p.pair();
    const names = p.view.players.filter((x) => x.team === p.of([a, b])).map((x) => x.name).join(' & ');
    return { treaty_id: p.int(4), a, b, effective_turn: p.turn(), reason: p.of([`${names} left the Alliance`, 'Alliance ended', 'Alliance broken', `${p.seat()} was eliminated`, 'They went to War']) };
  },
  BordersOpened: (p) => { const [a, b] = p.pair(); return { a, b, effective_turn: p.turn() }; },
  BordersClosed: (p) => {
    const [a, b] = p.pair();
    return { a, b, effective_turn: p.turn(), reason: p.of([`${p.seat()} closed the borders`, 'They went to War', 'They signed an Alliance, which includes passage', `${p.seat()} was eliminated`]) };
  },
  TreatyBreached: (p) => { const [by, w] = p.chance() ? p.pair() : p.pair().reverse(); return { treaty_id: 1, by, with: w, player: p.player(false), cost: 60, effective_turn: p.turn() }; },
  TreatyPayment: (p) => ({ player: p.player(false), gold: 60, cause: 'left the Alliance early', treaty_id: 1, effective_turn: p.turn() }),
  AllianceBetrayed: (p) => { const [by, against] = p.chance() ? p.pair() : p.pair().reverse(); return { betrayal: { by, against, turn: 5, until: 35 } }; },
  Coalition: (p) => {
    const [team, target] = p.chance() ? p.pair() : p.pair().reverse();
    return p.of([
      { target, team, change: { kind: 'Joined' as const } }, { target, team, change: { kind: 'Left' as const } }, { target, change: { kind: 'Dissolved' as const } },
      { target, change: { kind: 'Launched' as const, reason: p.of(['Strength', 'Hold', 'Attacked'] as const) } },
    ]);
  },
  WarDeclared: (p) => ({ relation: p.relation('War') }),
  WarJoined: (p) => { const relation = p.relation('War'); return { relation, team: p.of([relation.a, relation.b]), ally: p.team() }; },
  PeaceEstablished: (p) => ({ relation: p.relation('Peace') }),
  CallToArms: (p) => ({ call: p.call() }),
  CallAnswered: (p) => ({ call: p.call(), joined: p.chance(), effective_turn: p.turn() }),
  CallLapsed: (p) => ({ call: p.call(), effective_turn: p.turn(), reason: p.of(['the window passed', `${p.seat()} was eliminated`]) }),
  ProposalCreated: (p) => ({ proposal: p.proposal() }),
  ProposalAccepted: (p) => ({ proposal: p.proposal(), effective_turn: p.turn() }),
  ProposalRejected: (p) => ({ proposal: p.proposal(), effective_turn: p.turn() }),
  ProposalWithdrawn: (p) => ({ proposal: p.proposal(), effective_turn: p.turn() }),
  ProposalExpired: (p) => ({ proposal: p.proposal(), effective_turn: p.turn() }),
  ProposalInvalidated: (p) => ({ proposal: p.proposal(), effective_turn: p.turn(), reason: `${p.seat()} was eliminated` }),
  OrderSuperseded: (p) => {
    const order = { type: 'DeclareWar' as const, against: p.team(), breach: false };
    return { decision: { team: p.view.team, player: p.player(false), order, winner: p.player(false), winner_order: order, reported_turn: p.turn() } };
  },
  UnitAwakened: (p) => ({ unit: p.unit(), owner: p.player(), unit_kind: p.kind(), at: p.tile() }),
  UnitHealed: (p) => ({ unit: p.unit(), owner: p.player(), unit_kind: p.kind(), at: p.tile() }),
  HealStopped: (p) => ({ unit: p.unit(), owner: p.player(), unit_kind: p.kind(), at: p.tile() }),
  AutomationStopped: (p) => ({ unit: p.unit(), owner: p.player(), at: p.tile(), reason: p.of(['Complete', 'Threatened', 'Damaged', 'Blocked'] as const) }),
  UnitMoved: (p) => ({ unit: p.unit(), owner: p.player(), from: p.chance(0.8) ? p.tile() : null, to: p.chance(0.8) ? p.tile() : null }),
  MoveBlocked: (p) => ({ unit: p.unit(), owner: p.player(), at: p.chance(0.8) ? p.tile() : null, toward: p.chance(0.8) ? p.tile() : null, reason: p.of(MOVE_REASONS(p)) }),
  CityReinforced: (p) => ({ unit: p.unit(), owner: p.player(), unit_kind: p.kind(), city: p.city(), at: p.tile() }),
  Bounce: (p) => ({ units: [p.unit(), p.unit()], tile: p.tile() }),
  AttackPursuit: (p) => ({
    unit: p.unit(), owner: p.player(), at: p.tile(), target: p.unit(), target_owner: p.player(), target_kind: p.kind(), target_at: p.chance() ? p.tile() : null,
    outcome: p.of(['Followed', 'Attacked', 'LostSight', 'AwaitingWar', 'OutOfReach', 'ChasedOutOfSight'] as const),
  }),
  Battle: (p) => {
    const air = p.chance(0.2), dead = () => (p.chance(0.3) ? 0 : 5 + p.int(90));
    return {
      attacker: p.chance(0.9) ? p.unit() : { city: p.city() }, attacker_owner: p.player(),
      defender: p.chance(0.4) ? { kind: 'City', city: p.city(), owner: p.player() }
        : { kind: 'Unit', unit: p.unit(), owner: p.player(), unit_kind: p.chance(0.15) ? p.of(['Biplane', 'Fighter', 'JetFighter', 'StealthFighter'] as UnitKind[]) : p.kind() },
      at: p.tile(), ...(p.chance(0.8) ? { attacker_at: p.tile() } : {}), attacker_strength: breakdown, defender_strength: breakdown,
      damage_to_attacker: p.int(2) * 7, damage_to_defender: p.int(4) * 15, attacker_roll: 100, defender_roll: 100, attacker_hp_after: dead(), defender_hp_after: dead(),
      ranged: p.chance(), ...(air ? { air_strike: true } : {}), meeting: p.chance(0.15), ...(p.chance(0.15) ? { defender_leaving: true } : {}),
    };
  },
  UnitDestroyed: (p) => ({ unit: p.unit(), owner: p.player(), unit_kind: p.kind(), at: p.tile(), ...(p.chance(0.3) ? { unit_name: 'Shield of Bern' } : {}) }),
  UnitDisbanded: (p) => ({ unit: p.unit(), owner: p.player(), reason: p.of(['no Gold for its upkeep', 'Disbanded by order']) }),
  SettlerCaptured: (p) => ({ unit: p.unit(), from: p.player(), to: p.player(), at: p.tile() }),
  CityFounded: (p) => ({ city: p.city(), owner: p.player(false), name: 'Turin', at: p.tile() }),
  FlowerWars: (p) => ({ city: p.city(), owner: p.player(false), population: 5 }),
  CityGrew: (p) => ({ city: p.city(), owner: p.player(false), population: 2 + p.int(10) }),
  CityStarved: (p) => ({ city: p.city(), owner: p.player(false), population: 2 }),
  CityLiberated: (p) => ({ city: p.city(), from: p.player(), to: p.player(), at: p.tile(), ...(p.chance() ? { by: p.player() } : {}) }),
  GuardLeft: (p) => ({ unit: p.unit(), owner: p.player(false), unit_kind: p.kind(), city: p.city(), city_owner: p.player(false), at: p.tile(), lost: p.chance(0.2), why: p.of(['Relieved', 'Attacked', 'AllianceEnded'] as const) }),
  CityCaptured: (p) => ({ city: p.city(), from: p.player(), to: p.player(), ...(p.chance(0.3) ? { bounty: 120 } : {}) }),
  WallsBreached: (p) => ({ city: p.city(), owner: p.player(), ...(p.chance(0.7) ? { by: p.player() } : {}) }),
  AthensCityCaptured: (p) => ({ city: p.city(), from: p.player(false), to: p.player(false) }),
  CapitalTaken: (p) => ({ captor: p.player(false), capital: p.city(), name: 'Bern' }),
  CapitalLost: (p) => ({ player: p.player(false), capital: p.city(), name: 'Bern' }),
  GoldGiven: (p) => { const from = p.player(false); return { from, to: p.of(p.players.filter((x) => x !== from)), amount: 40 }; },
  SpartaConquest: (p) => ({ city: p.city(), player: p.player(false), units_healed: 2 }),
  CityBombarded: (p) => ({ city: p.city(), owner: p.player(), by: p.player(), at: p.tile(), population_lost: p.int(2), population_left: 1 + p.int(3), ...(p.chance() ? { overkill: 1 + p.int(1) } : {}) }),
  CityRazed: (p) => ({ city: p.city(), from: p.player(), by: p.player(), at: p.tile(), ...(p.chance() ? { sack_gold: 60 } : {}), ...(p.chance() ? { camp: p.tile() } : {}), ...p.of([{}, { ordered: true }]) }),
  CityRazeTick: (p) => ({ city: p.city(), owner: p.player(false), from: p.player(), at: p.tile(), population_left: 1 + p.int(2), ...(p.chance() ? { gold: 10 } : {}) }),
  BuildingDismantled: (p) => ({ city: p.city(), owner: p.player(false), building: p.building(), reason: 'the city was captured' }),
  ItemBought: (p) => ({ city: p.city(), owner: p.player(false), item: p.item(), gold: 120 }),
  MarketBought: (p) => { const asked = 100, short = p.chance(0.7), filled = short ? p.of([0, 80]) : asked; return { player: p.player(false), kind: p.of(['Iron', 'Machines'] as const), asked, filled, gold: filled * 12, max_gold: 1200,
    ...(short ? { short: p.of(['Limit', 'Treasury', 'Shared'] as const), ...(p.chance() ? { rivals: Array.from({ length: 1 + p.int(1) }, () => p.player(false)) } : {}), ...(p.chance() ? { unmet_rivals: true } : {}) } : {}) }; },
  MarketSold: (p) => { const short = p.chance(), filled = short ? p.of([0, 20, 29]) : 30, standing = filled ? p.of([0, 10, filled]) : 0; return { player: p.player(false), kind: 'Iron' as const, asked: 30, filled, gold: filled * 3,
    ...(standing ? { standing } : {}), ...(short ? { short: p.of(['Stock', 'Price'] as const) } : {}) }; },
  CityBought: (p) => ({ city: p.city(), buyer: p.player(false), seller: p.player(false), paid: 800 }),
  CapitalFell: (p) => ({ player: p.player(false), captor: p.player(), capital: p.city(), cities: Array.from({ length: p.int(2) }, () => p.city()) }),
  ProductionCompleted: (p) => ({ city: p.city(), owner: p.player(false), item: p.item() }),
  MegaprojectStarted: (p) => ({ city: p.city(), owner: p.player(false), building: p.building() }),
  TechResearched: (p) => ({ player: p.player(false), tech: p.tech() }),
  EraEntered: (p) => ({ player: p.player(false), era: 1 + p.int(9), first: p.chance() }),
  RecursiveAiAgain: (p) => ({ player: p.player(), percent: 20 + 10 * p.int(9) }),
  ResearchQueueAdvanced: (p) => ({ player: p.player(false), next: p.chance() ? p.tech() : null }),
  TileClaimed: (p) => ({ city: p.city(), owner: p.player(false), tile: p.tile() }),
  TileBought: (p) => ({ city: p.city(), owner: p.player(false), tile: p.tile(), gold: 55 }),
  TileBuyLost: (p) => ({ city: p.city(), owner: p.player(false), tile: p.tile(), winner: p.player(false), winner_city: p.city(), rule: p.of(['Closer', 'Larger', 'Older', 'PaidMore', 'Draw'] as const) }),
  TileReleased: (p) => ({ city: p.city(), owner: p.player(false), tile: p.tile() }),
  TilesReassigned: (p) => ({ from: p.city(), to: p.city(), owner: p.player(false), tiles: Array.from({ length: p.int(2) }, () => p.tile()) }),
  AircraftRebased: (p) => ({ plane: p.unit(), owner: p.player(false), kind: p.kind(), from: p.city(), to: p.city() }),
  RuinExplored: (p) => ({
    unit: p.unit(), owner: p.player(false), at: p.tile(),
    reward: p.of([
      { kind: 'Gold' as const, amount: 60, balance: 90, affordable: p.maybe({ city: p.city(), item: p.item(), cost: 80 }) ?? null },
      { kind: 'Science' as const, amount: 30, research: p.maybe({ tech: p.tech(), cost: 50, progress_before: 30, income: 5, turns_saved: 2, completes: p.chance() }) ?? null },
      { kind: 'Population' as const, city: p.city(), amount: 1, population: 4, yields: { food: 1, production: 1, gold: 0, science: 0 } },
      { kind: 'FreeScout' as const, unit: p.unit() },
    ]),
  }),
  GreatWorkCompleted: (p) => ({ player: p.player(false), of: p.player(false), building: p.building(), again: p.chance() }),
  GreatWorkLost: (p) => ({ player: p.player(false), of: p.player(false), building: p.building() }),
  AgeBegan: (p) => ({ era: 1 + p.int(9), first: p.player(false) }),
  TombStarted: (p) => ({ player: p.player(false), turns: p.of([0, 5, 14, 20]) }),
  TombPaused: (p) => ({ player: p.player(false), turns: 5 }),
  TombRaised: (p) => ({ player: p.player(false), city: p.city(), name: 'Memphis', at: p.tile() }),
  SignalBroadcast: (p) => ({ from: p.player(false), receivers: Array.from({ length: p.int(3) }, () => p.player(false)), techs_each: 2 }),
  RoadsLaid: (p) => ({ owner: p.player(false), city: p.city(), at: p.tile(), linked: 4 }),
  VeteranRetired: (p) => ({ player: p.player(false), unit: p.unit(), kind: p.kind(), city: p.city(), retired: 1 + p.int(2), of: 3 }),
  WildCalled: (p) => ({ player: p.player(false), camps: 1 + p.int(2) }),
  FreeTechsChosen: (p) => ({ player: p.player(false), from: p.chance() ? p.player(false) : null, techs: Array.from({ length: 1 + p.int(1) }, () => p.tech()) }),
  UnitUpgraded: (p) => ({ unit: p.unit(), owner: p.player(false), to: p.chance() ? p.of(p.units).kind : p.kind(), gold: 90 }),
  SiegeBought: (p) => ({ unit: p.unit(), owner: p.player(false), gold: p.of([0, 40]) }),
  SiegeRemoved: (p) => ({ unit: p.unit(), owner: p.player(false) }),
  BarbarianCampSpawned: (p) => ({ camp: 1, at: p.tile() }),
  BarbarianCampDiscovered: (p) => ({ camp: 1, team: p.view.team, at: p.tile() }),
  BarbarianScoutSpotted: (p) => ({ unit: p.unit(), city: p.city(), owner: p.player(false), at: p.tile() }),
  BarbarianRaidLaunched: (p) => ({ camp: 1, city: p.city(), owner: p.player(false), direction: 'north-east' }),
  CityLooted: (p) => ({ city: p.city(), owner: p.player(false), at: p.tile(), gold: p.of([0, 80]), population_lost: p.int(1) }),
  BarbarianCampCleared: (p) => ({ camp: 1, at: p.tile(), by: p.player(false), unit: p.chance(0.8) ? p.unit() : null, gold: p.of([0, 50]), ...(p.chance(0.2) ? { bombed: true } : {}), ...(p.chance(0.2) ? { food: p.food() } : {}) }),
  ResourcesRevealed: (p) => ({ player: p.player(false), resource: p.of(RESOURCES), city: p.chance() ? p.city() : null, sources: 1, supply: 2 }),
  UnitPromoted: (p) => ({ unit: p.unit(), owner: p.player(), unit_kind: p.kind(), level: 1 + p.int(3), healed: p.of([0, 20]), at: p.tile() }),
  UnitSpecialized: (p) => ({ unit: p.unit(), owner: p.player(), unit_kind: p.kind(), perk: p.of(['Vanguard', 'FieldBattery', 'Raider'] as const), at: p.tile() }),
  UnitNamed: (p) => ({ unit: p.unit(), owner: p.player(), unit_kind: p.kind(), name: 'Shield of Bern', deed: 'HeldGround', place: 'Bern', at: p.tile() }),
  TilePillaged: (p) => ({
    raider: p.player(), unit: p.unit(), unit_kind: p.kind(), owner: p.player(), city: p.chance() ? p.city() : null, at: p.tile(), improvement: p.of(IMPROVEMENT_KINDS),
    ...p.of([{ gold: 50, healed: 0 }, { gold: 0, healed: 50 }, { gold: 0, healed: 0, food: p.food() }, { gold: 0, healed: 0 }]),
  }),
  OrderFailed: (p) => ({ player: p.player(false), reason: p.of(ORDER_REASONS(p)) }),
  PlayerEliminated: (p) => ({ player: p.player(false), ...(p.chance() ? { rebels: 1 + p.int(2) } : {}) }),
  VictoryHoldStarted: (p) => ({ team: p.team(), vp: 10, target: 10, turns_needed: p.of([1, 10]) }),
  VictoryHoldBroken: (p) => ({ team: p.team(), turns_held: 3, vp: 9, target: 10 }),
  GameWon: (p) => ({
    team: p.team(), reason: p.of([
      `${p.seat()} held 10 of 10 VP for 10 turns`, `${p.seat()} has the most VP (8) at the turn limit`,
      `${p.seat()} holds the last capital: every rival's capital has fallen`, `${p.seat()} is the last team standing`, 'another way',
    ]),
  }),
  ProvinceFormed: (p) => ({ owner: p.player(false), city: p.city(), name: 'Raetia', at: p.tile() }),
  GameDrawn: () => ({ reason: 'the top teams are tied' }),
};
const TYPES = Object.keys(BUILD) as Type[];
const build = (type: Type, p: Chooser): Event => ({ type, ...BUILD[type](p) }) as Event;
/** The events lines fold together or read from one another. */
const LINKED: Type[] = ['Battle', 'Battle', 'Battle', 'Battle', 'Battle', 'UnitDestroyed', 'UnitDestroyed', 'CityCaptured', 'UnitMoved', 'UnitMoved', 'MoveBlocked', 'MoveBlocked',
  'CityRazed', 'CityBombarded', 'CityReinforced', 'UnitUpgraded', 'BarbarianScoutSpotted', 'SettlerCaptured', 'WarDeclared', 'WarJoined', 'TreatyActivated'];
const GOALS: Type[] = ['MissionCompleted', 'MissionTarget', 'MissionCancelled', 'MissionCutOff', 'MissionLost', 'CityCaptured', 'CityRazed', 'CityFounded', 'TombRaised', 'ProductionCompleted',
  'EraEntered', 'AgeBegan', 'ProposalAccepted', 'GoldGiven', 'GoldGiven', 'ConcessionDelivered'];

const copy = <T,>(value: T): T => JSON.parse(JSON.stringify(value)) as T;

/** Views a fixture seldom has: nobody met, a teammate, twin factions, an ally. */
function variants(before: PlayerView, after: PlayerView): { name: string; before: PlayerView | null; after: PlayerView }[] {
  const edit = (name: string, change: (v: PlayerView) => void) => {
    const views = { name, before: copy(before), after: copy(after) };
    change(views.before);
    change(views.after);
    return views;
  };
  const rival = after.players.find((p) => p.team !== after.team)!;
  return [
    { name: 'as played', before, after },
    { name: 'no view before', before: null, after },
    edit('nobody met', (v) => { v.diplomacy.met = []; v.diplomacy.relations = []; }),
    edit('a teammate', (v) => { v.players.find((p) => p.id === rival.id)!.team = v.team; }),
    edit('twin factions and like names', (v) => v.players.forEach((p, i) => { p.name = i === 1 ? 'AI 1' : `AI 1${i}`; p.faction = v.players[i % 2].faction; })),
    edit('an ally', (v) => {
      const [a, b] = [v.team, rival.team].sort((x, y) => x - y);
      v.diplomacy.relations = [...v.diplomacy.relations.filter((r) => r.a !== a || r.b !== b),
        { a, b, state: 'Alliance', effective_turn: 1, guarantee_until: 0, version: 1, war_id: null, declarers: [], security: { id: 1, started_turn: 1, protected_until: 11 } }];
    }),
  ];
}

describe.skipIf(!available)('the Rust turn report says what format.ts says', () => {
  const list = available ? saves() : [];
  /** Event types that gave a line, in real turns and constructed ones. */
  const seen = new Set<Type>();
  const views: { name: string; before: PlayerView; after: PlayerView }[] = [];

  beforeAll(async () => {
    const path = './wasm-pkg/legatum.js';
    const mod = await import(/* @vite-ignore */ path);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('./wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    Game = mod.Game as GameStatics;
    client = new WasmClient(mod.Game);
  });

  it('builds an event for every case in format.ts', () => {
    const cases = formatCases();
    expect(cases.length).toBeGreaterThan(100);
    expect(cases.filter((t) => !TYPES.includes(t)), 'cases with no builder in this test').toEqual([]);
  });

  for (const save of list) {
    it(`${save.name}: three real turns, or up to the game's end, read the same for every living empire`, () => {
      client.load(currentGame(save.game));
      const start = client.view(living(client.view(0))[0]);
      if (start.finished) {
        // A finished game has no turn to play: its view is for the constructed events.
        views.push({ name: save.name, before: start, after: start });
        return;
      }
      let lines = 0;
      for (let turn = 0; turn < 3; turn++) {
        const players = living(client.view(0));
        const before = new Map(players.map((p) => [p, client.view(p)]));
        const result = client.endTurn({});
        const events = result.events_by_player ?? {};
        for (const p of players) {
          const after = client.view(p);
          lines += compare({ before: before.get(p)!, after, turns: [events[p] ?? []] }, `player ${p}, turn ${turn}`);
          if (turn === 0 && p === players[0]) views.push({ name: save.name, before: before.get(p)!, after });
        }
        if (result.finished) break;
      }
      expect(lines).toBeGreaterThan(0);
    }, 300_000);
  }

  it('reads the same for constructed events of every type, alone and together', () => {
    expect(views.length, 'the real turns ran first').toBe(list.length);
    expect(views.some((v) => v.before !== v.after), 'at least one save played real turns').toBe(true);
    views.forEach((real, n) => {
      for (const { name, before, after } of variants(real.before, real.after)) {
        const p = new Chooser(after, before ?? after, 1000 + n);
        const turns: Event[][] = TYPES.flatMap((type) => Array.from({ length: 12 }, () => [build(type, p)]));
        for (const pool of [LINKED, GOALS, TYPES]) {
          for (let i = 0; i < 250; i++) turns.push(Array.from({ length: 2 + p.int(6) }, () => build(p.of(pool), p)));
        }
        compare({ before, after, turns }, `${real.name}, ${name}`, seen);
      }
    });
    expect(formatCases().filter((t) => !seen.has(t)), 'cases that never gave a line').toEqual([]);
  }, 600_000);

  it('says "you" to nobody who only watches, and takes no side', () => {
    const you = new Map<string, string>();
    views.forEach((real, n) => {
      for (const { before, after } of variants(real.before, real.after)) {
        const p = new Chooser(after, before ?? after, 5000 + n);
        const turns: Event[][] = TYPES.flatMap((type) => Array.from({ length: 12 }, () => [build(type, p)]));
        for (const pool of [LINKED, GOALS]) for (let i = 0; i < 60; i++) turns.push(Array.from({ length: 2 + p.int(6) }, () => build(p.of(pool), p)));
        for (const events of turns) {
          for (const l of turnLines(events, before, after, true)) {
            expect([l.tone, ...(l.hp ?? []).map((m) => m.tone)].every((t) => t === 'neutral'), l.text).toBe(true);
            for (const text of [l.text, ...l.details]) if (/\b(you(r|rs)?|teammate|needs orders|order it|choose next|move a|clear the camp|kill it|capture it|retake (it|its|the))\b|^at Peace: |foreign city occupied/i.test(text)) you.set(text.replace(/^.*?(?=\b(your?s?|teammate|needs orders|order it|choose next|move a|clear the camp)\b)/i, ''), `${events.map((e) => e.type)}: ${text}`);
          }
        }
      }
    });
    expect([...you.values()].slice(0, 40)).toEqual([]);
  }, 600_000);

  it('names what every technology unlocks as every faction does', () => {
    for (const faction of FACTIONS as Faction[]) {
      const game = new Game(Game.standard_setup('7', faction, faction === 'India' ? 'Rome' : 'India', 'A', 'B'));
      const view = JSON.parse(game.view(0)) as PlayerView;
      game.free();
      const lines = compare({ before: view, after: view, turns: TECHS.map((tech) => [{ type: 'TechResearched', player: view.me, tech }]) }, faction);
      expect(lines).toBe(TECHS.length);
    }
  }, 120_000);
});
