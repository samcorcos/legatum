// Eras, the strict research gate and the arrival schedule in the WASM core.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { researchCatalog } from '../ui/eraResearch';
import { TECHS, TECH_ERA, treeTechs, unitStatsFor } from '../data';
import type { BuildingKind, Order, TechId } from '../types';
import { fromOffset, within } from '../hex';
import { WasmClient } from '../wasmClient';
import { coreFixture } from './coreFixture';
import { freeStock } from '../stockpile';
import { pendingSpend } from '../ui/productionPurchases';
import { idxOf, refreshVision, blankMap } from './fixtureEngine';
import { createState, makeStandardSetup, spawnUnit } from './fixtureEngine';
import type { MCity, MState } from './fixtureState';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;

function fixture() {
  const setup = makeStandardSetup('73532', 'Athens', 'Celts', 'A', 'B');
  setup.width = setup.height = 30;
  setup.barbarians = false;
  setup.players = setup.players.slice(0, 3).map((p, team) => ({ ...p, team, is_human: true }));
  const s = createState(setup);
  delete (s as Partial<MState>).diplomacy;
  s.units = []; s.nextUnitId = 0; s.cities = []; s.nextCityId = 0;
  blankMap(s, 'Grassland'); s.ruin.fill(0); s.owner.fill(-1); s.tileCity.fill(-1);
  for (const p of s.players) p.gold = 500;
  return s;
}

function city(s: MState, owner: number, col: number, row: number, population: number, buildings: BuildingKind[], capital = false) {
  const c: MCity = {
    id: ++s.nextCityId, owner, founder: owner, name: `C${s.nextCityId}`, pos: fromOffset(col, row),
    population, food: 0, prod: 5, producing: null, bought: null, buildings,
    hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: capital, foundedTurn: 1, resistance: 0,
  };
  s.cities.push(c);
  for (const h of within(c.pos, 1)) { const i = idxOf(s, h); s.owner[i] = owner; s.tileCity[i] = c.id; }
  return c;
}

function load(s: MState) {
  refreshVision(s);
  const core = makeCore(); core.load(coreFixture(s));
  return core;
}


