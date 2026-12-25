// Japan's Sakoku vow through the WASM boundary: the action, what a closed country blocks (war, Alliances, tech
// diffusion), the public countdown, and holding and losing the live VP.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import type { Faction, GameAction, Order, PlayerView } from '../types';
import { fromOffset, within } from '../hex';
import { WasmClient } from '../wasmClient';
import { coreFixture } from './coreFixture';
import { idxOf, refreshVision } from './fixtureEngine';
import { createState, makeStandardSetup, spawnUnit } from './fixtureEngine';
import type { MCity, MState } from './fixtureState';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;

function fixture(factions: Faction[]) {
  const setup = makeStandardSetup('90212', factions[0], factions[1], 'A', 'B');
  setup.width = setup.height = 24;
  setup.players = factions.map((faction, team) => ({ ...(setup.players[team % 2]), faction, name: `P${team}`, team, is_human: true }));
  const s = createState(setup);
  s.units = []; s.nextUnitId = 0; s.cities = []; s.nextCityId = 0;
  s.terrain.fill('Grassland'); s.ruin.fill(0); s.owner.fill(-1); s.tileCity.fill(-1);
  s.wonder?.fill(null); s.wondersDiscovered = [];
  for (const relation of s.diplomacy?.relations ?? []) relation.state = 'Peace';
  for (const p of s.players) p.gold = 500;
  s.players[0].goalRule = 'Sakoku';
  return s;
}

function city(s: MState, owner: number, col: number, row: number, population = 3) {
  const c: MCity = {
    id: ++s.nextCityId, owner, founder: owner, name: `C${s.nextCityId}`, pos: fromOffset(col, row),
    population, food: 3, prod: 0, producing: null, bought: null, buildings: [],
    hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: s.cities.every((x) => x.owner !== owner), foundedTurn: 1, resistance: 0,
  };
  s.cities.push(c);
  for (const h of within(c.pos, 1)) { const i = idxOf(s, h); s.owner[i] = owner; s.tileCity[i] = c.id; }
  for (const h of within(c.pos, 6)) {
    if (c.grownTiles.length >= population - 1) break;
    const i = idxOf(s, h);
    if (i < 0 || s.owner[i] >= 0) continue;
    s.owner[i] = owner; s.tileCity[i] = c.id; c.grownTiles.push(h); c.tilesClaimed++;
  }
  return c;
}

function load(s: MState) {
  refreshVision(s);
  const core = makeCore(); core.load(coreFixture(s));
  return core;
}
const messages = (core: WasmClient, player: number, orders: Order[]) => core.validate(player, orders).map((e) => e.message);

const action = (a: GameAction): Order => ({ type: 'Action', action: a });
const close: Order = action({ action: 'Sakoku', close: true });
const reopen: Order = action({ action: 'Sakoku', close: false });
const goalEvents = (events: { type: string }[]) => events.filter((e) => ['FactionGoalCompleted', 'FactionGoalLost', 'SakokuClosed', 'SakokuReopened', 'OrderFailed'].includes(e.type));

/** India (0) and a Mongol (1) at Peace, each with two cities. */
function world() {
  const s = fixture(['India', 'Mongols']);
  city(s, 0, 4, 4, 5); city(s, 0, 4, 12, 4);
  city(s, 1, 18, 18, 4); city(s, 1, 18, 8, 3);
  return s;
}

