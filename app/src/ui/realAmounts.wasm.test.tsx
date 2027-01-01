// @vitest-environment happy-dom
// Every amount shown before a choice (#4879) against the turn that is then played, with the text the player reads. An amount
// means: the city's own yields with the effect less its yields without it, with nothing being built, before roads share
// or carry anything. `own` measures exactly that in the played turn.
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { treeTechs } from '../data';
import { fromOffset, hexEq, tileIndex } from '../hex';
import { SettlementDetails } from '../map/SettlementCard';
import { foundingThisTurn, reservedSettlements, settlementSite } from '../settlement';
import { FixtureClient, blankMap, createState, makeStandardSetup, refreshVision, spawnUnit } from '../test/fixtureEngine';
import type { MState } from '../test/fixtureState';
import type { BuildingKind, Faction, Hex, Order, PlayerView, TechId, Terrain, Wonder, Yields } from '../types';
import { TileCard } from './TileCard';
import { techCardUnlocks } from './techCardUnlocks';
import { YIELD_KEYS } from './yieldKeys';

const ZERO: Yields = { food: 0, production: 0, gold: 0, science: 0 };
const minus = (a: Yields, b: Yields) => Object.fromEntries(YIELD_KEYS.map((k) => [k, a[k] - b[k]])) as unknown as Yields;
const at = (col: number, row: number) => fromOffset(col, row);

interface World { faction: Faction; cities: [number, number][]; techs?: TechId[]; founders?: [number, number][]; terrain?: Terrain; wonders?: [Wonder, [number, number]][] }
/** An empire on open land, in a new game's rules; its first city is the capital. A rival lives far away. */
function world({ faction, cities, techs = [], founders = [], terrain = 'Plains', wonders = [] }: World): MState {
  const rival: Faction = faction === 'Byzantium' ? 'Athens' : 'Byzantium';
  const setup = makeStandardSetup('99327', faction, rival, 'Explorer', 'Rival');
  Object.assign(setup, { width: 40, height: 14, industry: true, rule_experiments: { ...setup.rule_experiments, industry: true } });
  setup.players = setup.players.slice(0, 2).map((p, i) => ({ ...p, team: i, is_human: i === 0, faction: [faction, rival][i]! }));
  const s = createState(setup);
  s.units = []; s.cities = []; s.nextUnitId = 0; s.nextCityId = 0;
  blankMap(s, 'Ocean'); s.ruin.fill(0); s.wonder = s.terrain.map(() => null); s.resource?.fill(null); s.owner.fill(-1); s.tileCity.fill(-1);
  for (let row = 1; row <= 12; row++) for (let col = 1; col <= 38; col++) s.terrain[row * s.width + col] = terrain;
  for (const [wonder, [col, row]] of wonders) s.wonder[tileIndex(at(col, row), s.width, s.height)] = wonder;
  for (const p of s.players) { p.explored.fill(1); p.gold = 2000; }
  // Founded a few at a time, so that the first is the capital.
  let f = s;
  for (const [i, [col, row]] of cities.entries()) {
    spawnUnit(f, 0, 'Settler', at(col, row), false);
    if (!i) spawnUnit(f, 1, 'Settler', at(36, 6), false);
    f = turn(f, f.units.filter((u) => u.kind === 'Settler').map((u) => [u.owner, { type: 'FoundCity', unit: u.id }]));
  }
  f.players[0].techs = [...new Set([...f.players[0].techs, ...techs])];
  for (const [col, row] of founders) spawnUnit(f, 0, 'Settler', at(col, row), false);
  f.units = f.units.filter((u) => u.owner === 0);
  refreshVision(f);
  for (const p of f.players) p.explored.fill(1);
  return f;
}
function load(f: MState): FixtureClient { const c = new FixtureClient(); c.load(JSON.stringify(f)); return c; }
function turn(f: MState, orders: [number, Order][]): MState {
  const c = load(f);
  c.endTurn(Object.fromEntries([0, 1].map((p) => [p, orders.filter(([o]) => o === p).map(([, order]) => order)])));
  return c.debugState();
}
const cityAt = (f: MState, pos: Hex) => f.cities.find((c) => hexEq(c.pos, pos))!;

