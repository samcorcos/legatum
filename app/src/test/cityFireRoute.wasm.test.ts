// The move preview names city fire (#1577): a walled enemy city shoots before anyone moves, so a
// unit ordered away still takes the shot where it stands, and a two-turn route can stop for the
// night inside the city's two-tile range. WASM checks that the preview's number is the shot the
// turn actually resolves.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import type { Event, Hex, Order } from '../types';
import { distance, fromOffset, neighbors } from '../hex';
import { WasmClient } from '../wasmClient';
import { coreFixture } from './coreFixture';
import { idxOf, refreshVision, spawnUnit } from './fixtureEngine';
import type { MState } from './fixtureState';
import { swissWarFixture } from './swissWarFixture';
import { cityFireIsLethal, cityFireOnUnit, declarationFire, routeCityFireText, unitCityFireText, upgradeSaves } from '../cityFire';
import { warDeclaration } from '../diplomacy';
import { hasRangedShot } from '../rangedTargets';
import type { PathStep } from '../path';
import { siegeSelected, upgradeSelected } from '../commands';
import { unitsNeedingOrders } from '../orders';
import { useGame } from '../store';
import { discoverySuggestion } from '../ui/advisorDiscovery';
import { strategyTip } from '../ui/advisorTips';
import { siegeBlocker, upgradeCheck } from '../ui/UnitImprovements';
import { eligibleUpgradeTarget, pendingSpend } from '../ui/productionPurchases';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;
const middle = fromOffset(8, 5);