describe.skipIf(!available)('Sakoku core behavior', () => {
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ '../wasm-pkg/legatum.js');
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it('shows a legacy scenario the vow and nobody else', () => {
    const core = load(world());
    const view = core.view(0).actions!.sakoku!;
    expect(view).toMatchObject({ closed: false, turns: 0, target: 30, holding: false, blocker: null });
    expect(core.view(1).actions!.sakoku ?? null).toBeNull();
    expect(core.view(0).faction_goal).toMatchObject({ value: 0, target: 30, live: true, done: false });
    // Public: the country is open.
    expect(core.view(1).players.map((p) => p.sakoku_turns ?? null)).toEqual([null, null]);
  });

  it('validates the vow: Alliance, riders, other factions', () => {
    const core = load(world());
    expect(messages(core, 0, [close])).toEqual([]);
    expect(messages(core, 1, [close])).toEqual([expect.stringContaining('Only an empire with Sakoku')]);
    expect(messages(core, 0, [reopen])).toEqual([expect.stringContaining('already open')]);
    const war: Order = { type: 'DeclareWar', against: 1, breach: false };
    // The declaration stands; the vow beside it is what is refused.
    expect(core.validate(0, [war, close])).toEqual([{ index: 1, message: expect.stringContaining("can't declare war") }]);
    const ally: Order = { type: 'ProposeTreaty', to: 1, kind: 'Alliance' };
    expect(messages(core, 0, [ally, close])).toEqual([expect.stringContaining("haven't met"), expect.stringContaining("can't join an Alliance")]);
    expect(messages(core, 0, [close, close])).toEqual(['That action is already ordered this turn']);
    // In an Alliance the vow is refused until it is left.
    const allied = world();
    for (const r of allied.diplomacy?.relations ?? []) r.state = 'Alliance';
    expect(messages(load(allied), 0, [close])).toEqual([expect.stringContaining('Leave your Alliance')]);
  });

  it('closes, blocks war and Alliances, counts publicly and holds the VP after 30 turn ends', () => {
    const core = load(world());
    expect(goalEvents(core.endTurn({ 0: [close] }).events)).toEqual([{ type: 'SakokuClosed', player: 0 }]);
    for (const me of [0, 1]) expect(core.view(me).players.map((p) => p.sakoku_turns ?? null)).toEqual([1, null]);
    // A closed country can't declare war or ally, and nobody can ally with it; the reasons agree.
    const war: Order = { type: 'DeclareWar', against: 1, breach: false };
    const ally: Order = { type: 'ProposeTreaty', to: 1, kind: 'Alliance' };
    const refused = messages(core, 0, [war, ally]);
    expect(refused).toEqual([expect.stringContaining('closed the country'), expect.stringContaining('closed the country')]);
    const toIndia: Order = { type: 'ProposeTreaty', to: 0, kind: 'Alliance' };
    expect(messages(core, 1, [toIndia])).toEqual([expect.stringContaining("haven't met")]);
    // The Diplomacy page gives the same reasons beside its buttons.
    const shown = core.view(0).diplomacy.actions.map((x) => x.blocked_reason ?? null);
    expect(shown).toEqual(expect.arrayContaining(refused));
    // The countdown: 29 more turn ends reach 30, and the VP holds then, not before.
    for (let n = 2; n <= 30; n++) {
      const { events } = core.endTurn({});
      expect(events.some((e) => e.type === 'FactionGoalCompleted')).toBe(n === 30);
      expect(core.view(0).players[0].faction_goal_done).toBe(n >= 30);
    }
    expect(core.view(0).players[0].vp_sources).toEqual([[{ kind: 'FactionGoal', of: 0 }, 2]]);
    expect(core.view(0).faction_goal).toMatchObject({ value: 30, target: 30, live: true, done: true });
    expect(core.view(0).actions!.sakoku).toMatchObject({ closed: true, turns: 30, holding: true });
  });

  it('keeps the VP while an enemy unit stands in the land', () => {
    const s = world();
    s.players[0].sakokuTurns = 30; s.players[0].factionGoalDone = true; s.players[0].factionGoalReachedBefore = true;
    // The rival is at war with India and has a Spearman on India's land.
    for (const r of s.diplomacy?.relations ?? []) r.state = 'War';
    // A tile beside India's first city, in its sight and its land.
    const inside = within(s.cities[0].pos, 1).find((h) => h.q !== s.cities[0].pos.q || h.r !== s.cities[0].pos.r)!;
    spawnUnit(s, 1, 'Spearman', inside, false);
    const core = load(s);
    expect(goalEvents(core.endTurn({}).events)).toEqual([]);
    expect(core.view(0).players[0].faction_goal_done).toBe(true);
    expect(core.view(0).faction_goal).toMatchObject({ value: 30, done: true });
    expect(core.view(0).actions!.sakoku).toMatchObject({ holding: true, turns: 31 });
  });

  it('reopening loses the VP and restarts the count', () => {
    const s = world();
    s.players[0].sakokuTurns = 33; s.players[0].factionGoalDone = true; s.players[0].factionGoalReachedBefore = true;
    const core = load(s);
    const { events } = core.endTurn({ 0: [reopen] });
    expect(events.find((e) => e.type === 'FactionGoalLost')).toMatchObject({ player: 0 });
    expect(events.find((e) => e.type === 'SakokuReopened')).toMatchObject({ player: 0, turns: 33 });
    expect(core.view(1).players[0].sakoku_turns ?? null).toBeNull();
    expect(core.view(0).players[0].faction_goal_done).toBe(false);
    expect(core.view(0).players[0].vp_sources).toEqual([]);
    core.endTurn({ 0: [close] });
    expect(core.view(1).players[0].sakoku_turns).toBe(1);
  });

  it('keeps foreign units out of a closed country at Peace, and out of research discounts', () => {
    const s = world();
    // A Mongol Scout is already barred at Peace; a closed country bars foreign units too.
    spawnUnit(s, 1, 'Scout', fromOffset(10, 4), false);
    // The rival knows a technology India could research: with the country open the price drops, closed it does not.
    const tech = load(world()).view(0).research.available[0].tech;
    s.players[1].techs = [tech];
    const open = load(s);
    const priceOf = (v: PlayerView) => v.research.available.find((t) => t.tech === tech)?.cost.total;
    const openPrice = priceOf(open.view(0));
    s.players[0].sakokuTurns = 4;
    const closed = load(s);
    const closedPrice = priceOf(closed.view(0));
    // Closed, it costs the full price; open, less, because the rival knows it.
    expect(closedPrice).toBeGreaterThan(openPrice!);
    const scout = closed.view(1).units.find((u) => u.kind === 'Scout' && u.owner === 1)!;
    const into: Order = { type: 'MoveUnit', unit: scout.id, to: s.cities[0].grownTiles[0] ?? fromOffset(5, 4) };
    expect(messages(closed, 1, [into])).toEqual([]);
    // The goal lies inside the closed land, so there is no route and the Scout stays put.
    for (let i = 0; i < 4; i++) expect(closed.endTurn({ 1: [into] }).events).toContainEqual(expect.objectContaining({ type: 'MoveBlocked', unit: scout.id, reason: 'no route to the destination' }));
    expect(closed.view(1).units.find((u) => u.id === scout.id)!.pos).toEqual(scout.pos);
    // At War the same Scout sets off: only the border stopped it.
    for (const r of s.diplomacy!.relations) r.state = 'War';
    expect(load(s).endTurn({ 1: [into] }).events).toContainEqual(expect.objectContaining({ type: 'UnitMoved', unit: scout.id }));
  });
});