/** The city's own yields, as every amount counts them, after `change`. */
function own(f: MState, pos: Hex, change: (f: MState) => void = () => {}): Yields {
  const s = structuredClone(f), city = cityAt(s, pos);
  city.producing = null; city.productionQueue = [];
  (city as { governor_pick?: unknown }).governor_pick = undefined;
  (s.players[0] as { science_conversion?: string }).science_conversion = 'Gold';
  s.roaded = false; s.road?.fill(0);
  change(s);
  return load(s).view(0).cities.find((c) => hexEq(c.pos, pos))!.detail!.yields.total;
}
const rule = (off: string) => (f: MState) => { const r = f.setup.rule_experiments as { faction_rules_off?: string[] }; r.faction_rules_off = [...(r.faction_rules_off ?? []), off]; };
const noWonder = (f: MState) => { f.wonder!.fill(null); };
const unknow = (tech: TechId) => (f: MState) => { f.players[0].techs = f.players[0].techs.filter((t) => t !== tech); };
/** The effect in the played turn. */
const effect = (f: MState, pos: Hex, without: (f: MState) => void) => minus(own(f, pos), own(f, pos, without));

const textOf = (node: React.ReactElement, selector: string): string | undefined => {
  const host = document.createElement('div'); host.innerHTML = renderToStaticMarkup(node);
  return host.querySelector(selector)?.textContent?.replace(/\s+/g, ' ').trim();
};
/** What the Settle card says at the first founder's site, with these orders given. */
function card(view: PlayerView, pos: Hex, orders: Order[] = []) {
  const unit = view.units.find((u) => u.owner === 0 && u.kind === 'Settler' && hexEq(u.pos, pos))!;
  const site = settlementSite(view, unit, pos, reservedSettlements(view, unit.id, orders), foundingThisTurn(view, unit.id, orders))!;
  const node = <SettlementDetails site={site} faction={view.players[0].faction} />;
  return { unit, founding: site.founding, network: textOf(node, '[data-settle-line="network"]'), corruption: textOf(node, '[data-settle-line="corruption"]'), wonder: textOf(node, '[data-testid="settle-wonders"] li') };
}
const word = { food: 'Food', production: 'Production', gold: 'Gold', science: 'Science' } as const;
const phrase = (y: Yields, sign: string) => YIELD_KEYS.filter((k) => y[k]).map((k) => `${sign}${Math.abs(y[k])} ${word[k]}`).join(', ');
const allTechs = (without: TechId[] = []) => treeTechs(true).filter((t: TechId) => !without.includes(t));