function addCity(s: MState, owner: number, pos: Hex, walls = true, name = 'Agra') {
  s.nextCityId += 1;
  const c = { id: s.nextCityId, owner, founder: owner, name, pos, population: 3, food: 0, prod: 0, producing: null,
    bought: null, buildings: walls ? ['Walls'] : [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: false, foundedTurn: 1, resistance: 0 };
  s.cities.push(c as MState['cities'][number]); s.owner[idxOf(s, pos)] = owner; s.tileCity[idxOf(s, pos)] = c.id;
  return c;
}
function away(from: Hex, dir: number, d: number) {
  let h = from; for (let i = 0; i < d; i++) h = neighbors(h)[dir];
  expect(distance(from, h)).toBe(d);
  return h;
}
function load(s: MState) {
  refreshVision(s);
  const core = makeCore(); core.load(coreFixture(s));
  return core;
}
const step = (hex: Hex, turn: number, endsTurn = false): PathStep => ({ hex, turn, endsTurn });
/** Agra walled at `middle`; `at` beside it is player 1's land, with Iron Working and an Iron deposit by its city (a Phalangite costs 10 Iron, which player 1 has). */
function upgradeFixture() {
  const s = swissWarFixture({ gold: 1000 }); addCity(s, 0, middle);
  const at = away(middle, 0, 1);
  s.owner[idxOf(s, at)] = 1;
  s.players[1]!.techs.push('IronWorking');
  s.players[1]!.stock = { Iron: 10 };
  const keep = s.cities.find((c) => c.owner === 1)!;
  const iron = neighbors(keep.pos)[0];
  s.owner[idxOf(s, iron)] = 1; s.tileCity[idxOf(s, iron)] = keep.id;
  (s.resource ??= s.terrain.map(() => null))[idxOf(s, iron)] = 'Iron';
  return { s, at };
}

describe.skipIf(!available)('move preview city fire', () => {
  beforeAll(async () => {
    const pkg = '../wasm-pkg/legatum.js', mod = await import(/* @vite-ignore */ pkg);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it('names the shot the unit takes before anyone moves, with the damage the turn resolves', () => {
    const s = swissWarFixture(); addCity(s, 0, middle);
    const u = spawnUnit(s, 1, 'Spearman', away(middle, 0, 1), false); u.hp = 70;
    const core = load(s);
    const view = core.view(1);
    const me = view.units.find((x) => x.id === u.id)!;
    const text = routeCityFireText(view, me, [step(away(middle, 0, 2), 1, true)]);
    const shot = core.endTurn({}).events.find((e): e is Extract<Event, { type: 'Battle' }> => e.type === 'Battle' && typeof e.attacker !== 'number');
    expect(shot).toBeDefined();
    expect(text).toBe(`Agra fires at this unit before anyone moves (−${shot!.damage_to_defender}\u00a0health).`);
    expect(routeCityFireText(view, me, [step(middle, 1, true)], middle)).toBeNull();
  });

  it('says when that shot destroys the unit', () => {
    const s = swissWarFixture(); addCity(s, 0, middle);
    const u = spawnUnit(s, 1, 'Spearman', away(middle, 0, 1), false); u.hp = 5;
    const view = load(s).view(1);
    expect(routeCityFireText(view, view.units.find((x) => x.id === u.id)!, null)).toBe('Agra destroys this unit before anyone moves (−5\u00a0health).');
  });

  it('keeps a lethal shot on a move that captures a civilian: no attack card shows it', () => {
    const s = swissWarFixture(); addCity(s, 0, middle);
    const u = spawnUnit(s, 1, 'Spearman', away(middle, 0, 1), false); u.hp = 5;
    const prey = away(middle, 0, 2);
    spawnUnit(s, 0, 'Settler', prey, false);
    const view = load(s).view(1);
    expect(view.units.some((x) => x.kind === 'Settler' && x.owner === 0 && x.pos.q === prey.q && x.pos.r === prey.r)).toBe(true);
    expect(routeCityFireText(view, view.units.find((x) => x.id === u.id)!, [step(prey, 1, true)], prey)).toBe('Agra destroys this unit before anyone moves (−5\u00a0health).');
  });

  it('on an attack on one walled city, still names the shot from a second one', () => {
    const s = swissWarFixture(); addCity(s, 0, middle);
    const other = away(middle, 0, 3); addCity(s, 0, other, true, 'Delhi');
    const at = away(middle, 0, 1);
    expect(distance(at, other)).toBe(2);
    const u = spawnUnit(s, 1, 'Spearman', at, false);
    const view = load(s).view(1);
    const me = view.units.find((x) => x.id === u.id)!;
    const both = routeCityFireText(view, me, null);
    expect(both).toMatch(/^Agra fires at this unit before anyone moves \(−\d+ health\)\. Delhi fires at this unit before anyone moves \(−\d+ health\)\.$/);
    const onAgra = routeCityFireText(view, me, [step(middle, 1, true)], middle);
    expect(onAgra).toMatch(/^Delhi fires at this unit before anyone moves \(−\d+ health\)\.$/);
    expect(both!.endsWith(onAgra!)).toBe(true);
  });

  it('says nothing when a weaker friend in range draws the shot, or the city has no Walls', () => {
    const s = swissWarFixture(); addCity(s, 0, middle);
    const u = spawnUnit(s, 1, 'Spearman', away(middle, 0, 1), false); u.hp = 70;
    spawnUnit(s, 1, 'Spearman', away(middle, 3, 2), false).hp = 40;
    const view = load(s).view(1);
    expect(routeCityFireText(view, view.units.find((x) => x.id === u.id)!, null)).toBeNull();
    const t = swissWarFixture(); addCity(t, 0, middle, false);
    const w = spawnUnit(t, 1, 'Spearman', away(middle, 0, 1), false); w.hp = 70;
    const open = load(t).view(1);
    expect(routeCityFireText(open, open.units.find((x) => x.id === w.id)!, null)).toBeNull();
  });

  it('names every turn a route ends in range on its way, not the destination', () => {
    const s = swissWarFixture(); addCity(s, 0, middle);
    const start = away(middle, 0, 3);
    s.terrain[idxOf(s, start)] = 'Hills'; // See Agra from three hexes away, outside its firing range.
    const u = spawnUnit(s, 1, 'Spearman', start, false);
    const view = load(s).view(1);
    const me = view.units.find((x) => x.id === u.id)!;
    const night = away(middle, 0, 2), beyond = away(middle, 3, 3);
    expect(view.cities.some((c) => c.name === 'Agra')).toBe(true);
    expect(routeCityFireText(view, me, [step(night, 1, true), step(beyond, 2, true)])).toBe("Ends this turn within range of Agra's Alpine Redoubt.");
    expect(routeCityFireText(view, me, [step(night, 1, true), step(away(middle, 2, 2), 2, true), step(beyond, 3, true)])).toBe("Ends turns I and II within range of Agra's Alpine Redoubt.");
    // Agra is Swiss: its Walls go by the owner's name (#2183), and by "Walls" where the owner has no name of its own.
    const plain = { ...view, players: view.players.map((p) => ({ ...p, faction: 'Athens' as const })) };
    expect(routeCityFireText(plain, me, [step(night, 1, true), step(beyond, 2, true)])).toBe("Ends this turn within range of Agra's Walls.");
    expect(routeCityFireText(view, me, [step(night, 1, true)])).toBeNull();
    expect(routeCityFireText(view, me, [step(away(middle, 0, 4), 1, true), step(night, 2, true)])).toBeNull();
  });

  it('counts both shots toward a lethal total on an attack on one of two walled cities', () => {
    const s = swissWarFixture(); addCity(s, 0, middle);
    const other = away(middle, 0, 3); addCity(s, 0, other, true, 'Delhi');
    const at = away(middle, 0, 1);
    const u = spawnUnit(s, 1, 'Spearman', at, false);
    // A health where the unit survives either shot alone but not both (a wounded unit takes more damage).
    const shotsAt = (hp: number) => { u.hp = hp; const v = load(s).view(1); return cityFireOnUnit(v, v.units.find((x) => x.id === u.id)!); };
    const hp = [...Array(99).keys()].map((k) => 99 - k).find((h) => {
      const shots = shotsAt(h);
      return shots.length === 2 && shots.every((x) => x.damage < h) && shots[0].damage + shots[1].damage >= h;
    });
    expect(hp).toBeDefined();
    const shots = shotsAt(hp!);
    expect(shots.map((x) => x.city.name)).toEqual(['Agra', 'Delhi']);
    const view = load(s).view(1);
    const me = view.units.find((x) => x.id === u.id)!;
    expect(cityFireIsLethal(view, me)).toBe(true);
    const onAgra = routeCityFireText(view, me, [step(middle, 1, true)], middle)!;
    // Agra's damage stays on the attack card only; Delhi's is named once, and the total is lethal.
    expect(onAgra).toMatch(/^After Agra's shot, Delhi destroys this unit before anyone moves \(−\d+ health\)\.$/);
    expect(onAgra).not.toMatch(/Agra[^']*−/);
    expect(onAgra).not.toMatch(/turn path/);
    expect(unitCityFireText(view, me)).toMatch(/^Agra fires at this unit before anyone moves \(−\d+ health\)\. Delhi destroys this unit before anyone moves \(−\d+ health\)\.$/);
  });

  it('names the shot on the unit card, and only for a unit in range', () => {
    const s = swissWarFixture(); addCity(s, 0, middle);
    const u = spawnUnit(s, 1, 'Spearman', away(middle, 0, 1), false); u.hp = 70;
    const far = spawnUnit(s, 1, 'Spearman', away(middle, 3, 4), false);
    const view = load(s).view(1);
    const me = view.units.find((x) => x.id === u.id)!;
    expect(unitCityFireText(view, me)).toMatch(/^Agra fires at this unit before anyone moves \(−\d+ health\)\.$/);
    expect(cityFireIsLethal(view, me)).toBe(false);
    expect(unitCityFireText(view, view.units.find((x) => x.id === far.id)!)).toBeNull();
  });

  // Upgrades resolve before the ranged phase and the shot uses the new kind's defense (core
  // `unit_phases_before_cities`, then `resolve_ranged`), so an upgrade can save a unit the shot would destroy.
  it('an upgrade that lands before the shot can save a unit the shot would destroy', () => {
    const { s, at } = upgradeFixture();
    s.players[1]!.techs.push('Mathematics');
    const u = spawnUnit(s, 1, 'Spearman', at, false);
    const at_ = (hp: number) => { u.hp = hp; const core = load(s); const view = core.view(1); return { core, view, me: view.units.find((x) => x.id === u.id)! }; };
    const hp = [...Array(99).keys()].map((k) => k + 1).find((h) => { const { view, me } = at_(h); return cityFireIsLethal(view, me) && upgradeSaves(view, me); });
    expect(hp).toBeDefined();
    const { core, me } = at_(hp!);
    expect(me.upgrade_cost).not.toBeNull();
    const events = core.endTurn({ 1: [{ type: 'UpgradeUnit', unit: u.id }] }).events;
    expect(events.some((e) => e.type === 'UnitUpgraded' && e.unit === u.id)).toBe(true);
    expect(events.some((e) => e.type === 'UnitDestroyed' && e.unit === u.id)).toBe(false);
    expect(core.view(1).units.find((x) => x.id === u.id)?.kind).toBe('Phalangite');
    // Control: the same unit with no upgrade order is destroyed by the shot.
    const plain = at_(hp!).core.endTurn({}).events;
    expect(plain.some((e) => e.type === 'UnitDestroyed' && e.unit === u.id)).toBe(true);
    // An attack that declares War replaces the saving upgrade.
    s.diplomacy.relations[0].state = 'Peace';
    const peace = at_(hp!);
    const war = warDeclaration(peace.view, 0);
    if (!('action' in war)) throw new Error(war.blocked);
    expect(declarationFire(peace.view, peace.me, war.action, [{ type: 'UpgradeUnit', unit: u.id }])?.city).toBe('Agra');
  });

  // A ranged unit beside the city can both shoot it and be saved by an upgrade: the panel offers both (one order a turn).
  it('a ranged unit can have a last shot and an upgrade that saves it, and the upgrade does', () => {
    const { s, at } = upgradeFixture();
    s.players[1]!.techs.push('Engineering');
    const u = spawnUnit(s, 1, 'Archer', at, false);
    const at_ = (hp: number) => { u.hp = hp; const core = load(s); const view = core.view(1); return { core, view, me: view.units.find((x) => x.id === u.id)! }; };
    const hp = [...Array(99).keys()].map((k) => k + 1).find((h) => { const { view, me } = at_(h); return cityFireIsLethal(view, me) && upgradeSaves(view, me); });
    expect(hp).toBeDefined();
    const { core, view, me } = at_(hp!);
    expect(hasRangedShot(view, me)).toBe(true);
    const events = core.endTurn({ 1: [{ type: 'UpgradeUnit', unit: u.id }] }).events;
    expect(events.some((e) => e.type === 'UnitUpgraded' && e.unit === u.id)).toBe(true);
    expect(events.some((e) => e.type === 'UnitDestroyed' && e.unit === u.id)).toBe(false);
    expect(core.view(1).units.find((x) => x.id === u.id)?.kind).toBe('CompositeArcher');
    // Control: shooting instead, the Archer is destroyed by the city's fire.
    const shot = at_(hp!).core.endTurn({ 1: [{ type: 'RangedAttack', unit: u.id, target: middle }] }).events;
    expect(shot.some((e) => e.type === 'UnitDestroyed' && e.unit === u.id)).toBe(true);
  });

  it('no upgrade saves a unit the engine would not upgrade, or one the upgraded kind still dies as', () => {
    const { s, at } = upgradeFixture();
    const u = spawnUnit(s, 1, 'Spearman', at, false); u.hp = 5;
    // No Mathematics: no legal upgrade.
    let view = load(s).view(1);
    let me = view.units.find((x) => x.id === u.id)!;
    expect(cityFireIsLethal(view, me)).toBe(true);
    expect(upgradeSaves(view, me)).toBe(false);
    // Legal, but 5 health dies as a Phalangite too.
    s.players[1]!.techs.push('Mathematics');
    view = load(s).view(1);
    me = view.units.find((x) => x.id === u.id)!;
    expect(me.upgrade_cost).not.toBeNull();
    expect(cityFireIsLethal(view, me)).toBe(true);
    expect(upgradeSaves(view, me)).toBe(false);
  });

  it('offers the life-saving upgrade when the Iron comes from a Siege removed this turn (#4798)', () => {
    const { s, at } = upgradeFixture();
    s.players[1]!.techs.push('Mathematics');
    s.players[1]!.stock = { Iron: 0 };
    const spear = spawnUnit(s, 1, 'Spearman', at, false); spear.hp = 49;
    const home = fromOffset(3, 10);
    s.owner[idxOf(s, home)] = 1;
    const other = spawnUnit(s, 1, 'Spearman', home, false); other.siege = true;
    const core = load(s), view = core.view(1), me = view.units.find((x) => x.id === spear.id)!;
    const remove: Order = { type: 'RemoveSiege', unit: other.id }, upgrade: Order = { type: 'UpgradeUnit', unit: spear.id };
    expect(cityFireIsLethal(view, me)).toBe(true);
    expect(unitsNeedingOrders(view, []).map((u) => u.id)).not.toContain(spear.id);
    expect(unitsNeedingOrders(view, [remove]).map((u) => u.id)).toContain(spear.id);
    const left = pendingSpend(view, [remove]).available(upgrade);
    expect(upgradeCheck(me, view, left.gold, left.stock)).toMatchObject({ to: 'Phalangite', cost: 60, supplies: [{ kind: 'Iron', amount: 10 }], blocker: null });
    const before = useGame.getState();
    try {
      useGame.setState({ client: core, views: [core.view(0), view], humans: [1], seat: 1, orders: [[], [remove]], errors: [[], []], selection: { kind: 'unit', id: spear.id }, error: null });
      upgradeSelected();
      expect(useGame.getState().orders[1]).toEqual([remove, upgrade]);
    } finally {
      useGame.setState(before, true);
    }
    const { events } = core.endTurn({ 1: [remove, upgrade] });
    expect(events.find((e) => e.type === 'UnitUpgraded')).toMatchObject({ unit: spear.id, to: 'Phalangite', gold: 60 });
    expect(core.view(1).units.find((x) => x.id === spear.id)?.kind).toBe('Phalangite');
  });

  it('offers the life-saving upgrade and Siege only while the Iron is there, and never takes back what a disbanded unit cost', () => {
    const scenario = (iron: number, hp: number) => {
      const { s, at } = upgradeFixture();
      s.players[1]!.techs.push('Mathematics');
      s.players[1]!.stock = { Iron: iron };
      const spear = spawnUnit(s, 1, 'Spearman', at, false);
      spear.hp = hp;
      const other = spawnUnit(s, 1, 'Phalangite', fromOffset(3, 10), false);
      const core = load(s), view = core.view(1);
      return { core, view, me: view.units.find((x) => x.id === spear.id)!, disband: { type: 'DisbandUnit', unit: other.id } as Order };
    };
    const select = ({ core, view, me }: ReturnType<typeof scenario>, orders: Order[]) => useGame.setState({
      client: core, views: [core.view(0), view], humans: [1], seat: 1, orders: [[], orders], errors: [[], []], selection: { kind: 'unit', id: me.id }, error: null });
    const lesson = ({ view, me }: ReturnType<typeof scenario>, orders: Order[], seen: string[]) => discoverySuggestion(
      { view, orders, errors: [], selection: { kind: 'unit', id: me.id }, touch: false, canSuggestDeal: false, humans: 1 }, seen, [], {});
    const prevGame = useGame.getState();
    try {
      // With 10 Iron the doomed Spearman can be saved by its upgrade.
      const live = scenario(10, 49);
      const upgrade: Order = { type: 'UpgradeUnit', unit: live.me.id };
      expect(cityFireIsLethal(live.view, live.me)).toBe(true);
      const { gold, stock } = pendingSpend(live.view, []).available({ type: 'UpgradeUnit', unit: live.me.id });
      expect(eligibleUpgradeTarget(live.me, live.view, gold, stock)).toBe('Phalangite');
      expect(unitsNeedingOrders(live.view, []).map((u) => u.id)).toContain(live.me.id);
      // Once an offer promises the Gold, no order can save it: it doesn't hold the turn (#4798).
      const offer: Order = { type: 'ProposeTreaty', to: live.view.players.find((p) => p.team !== live.view.team)!.team, kind: 'Peace', gold: live.view.economy.gold };
      expect(live.me.upgrade_cost).toBeGreaterThan(0);
      expect(unitsNeedingOrders(live.view, [offer]).map((u) => u.id)).not.toContain(live.me.id);
      select(live, [offer]);
      upgradeSelected();
      expect(useGame.getState().orders[1]).toEqual([offer]);
      expect(lesson(live, [], [])).toMatchObject({ id: 'modernize', why: expect.stringContaining('Phalangite') });
      select(live, []);
      upgradeSelected();
      expect(useGame.getState().orders[1]).toEqual([upgrade]);

      // With 9 it can't, and disbanding a Phalangite gives nothing back.
      const short = scenario(9, 49);
      expect(short.me.upgrade_supply_blocker).toMatch(/^Needs 10 Iron: you have 9\./);
      for (const orders of [[], [short.disband]]) {
        expect(short.core.validate(1, [...orders, { type: 'UpgradeUnit', unit: short.me.id }])).toHaveLength(1);
        expect(unitsNeedingOrders(short.view, orders).map((u) => u.id)).not.toContain(short.me.id);
        select(short, orders);
        upgradeSelected();
        expect(useGame.getState().orders[1]).toEqual(orders);
        expect(useGame.getState().error).toBe('Agra destroys this unit before anyone moves. No order can save it.');
      }

      // Siege for a healthy unit: the same 10 Iron, in the blocker, the key and both advisors.
      const siegeTitle = (c: ReturnType<typeof scenario>, orders: Order[]) =>
        strategyTip({ ...c.view, turn: Math.max(c.view.turn, 5) }, {}, false, { kind: 'unit', id: c.me.id }, orders)?.title;
      const poor = scenario(9, 100);
      for (const orders of [[], [poor.disband]]) {
        const left = pendingSpend(poor.view, orders).available({ type: 'UpgradeSiege', unit: poor.me.id });
        expect(siegeBlocker(poor.me, poor.view, left.gold, left.stock)).toContain('eeds 10 Iron: you have 9.');
        expect(lesson(poor, orders, ['modernize'])?.id).not.toBe('siege');
        expect(siegeTitle(poor, orders)).toBe('Get Iron to equip Siege');
        select(poor, orders);
        siegeSelected();
        expect(useGame.getState().orders[1]).toEqual(orders);
        expect(useGame.getState().error).toContain('Iron');
      }
      const rich = scenario(10, 100);
      expect(lesson(rich, [], ['modernize'])?.id).toBe('siege');
      expect(siegeTitle(rich, [])).toBe('Equip Siege to break Walls');
      select(rich, []);
      siegeSelected();
      expect(useGame.getState().orders[1]).toEqual([{ type: 'UpgradeSiege', unit: rich.me.id }]);
      expect(useGame.getState().error).toBeNull();
    } finally {
      useGame.setState(prevGame, true);
    }
  });
});
