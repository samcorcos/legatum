import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import type { Event, Order } from '../types';
import { fromOffset, within } from '../hex';
import { PROMOTION_XP } from '../promotion';
import { WasmClient } from '../wasmClient';
import { coreFixture } from './coreFixture';
import { createState, makeStandardSetup, spawnUnit, blankMap } from './fixtureEngine';
import { idxOf, productionCost, refreshVision } from './fixtureEngine';
import type { MCity, MState } from './fixtureState';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;
beforeAll(async () => {
  if (!available) return;
  const mod = await import(/* @vite-ignore */ '../wasm-pkg/legatum.js');
  await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
  makeCore = () => new WasmClient(mod.Game);
});

function fixture(): MState {
  const setup = makeStandardSetup('5300001', 'Sparta', 'Switzerland', 'Oath', 'Toll');
  setup.width = 20; setup.height = 12;
  setup.players = setup.players.slice(0, 2).map((p, id) => ({ ...p, faction: id === 0 ? 'Sparta' : 'Switzerland', team: id, is_human: true }));
  const s = createState(setup);
  s.units = []; s.cities = []; s.nextUnitId = 0; s.nextCityId = 0;
  blankMap(s, 'Grassland'); s.ruin.fill(0); s.owner.fill(-1); s.tileCity.fill(-1);
  for (const p of s.players) { p.explored.fill(1); p.gold = 100; }
  return s;
}

function city(s: MState, owner: number, col: number, row: number, pop = 3): MCity {
  const c: MCity = { id: ++s.nextCityId, owner, founder: owner, name: `City ${s.nextCityId}`,
    pos: fromOffset(col, row), population: pop, food: 0, prod: 0, producing: null, bought: null,
    buildings: [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: !s.cities.some((x) => x.owner === owner), foundedTurn: 1, resistance: 0 };
  s.cities.push(c);
  for (const h of within(c.pos, 1)) { s.owner[idxOf(s, h)] = owner; s.tileCity[idxOf(s, h)] = c.id; }
  return c;
}

function load(s: MState) {
  refreshVision(s);
  const core = makeCore(); core.load(coreFixture(s));
  return core;
}

const oathEvents = (events: Event[]) => events.filter((e) =>
  ['Battle', 'UnitDestroyed', 'UnitPromoted', 'CityCaptured', 'SpartaConquest'].includes(e.type));

describe.skipIf(!available)('Sparta WASM behavior', () => {
  it('starts every military type at level one and quotes the 50% home cost', () => {
    const s = fixture(); city(s, 0, 4, 4); city(s, 1, 14, 4);
    for (const kind of ['Spearman', 'Scout', 'Archer', 'Pikeman'] as const) spawnUnit(s, 0, kind, fromOffset(3, 4), false);
    const core = load(s), own = core.view(0).units.filter((u) => u.owner === 0);
    expect(own).toHaveLength(4);
    for (const u of own) expect([u.level, u.xp, u.xp_next], u.kind).toEqual([1, PROMOTION_XP[0], PROMOTION_XP[1]]);
    expect(productionCost(s, 0, { kind: 'Unit', unit: 'Spearman' })).toBe(80);
    expect(productionCost(s, 0, { kind: 'Unit', unit: 'Settler' })).toBe(105);
    // The build card asks the same price, and only the Settler's has Sparta's +50% line.
    const card = (client: WasmClient, unit: 'Spearman' | 'Settler') => {
      const o = client.view(0).cities.find((c) => c.owner === 0)!.detail!.options.find((x) => x.item.kind === 'Unit' && x.item.unit === unit)!;
      expect(o.buy_quote!.production.total, unit).toBe(o.cost);
      return { cost: o.cost, surcharge: o.buy_quote!.production.parts.some(([label]) => label === 'Sparta: non-military +50%') };
    };
    expect(card(core, 'Spearman')).toEqual({ cost: 80, surcharge: false });
    expect(card(core, 'Settler')).toEqual({ cost: 105, surcharge: true });
    spawnUnit(s, 0, 'Settler', fromOffset(5, 4), false);
    expect(productionCost(s, 0, { kind: 'Unit', unit: 'Settler' })).toBe(180);
    expect(card(load(s), 'Settler')).toEqual({ cost: 180, surcharge: true });
  });

  it('heals nearby regiments on capture without a Gold payout', () => {
    const s = fixture(); city(s, 0, 3, 4); const target = city(s, 1, 8, 4); city(s, 1, 14, 4);
    s.players[1].faction = s.setup.players[1].faction = 'India';
    for (const r of s.diplomacy!.relations) r.state = 'War';
    target.hp = 0; target.prod = 13;
    const attacker = spawnUnit(s, 0, 'Spearman', fromOffset(7, 4), false);
    const near = spawnUnit(s, 0, 'Spearman', fromOffset(6, 4), false); near.hp = 45;
    const nearRanged = spawnUnit(s, 0, 'Archer', fromOffset(6, 5), false); nearRanged.hp = 45;
    const far = spawnUnit(s, 0, 'Spearman', fromOffset(2, 2), false); far.hp = 55;
    const core = load(s), idle = load(s);
    const orders: Record<number, Order[]> = { 0: [{ type: 'MoveUnit', unit: attacker.id, to: target.pos }] };
    expect(oathEvents(core.endTurn(orders).events)).toEqual([
      { type: 'CityCaptured', city: target.id, from: 1, to: 0 },
      { type: 'SpartaConquest', city: target.id, player: 0, units_healed: 1 },
    ]);
    // No payout: the capture leaves no more Gold than the same turn without it.
    idle.endTurn({});
    expect(core.view(0).economy.gold).toBeLessThanOrEqual(idle.view(0).economy.gold);
    expect(core.view(0).units.find((u) => u.id === near.id)?.hp).toBe(100);
    expect(core.view(0).units.find((u) => u.id === nearRanged.id)?.hp).toBe(45 + 10); // ranged regiments do not get Sparta's melee capture heal
    expect(core.view(0).units.find((u) => u.id === far.id)?.hp).toBe(55 + 10); // a far regiment only rests: no capture heal
  });

  it('does not heal after a military kill (#2303)', () => {
    const s = fixture(); city(s, 0, 3, 4); city(s, 1, 14, 4);
    const spear = spawnUnit(s, 0, 'Spearman', fromOffset(7, 4), false);
    const enemy = spawnUnit(s, 1, 'Scout', fromOffset(8, 4), false); enemy.hp = 1;
    spear.hp = 40;
    for (const r of s.diplomacy!.relations) r.state = 'War';
    const core = load(s);
    const orders: Record<number, Order[]> = { 0: [{ type: 'MoveUnit', unit: spear.id, to: enemy.pos }] };
    const { events } = core.endTurn(orders);
    expect(events).toContainEqual(expect.objectContaining({ type: 'UnitDestroyed', unit: enemy.id }));
    const battle = events.find((e) => e.type === 'Battle')!;
    // It keeps the wounds of the fight.
    expect(battle.damage_to_attacker).toBeGreaterThan(0);
    expect(core.view(0).units.find((u) => u.id === spear.id)?.hp).toBe(40 - battle.damage_to_attacker);
  });
});