describe('an amount shown before a choice is what the played turn adds', () => {
  it.each([13, 14])('India’s sixth city, %i tiles out, which a governor runs', (tiles) => {
    const pos = at(4 + tiles, 4);
    const f = world({ faction: 'India', cities: [[4, 4], [8, 4], [4, 8], [8, 8], [12, 8]], techs: ['CodeOfLaws'], founders: [[4 + tiles, 4]] });
    const said = card(load(f).view(0), pos);
    const next = turn(f, [[0, { type: 'FoundCity', unit: said.unit.id }]]);
    expect(next.players[0]).toMatchObject({ provinces: { provinces: [{ cities: [cityAt(next, pos).id] }] } });
    const lost = effect(next, pos, rule('india_corruption'));
    expect(said.founding!.corruption!.yields).toEqual(minus(ZERO, lost));
    expect(said.corruption).toBe(`Corruption ${tiles} tiles from the capital: ${phrase(lost, '−')} at first`);
  });

  it('Egypt at Victoria Falls: surplus Food builds, and the Royal Tomb leaves only the percentage', () => {
    const f = world({ faction: 'Egypt', cities: [[4, 4], [8, 4], [4, 8], [8, 8], [12, 8]], founders: [[16, 4]], terrain: 'Grassland', wonders: [['VictoriaFalls', [17, 4]]] });
    const pos = at(16, 4), said = card(load(f).view(0), pos);
    const next = turn(f, [[0, { type: 'FoundCity', unit: said.unit.id }]]);
    Object.assign(cityAt(next, pos), { producing: { kind: 'Project', project: 'Grow' }, governor_pick: { kind: 'Project', project: 'Grow' } });
    const gain = effect(next, pos, noWonder);
    expect(gain.food).toBeGreaterThan(0);
    expect(said.founding!.wonders).toEqual([['VictoriaFalls', gain]]);
    expect(said.wonder).toBe(`Victoria Falls 1 tile away: +25% Food (+${gain.food} at first). Surplus Food builds.`);
    const working = structuredClone(f); working.players[0].tombWork = true;
    expect(card(load(working).view(0), pos).wonder).toBe('Victoria Falls 1 tile away: the owning city gets +25% Food');
  });

  it('Egypt’s city of 8 that eats part of the extra Food: some feeds it and the rest builds', () => {
    const f = world({ faction: 'Egypt', cities: [[4, 4]], terrain: 'Hills', wonders: [['VictoriaFalls', [6, 4]]] });
    for (const [col, row] of [[3, 4], [5, 4], [4, 3], [4, 5]] as const) f.terrain[tileIndex(at(col, row), f.width, f.height)] = 'Grassland';
    const pos = at(4, 4), tile = at(6, 4), city = cityAt(f, pos);
    Object.assign(city, { population: 8, food: 20, producing: { kind: 'Building', building: 'Granary' } });
    const view = load(f).view(0), next = turn(f, [[0, { type: 'BuyTile', city: city.id, tile }]]);
    expect(next.tileCity[tileIndex(tile, f.width, f.height)]).toBe(city.id);
    expect(cityAt(next, pos).population).toBe(8);
    const gain = effect(next, pos, noWonder);
    const yields = (s: MState) => load(s).view(0).cities.find((c) => hexEq(c.pos, pos))!.detail!.yields.total;
    const bare = structuredClone(next); noWonder(bare);
    for (const s of [next, bare]) cityAt(s, pos).producing = { kind: 'Building', building: 'Library' };
    const split = minus(yields(next), yields(bare));
    expect(gain).toEqual({ ...ZERO, food: 4 });
    expect(split).toEqual({ ...ZERO, food: 1, production: 3 });
    expect(textOf(<TileCard view={view} hex={tile} />, '[data-testid="wonder-owner"]')).toBe(`Grow a city's borders over this unclaimed tile: ${city.name} would get +${gain.food} Food from it each turn. Surplus Food builds.`);
  });

  it('two Settlers founding this turn: the network keeps its percentage, and a Settler that only moves changes nothing', () => {
    const f = world({ faction: 'India', cities: [[4, 4]], founders: [[8, 4], [12, 4]], terrain: 'Grassland' });
    const pos = at(8, 4), view = load(f).view(0), other = view.units.find((u) => hexEq(u.pos, at(12, 4)))!;
    const found: Order = { type: 'FoundCity', unit: other.id }, alone = card(view, pos), both = card(view, pos, [found]);
    expect(both.founding!.network).toEqual({ count: 1, percent: 5 });
    expect(both.network).toBe('1 existing city within 5 tiles: +5% Food and Production');
    const moves = card(view, pos, [{ type: 'MoveUnit', unit: other.id, to: at(13, 4) }]);
    expect([moves.network, moves.founding]).toEqual([alone.network, alone.founding]);
    const mine: Order = { type: 'FoundCity', unit: alone.unit.id };
    const one = effect(turn(f, [[0, mine]]), pos, rule('india_network'));
    expect(alone.founding!.network!.yields).toEqual(one);
    expect(alone.network).toBe(`1 city within 5 tiles: ${phrase(one, '+')} at first`);
    // The second city really changes it, so an amount would have been wrong.
    expect(effect(turn(f, [[0, mine], [0, found]]), pos, rule('india_network'))).not.toEqual(one);
  });

  it('a Revenue Office at the same population makes the loss smaller, so the card says "at first"', () => {
    const f = world({ faction: 'India', cities: [[4, 4]], techs: ['Currency'], founders: [[12, 4]], terrain: 'Grassland' });
    const pos = at(12, 4), said = card(load(f).view(0), pos);
    const next = turn(f, [[0, { type: 'FoundCity', unit: said.unit.id }]]), lost = effect(next, pos, rule('india_corruption'));
    expect(said.corruption).toBe(`Corruption 8 tiles from the capital: ${phrase(lost, '−')} at first`);
    cityAt(next, pos).buildings = ['Market'];
    const later = effect(next, pos, rule('india_corruption'));
    expect(cityAt(next, pos).population).toBe(1);
    expect(-later.food).toBeLessThan(-lost.food);
  });

  it('a one-population city beside a Science wonder gets a plain zero', () => {
    const f = world({ faction: 'Athens', cities: [[4, 4]], founders: [[10, 4]], wonders: [['MountFuji', [11, 4]]] });
    const pos = at(10, 4), said = card(load(f).view(0), pos);
    expect(effect(turn(f, [[0, { type: 'FoundCity', unit: said.unit.id }]]), pos, noWonder)).toEqual(ZERO);
    expect(said.wonder).toBe('Mount Fuji 1 tile away: +25% Science (no extra Science at first)');
  });

  it('a German Factory city that runs a Gold project and sends its Production away', () => {
    const f = world({ faction: 'Germany', cities: [[4, 4], [8, 4]], techs: allTechs(['RecursiveAi']), terrain: 'Hills', wonders: [['GiantsCauseway', [10, 4]]] });
    const pos = at(8, 4), city = cityAt(f, pos);
    Object.assign(city, { food: 20, buildings: ['Factory'] as BuildingKind[], producing: { kind: 'Project', project: 'Gold' } });
    Object.assign(cityAt(f, at(4, 4)), { buildings: [], producing: { kind: 'Building', building: 'Workshop' } });
    f.players[0].stock = { Steel: 50 };
    f.road = f.terrain.map((t) => (t === 'Ocean' ? 0 : 127)); f.roaded = true;
    const view = load(f).view(0);
    // The case is real: the city sends Production by road.
    expect(view.industry!.active_corridors).toMatchObject([{ from: city.id }]);
    expect(view.industry!.active_corridors![0]!.blocked_at ?? null).toBeNull();
    const ai = view.research.catalog!.find((t) => t.tech === 'RecursiveAi')!.income_change!;
    const know = structuredClone(f); know.players[0].techs.push('RecursiveAi');
    const total = f.cities.filter((c) => c.owner === 0).map((c) => effect(know, c.pos, unknow('RecursiveAi')));
    for (const y of total) expect(y).toEqual({ ...ZERO, production: y.production });
    expect(ai.map((g) => g.yields)).toEqual(total.filter((y) => y.production));
    const row = techCardUnlocks(view.research, 'RecursiveAi', 'Germany', true).find((u) => u.today);
    expect(row!.today).toBe(`+${total.reduce((n, y) => n + y.production, 0)} Production a turn with today’s cities`);
    // Buying the wonder's tile adds Production too, and no Gold.
    const tile = at(10, 4), next = turn(f, [[0, { type: 'BuyTile', city: city.id, tile }]]);
    expect(next.tileCity[tileIndex(tile, f.width, f.height)]).toBe(city.id);
    expect(cityAt(next, pos).population).toBe(city.population);
    const gain = effect(next, pos, noWonder);
    expect(gain).toEqual({ ...ZERO, production: gain.production });
    expect(textOf(<TileCard view={view} hex={tile} />, '[data-testid="wonder-owner"]')).toBe(`Grow a city's borders over this unclaimed tile: ${city.name} would get +${gain.production} Production from it each turn.`);
  });
});