describe.skipIf(!available)('eras: core behavior', () => {
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ '../wasm-pkg/legatum.js');
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it('the research view, catalog and schedule agree with each other', () => {
    const s = fixture();
    city(s, 0, 5, 5, 4, ['Workshop', 'Library'], true);
    city(s, 0, 12, 5, 2, ['Granary']);
    city(s, 1, 22, 22, 3, [], true);
    spawnUnit(s, 0, 'Spearman', fromOffset(6, 7), false);
    spawnUnit(s, 0, 'Spearman', fromOffset(7, 7), false);
    spawnUnit(s, 0, 'Spearman', fromOffset(8, 7), false);
    s.players[0].techs = ['Irrigation', 'BronzeWorking'];
    s.players[0].science = 17;
    s.players[0].research = 'Currency'; s.players[0].research_queue = ['Currency', 'Writing'];
    s.players[1].techs = ['Irrigation', 'BronzeWorking', 'Currency'];
    s.eraFirsts = { 1: 1 };
    const core = load(s);
    for (const p of [0, 1]) {
      const { research: r, players } = core.view(p), known = s.players[p].techs;
      // Both know only Ancient technologies, so both are still in that era.
      expect(r).toMatchObject({ era: 0, era_name: 'Ancient', era_total: 6, era_known: known.length, era_firsts: [[1, 1]] });
      expect(r.known.filter((t) => TECHS.includes(t))).toEqual(known);
      expect(players.slice(0, 2).map((x) => x.era)).toEqual([1, 1]); // the public era counts from 1
      for (const o of researchCatalog(r)) {
        expect(o.era, o.tech).toBe(TECH_ERA[o.tech]);
        expect(o.cost.parts.reduce((n, [, v]) => n + v, 0), o.tech).toBe(o.cost.total);
        expect(o.known_by, o.tech).toBe(s.players.filter((x) => x.id !== p && x.techs.includes(o.tech)).length);
        if (known.includes(o.tech)) expect(o.researchable, o.tech).toBe(false);
      }
      expect(r.catalog.map((o) => o.tech).filter((t) => TECHS.includes(t)).sort()).toEqual([...TECHS].sort());
      expect(r.available.map((o) => o.tech)).toEqual(r.catalog.filter((o) => o.researchable).map((o) => o.tech));
      // The schedule is the queue, priced as the catalog prices it, and it arrives in order.
      expect(r.schedule.map((x) => x.tech)).toEqual(r.queue ?? []);
      for (const x of r.schedule) {
        expect(x.cost).toBe(r.catalog.find((o) => o.tech === x.tech)!.cost.total);
        expect(x.arrival_turn).toBe(s.turn + x.turns!);
      }
      expect([r.cost ?? null, r.turns_left ?? null]).toEqual([r.schedule[0]?.cost ?? null, r.schedule[0]?.turns ?? null]);
    }
  });

  it('refuses research orders and says why', () => {
    const s = fixture();
    city(s, 0, 5, 5, 3, [], true); city(s, 1, 22, 22, 3, [], true);
    s.players[0].techs = ['Irrigation'];
    const core = load(s);
    const orders: [Order, string[]][] = [
      [{ type: 'SetResearch', tech: 'Mathematics' }, ['Mathematics requires Writing, Iron Working']],
      [{ type: 'SetResearch', tech: 'Irrigation' }, ['Irrigation is already researched']],
      [{ type: 'SetResearch', tech: 'Currency' }, []],
      [{ type: 'SetResearchQueue', techs: ['Currency', 'Engineering'] }, ['Engineering requires Masonry, Mathematics queued before it']],
      [{ type: 'SetResearchQueue', techs: ['Currency', 'Currency'] }, ['Currency appears more than once in the research queue']],
      [{ type: 'SetResearchQueue', techs: ['Currency', 'Writing', 'Masonry', 'BronzeWorking'] }, []],
    ];
    for (const [order, why] of orders) expect(core.validate(0, [order]).map((e) => e.message)).toEqual(why);
  });

  it('entering the next era and the first-into-era mark happen in the same turn', () => {
    const s = fixture();
    city(s, 0, 5, 5, 4, ['Library', 'Library'].slice(0, 1) as BuildingKind[], true);
    city(s, 0, 12, 5, 2, []);
    city(s, 1, 22, 22, 3, [], true);
    city(s, 2, 22, 5, 3, [], true);
    for (const p of [0, 1]) { s.players[p].techs = ['Irrigation', 'BronzeWorking', 'Masonry', 'Sailing', 'Currency']; s.players[p].science = 500; s.players[p].research = 'Writing'; s.players[p].research_queue = ['Writing']; }
    s.players[2].techs = ['Irrigation']; s.players[2].research = 'Masonry'; s.players[2].research_queue = ['Masonry'];
    const core = load(s);
    const { events, events_by_player } = core.endTurn({});
    // `EraEntered` counts eras from 1, so 2 is Classical; the view counts from 0.
    const entered = events.flatMap((e) => (e.type === 'EraEntered' && e.era === 2 ? [e] : []));
    expect(entered.map((e) => e.player).sort()).toEqual([0, 1]);
    expect(entered.filter((e) => e.first)).toHaveLength(1);
    // The researcher hears of the technology; the third empire does not.
    for (const p of [0, 1]) {
      const learned = expect.objectContaining({ type: 'TechResearched', player: p, tech: 'Writing' });
      expect(events_by_player![p]).toContainEqual(learned);
      expect(events_by_player![2]).not.toContainEqual(learned);
      expect(core.view(p).research.era).toBe(1);
    }
    expect(core.view(2).research.era).toBe(0);
    // Both entered on the same turn: the first is drawn by seed, so either seat can hold it.
    const firsts = core.view(0).research.era_firsts;
    expect(firsts[0][1]).toBe(entered.find((e) => e.first)!.player);
    expect(firsts).toHaveLength(1);
    expect(firsts[0][0]).toBe(1);
    expect([0, 1]).toContain(firsts[0][1]);
  });

  it('Railways, Printing Press and Walls show in the city, unit and build cards', () => {
    const s = fixture();
    const c = city(s, 0, 5, 5, 5, ['Library', 'Walls', 'ResearchLab'], true);
    c.wallsLevel = 3;
    city(s, 1, 22, 22, 3, [], true);
    const spearman = spawnUnit(s, 0, 'Spearman', c.pos, false);
    s.road = new Array(s.terrain.length).fill(0); s.road[idxOf(s, c.pos)] = 64; s.roaded = true;
    s.players[0].techs = ['Irrigation', 'CodeOfLaws', 'PrintingPress', 'Railways', 'FusionPower', 'StealthTechnology', 'RecursiveAi'];
    const core = load(s);
    core.endTurn({});
    const v = core.view(0), mine = v.cities.find((x) => x.id === c.id)!;
    const line = (label: string) => mine.detail!.yields.sources.find((x) => x.label === label)?.yields;
    expect(line('Printing Press')).toEqual({ food: 0, production: 0, gold: 0, science: 1 });
    // A finished building needs nothing more: with no Oil its yield stays.
    expect(line('Research Lab')!.science).toBeGreaterThan(0);
    expect(mine.detail!.yields.sources.some((x) => /idle/.test(x.label))).toBe(false);
    // Railways: two more moves for a unit that starts its turn on a road.
    expect(v.units.find((u) => u.id === spearman.id)!.moves_left).toBe(unitStatsFor('Athens', 'Spearman').moves + 2);
    // Of the build cards, only Walls says it adds city strength.
    expect(v.research.unlocks.filter((u) => u.city_strength).map((u) => u.item)).toEqual([{ kind: 'Building', building: 'Walls' }]);
    // Standing Walls sync to the owner's current era (Ancient = tier 1).
    expect(mine).toMatchObject({ walls: true, walls_level: 1 });
  });

  it('Recursive AI again and a weapon share the Microchips, as the turn’s spending shows them', () => {
    const s = fixture();
    s.setup.rule_experiments = { ...s.setup.rule_experiments, industry: true };
    const c = city(s, 0, 5, 5, 8, ['Library', 'ResearchLab', 'Factory'], true);
    city(s, 1, 22, 22, 3, [], true);
    s.players[0].techs = treeTechs(true);
    s.players[0].stock = { Microchips: 35 };
    const core = load(s);
    const v = core.view(0);
    expect(v.research.again).toMatchObject({ percent: 10, cost: 1510, microchips: 30, under_way: false });
    expect(v.research.again!.gain).toBeGreaterThan(0);
    const again: Order = { type: 'SetResearch', tech: 'RecursiveAi' };
    const drone: Order = { type: 'SetProduction', city: c.id, item: { kind: 'Unit', unit: 'CombatDrone' } };
    const free = (orders: Order[]) => freeStock(pendingSpend(v, orders).stock.find((x) => x.kind === 'Microchips')!);
    expect(core.validate(0, [again])).toEqual([]);
    expect(free([again])).toBe(5);
    for (const orders of [[again, drone], [drone, again]]) {
      expect(core.validate(0, orders).map((e) => e.index)).toEqual([1]);
      expect(free(orders)).toBe(5);
    }
    core.endTurn({ 0: [again] });
    const after = core.view(0).research;
    expect(after.again!.under_way).toBe(true);
    expect(after.current).toBe('RecursiveAi');
  });

  it('a received free-technology grant is limited to the current era', () => {
    const s = fixture();
    city(s, 0, 5, 5, 3, [], true); city(s, 1, 22, 22, 3, [], true);
    s.players[1].techs = ['Irrigation', 'BronzeWorking', 'Masonry', 'Sailing', 'Currency'];
    s.players[1].freeTechsPending = 3; s.players[1].freeTechsFrom = 0;
    const core = load(s);
    const pick = (techs: TechId[]): Order[] => [{ type: 'Action', action: { action: 'ChooseFreeTechs', techs } }];
    const messages = (techs: TechId[]) => core.validate(1, pick(techs)).map((e) => e.message);
    for (const techs of [['Mathematics'], ['Writing', 'Mathematics']] as TechId[][]) expect(messages(techs)).toEqual(['Mathematics requires Writing, Iron Working']);
    expect(messages(['Writing'])).toEqual([]);
    // The last Ancient technology, or a Classical one whose prerequisites are known.
    expect(core.view(1).actions!.free_techs).toEqual({ pending: 3, from: 0, choices: ['Writing', 'IronWorking'] });
    const { events } = core.endTurn({ 1: pick(['Writing']) });
    // `EraEntered` counts eras from 1, so 2 is Classical.
    expect(events).toContainEqual({ type: 'EraEntered', player: 1, era: 2, first: true });
    const next = core.view(1).actions!.free_techs!;
    expect(next.pending).toBe(2);
    expect(next.choices.map((t) => TECH_ERA[t])).toEqual(next.choices.map(() => 1));
    expect(TECHS.filter((t) => TECH_ERA[t] === 0)).toHaveLength(6);
  });
});
