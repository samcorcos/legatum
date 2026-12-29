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
import { cityFireIsLethal, cityFireOnUnit, routeCityFireText, unitCityFireText, upgradeSaves } from '../cityFire';
import { hasRangedShot } from '../rangedTargets';
import type { PathStep } from '../path';
import { siegeSelected, upgradeSelected } from '../commands';
import { unitsNeedingOrders } from '../orders';
import { useGame } from '../store';
import { discoverySuggestion } from '../ui/advisorDiscovery';
import { strategyTip } from '../ui/advisorTips';
import { siegeBlocker } from '../ui/UnitImprovements';
import { eligibleUpgradeTarget, pendingSpend, pendingSupply } from '../ui/productionPurchases';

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
/** Agra walled at `middle`; `at` beside it is player 1's land, with Iron Working and an Iron deposit by its city (a Phalangite uses 1 Iron). */
function upgradeFixture() {
  const s = swissWarFixture({ gold: 1000 }); addCity(s, 0, middle);
  const at = away(middle, 0, 1);
  s.owner[idxOf(s, at)] = 1;
  s.players[1]!.techs.push('IronWorking');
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

  it('allows a life-saving upgrade after a queued disband frees Iron, revokes it on undo, and refuses when the upgraded unit still dies', () => {
    const buildScenario = (hp: number) => {
      const { s, at } = upgradeFixture();
      s.players[1]!.techs.push('Mathematics');
      const spear = spawnUnit(s, 1, 'Spearman', at, false);
      spear.hp = hp;
      spawnUnit(s, 1, 'Phalangite', fromOffset(3, 10), false);
      const phal2 = spawnUnit(s, 1, 'Phalangite', fromOffset(4, 10), false);
      const core = load(s);
      const view = core.view(1);
      const me = view.units.find((x) => x.id === spear.id)!;
      return { core, view, me, spearId: spear.id, phal2Id: phal2.id };
    };

    // 1. 49 HP Spearman beside Agra: dies as Spearman, survives as Phalangite once Phalangite 3 is disbanded.
    const live = buildScenario(49);
    expect(live.me.upgrade_cost).toBeNull();
    expect(live.me.upgrade_supply_blocker).toContain('Iron');
    expect(cityFireIsLethal(live.view, live.me)).toBe(true);
    expect(upgradeSaves(live.view, live.me)).toBe(false);

    const disbandPhal: Order[] = [{ type: 'DisbandUnit', unit: live.phal2Id }];
    const disbandAndUpgrade: Order[] = [...disbandPhal, { type: 'UpgradeUnit', unit: live.spearId }];
    expect(live.core.validate(1, disbandAndUpgrade)).toEqual([]);

    // Confirm WASM turn resolution keeps unit 1 alive as a Phalangite.
    const resolved = makeCore();
    resolved.load(live.core.save());
    const events = resolved.endTurn({ 1: disbandAndUpgrade }).events;
    expect(events.some((e) => e.type === 'UnitUpgraded' && e.unit === live.spearId)).toBe(true);
    expect(events.some((e) => e.type === 'UnitDestroyed' && e.unit === live.spearId)).toBe(false);
    expect(resolved.view(1).units.find((x) => x.id === live.spearId)?.kind).toBe('Phalangite');

    const prevGame = useGame.getState();
    try {
      // Without disband: unit is doomed with no saving order; upgradeSelected refuses and unitsNeedingOrders skips it.
      useGame.setState({
        client: live.core,
        views: [live.core.view(0), live.view],
        humans: [1],
        seat: 1,
        orders: [[], []],
        errors: [[], []],
        selection: { kind: 'unit', id: live.spearId },
        error: null,
      });
      upgradeSelected();
      expect(useGame.getState().orders[1]).toEqual([]);
      expect(useGame.getState().error).toBe('Agra destroys this unit before anyone moves. No order can save it.');
      expect(unitsNeedingOrders(live.view, []).map((u) => u.id)).not.toContain(live.spearId);

      // With DisbandUnit(3) queued: live target unlocks Phalangite survival, upgradeSelected queues it,
      // unitsNeedingOrders includes it, and both advisorDiscovery and advisorTips offer the upgrade.
      const bal = pendingSpend(live.view, disbandPhal, []).available({ type: 'UpgradeUnit', unit: live.spearId });
      const liveTarget = eligibleUpgradeTarget(live.me, live.view, bal.gold, bal.supply, bal.machines);
      expect(liveTarget).toBe('Phalangite');
      expect(upgradeSaves(live.view, live.me, liveTarget)).toBe(true);
      expect(unitsNeedingOrders(live.view, disbandPhal).map((u) => u.id)).toContain(live.spearId);

      const lesson = discoverySuggestion({
        view: live.view,
        orders: disbandPhal,
        errors: [],
        selection: { kind: 'unit', id: live.spearId },
        touch: false,
        canSuggestDeal: false,
        humans: 1,
      }, [], [], {});
      expect(lesson?.id).toBe('modernize');
      expect(lesson?.why).toContain('Phalangite');

      const tipView = {
        ...live.view,
        turn: Math.max(live.view.turn, 5),
        units: live.view.units.map((u) => ({ ...u, siege_offer: null })),
      };
      const tip = strategyTip(
        tipView,
        {},
        false,
        { kind: 'unit', id: live.spearId },
        disbandPhal,
        null,
        {},
        [],
        [{ type: 'UpgradeUnit', unit: live.spearId }],
      );
      expect(tip?.id).toBe('tip:upgrade');
      expect(tip?.why).toContain('Phalangite');
      // Without disband, strategyTip suppresses the doomed unit's upgrade tip.
      expect(
        strategyTip(tipView, {}, false, { kind: 'unit', id: live.spearId }, [], null, {}, [], [{ type: 'UpgradeUnit', unit: live.spearId }])?.id,
      ).not.toBe('tip:upgrade');

      useGame.setState({ orders: [[], disbandPhal], errors: [[], []], error: null });
      upgradeSelected();
      expect(useGame.getState().orders[1]).toEqual(disbandAndUpgrade);
      expect(useGame.getState().error).toBeNull();

      // Removing the disband revokes survival cleanly (no stale upgradeCache hit).
      useGame.setState({ orders: [[], []], errors: [[], []], error: null });
      upgradeSelected();
      expect(useGame.getState().orders[1]).toEqual([]);
      expect(useGame.getState().error).toBe('Agra destroys this unit before anyone moves. No order can save it.');
      expect(unitsNeedingOrders(live.view, []).map((u) => u.id)).not.toContain(live.spearId);

      // 2. Control: 5 HP Spearman still dies even after upgrading to Phalangite, so disbanding Iron keeps the refusal.
      const fatal = buildScenario(5);
      const disbandFatal: Order[] = [{ type: 'DisbandUnit', unit: fatal.phal2Id }];
      const fatalBal = pendingSpend(fatal.view, disbandFatal, []).available({ type: 'UpgradeUnit', unit: fatal.spearId });
      expect(eligibleUpgradeTarget(fatal.me, fatal.view, fatalBal.gold, fatalBal.supply, fatalBal.machines)).toBe('Phalangite');
      expect(upgradeSaves(fatal.view, fatal.me, 'Phalangite')).toBe(false);
      expect(unitsNeedingOrders(fatal.view, disbandFatal).map((u) => u.id)).not.toContain(fatal.spearId);
      useGame.setState({
        client: fatal.core,
        views: [fatal.core.view(0), fatal.view],
        humans: [1],
        seat: 1,
        orders: [[], disbandFatal],
        errors: [[], []],
        selection: { kind: 'unit', id: fatal.spearId },
        error: null,
      });
      upgradeSelected();
      expect(useGame.getState().orders[1]).toEqual(disbandFatal);
      expect(useGame.getState().error).toBe('Agra destroys this unit before anyone moves. No order can save it.');

      // 3. Equipping Siege after a queued disband frees Iron (nonlethal 100 HP Spearman):
      // WASM accepts [DisbandUnit, UpgradeSiege]; siegeBlocker, siegeSelected, advisorDiscovery, and
      // advisorTips all unlock Siege, and undo restores the Iron shortage refusal.
      const siegeLive = buildScenario(100);
      expect(cityFireIsLethal(siegeLive.view, siegeLive.me)).toBe(false);
      expect(siegeLive.me.siege_offer?.blocker).toContain('Iron');
      const disbandForSiege: Order[] = [{ type: 'DisbandUnit', unit: siegeLive.phal2Id }];
      const siegeOrder: Order = { type: 'UpgradeSiege', unit: siegeLive.spearId };
      expect(siegeLive.core.validate(1, [...disbandForSiege, siegeOrder])).toEqual([]);
      expect(siegeLive.core.validate(1, [siegeOrder])).toHaveLength(1);

      // Before disband: blocked by Iron in siegeBlocker, siegeSelected, advisorDiscovery, and advisorTips.
      const beforeSiegeBal = pendingSpend(siegeLive.view, [], []).available(siegeOrder);
      expect(siegeBlocker(siegeLive.me, siegeLive.view, beforeSiegeBal.gold, beforeSiegeBal.supply)).toContain('Iron');
      expect(discoverySuggestion({
        view: siegeLive.view,
        orders: [],
        errors: [],
        selection: { kind: 'unit', id: siegeLive.spearId },
        touch: false,
        canSuggestDeal: false,
        humans: 1,
      }, ['modernize'], [], {})?.id).not.toBe('siege');
      const siegeTipView = { ...siegeLive.view, turn: Math.max(siegeLive.view.turn, 5) };
      expect(strategyTip(siegeTipView, {}, false, { kind: 'unit', id: siegeLive.spearId }, [])?.title).toBe('Get Iron to equip Siege');

      useGame.setState({
        client: siegeLive.core,
        views: [siegeLive.core.view(0), siegeLive.view],
        humans: [1],
        seat: 1,
        orders: [[], []],
        errors: [[], []],
        selection: { kind: 'unit', id: siegeLive.spearId },
        error: null,
      });
      siegeSelected();
      expect(useGame.getState().orders[1]).toEqual([]);
      expect(useGame.getState().error).toContain('Iron');

      // After queuing DisbandUnit(phal2): siegeBlocker clears, siegeSelected dispatches cleanly, and
      // advisorDiscovery / advisorTips both recommend equipping Siege.
      const afterSiegeBal = pendingSpend(siegeLive.view, disbandForSiege, []).available(siegeOrder);
      expect(afterSiegeBal.supply.get('Iron')).toBe(-1);
      expect(siegeBlocker(siegeLive.me, siegeLive.view, afterSiegeBal.gold, afterSiegeBal.supply)).toBeNull();
      expect(discoverySuggestion({
        view: siegeLive.view,
        orders: disbandForSiege,
        errors: [],
        selection: { kind: 'unit', id: siegeLive.spearId },
        touch: false,
        canSuggestDeal: false,
        humans: 1,
      }, ['modernize'], [], {})?.id).toBe('siege');
      expect(strategyTip(siegeTipView, {}, false, { kind: 'unit', id: siegeLive.spearId }, disbandForSiege)?.title).toBe('Equip Siege to break Walls');

      useGame.setState({ orders: [[], disbandForSiege], errors: [[], []], error: null });
      siegeSelected();
      expect(useGame.getState().orders[1]).toEqual([...disbandForSiege, siegeOrder]);
      expect(useGame.getState().error).toBeNull();

      // Undo restores the Iron refusal and advisor prompt cleanly.
      useGame.setState({ orders: [[], []], errors: [[], []], error: null });
      siegeSelected();
      expect(useGame.getState().orders[1]).toEqual([]);
      expect(useGame.getState().error).toContain('Iron');
      expect(strategyTip(siegeTipView, {}, false, { kind: 'unit', id: siegeLive.spearId }, [])?.title).toBe('Get Iron to equip Siege');

      // Preserves non-Iron blockers (e.g. territory) even when a disband frees Iron.
      const outsideUnit = { ...siegeLive.me, siege_offer: { price: { total: 0, parts: [] }, blocker: 'Siege is equipped only in your own territory' } };
      expect(siegeBlocker(outsideUnit, siegeLive.view, afterSiegeBal.gold, afterSiegeBal.supply)).toBe('Siege is equipped only in your own territory');

      // 4. Same-unit disband cannot fund Siege on the disbanded unit itself: replacing DisbandUnit(1)
      // with UpgradeSiege(1) removes the disband, so WASM rejects [UpgradeSiege(1)], siegeBlocker stays
      // blocked, siegeSelected keeps DisbandUnit(1) intact, and advisorTips never points at unit 1.
      const { s: sameS, at: sameAt } = upgradeFixture();
      sameS.players[1]!.techs.push('Mathematics');
      const phal1 = spawnUnit(sameS, 1, 'Phalangite', sameAt, false);
      const phal2Pos = fromOffset(3, 10);
      const phal2 = spawnUnit(sameS, 1, 'Phalangite', phal2Pos, false);
      sameS.owner[idxOf(sameS, phal2Pos)] = 1;
      const sameCore = load(sameS);
      const sameView = sameCore.view(1);
      const sameP1 = sameView.units.find((x) => x.id === phal1.id)!;
      const sameP2 = sameView.units.find((x) => x.id === phal2.id)!;
      const disbandP1: Order[] = [{ type: 'DisbandUnit', unit: phal1.id }];
      const siegeP1: Order = { type: 'UpgradeSiege', unit: phal1.id };
      const siegeP2: Order = { type: 'UpgradeSiege', unit: phal2.id };
      expect(sameCore.validate(1, [siegeP1])).toHaveLength(1);
      expect(sameCore.validate(1, [...disbandP1, siegeP2])).toEqual([]);

      // Unit 1 cannot spend Iron freed by its own disband; unit 2 still can.
      const selfBal = pendingSpend(sameView, disbandP1, []).available(siegeP1);
      expect(selfBal.supply.get('Iron') ?? 0).toBe(0);
      expect(siegeBlocker(sameP1, sameView, selfBal.gold, selfBal.supply)).toContain('Iron');
      const otherBal = pendingSpend(sameView, disbandP1, []).available(siegeP2);
      expect(otherBal.supply.get('Iron')).toBe(-1);
      expect(siegeBlocker(sameP2, sameView, otherBal.gold, otherBal.supply)).toBeNull();

      useGame.setState({
        client: sameCore,
        views: [sameCore.view(0), sameView],
        humans: [1],
        seat: 1,
        orders: [[], disbandP1],
        errors: [[], []],
        selection: { kind: 'unit', id: phal1.id },
        error: null,
      });
      siegeSelected();
      expect(useGame.getState().orders[1]).toEqual(disbandP1);
      expect(useGame.getState().error).toContain('Iron');

      // Advisor discovery suppresses Siege for the disbanded unit itself, and strategyTip points at
      // legal unit 2 (never unit 1), or falls back to Get Iron when unit 2 is not eligible.
      expect(discoverySuggestion({
        view: sameView,
        orders: disbandP1,
        errors: [],
        selection: { kind: 'unit', id: phal1.id },
        touch: false,
        canSuggestDeal: false,
        humans: 1,
      }, ['modernize'], [], {})?.id).not.toBe('siege');
      const sameTipView = { ...sameView, turn: Math.max(sameView.turn, 5) };
      const sameTip = strategyTip(sameTipView, {}, false, { kind: 'unit', id: phal1.id }, disbandP1);
      expect(sameTip?.title).toBe('Equip Siege to break Walls');
      expect(sameTip?.steps[0]?.target).toEqual({ kind: 'tile', hex: sameP2.pos });
      expect(sameTip?.current).toBe(0);
      const onlyP1View = {
        ...sameTipView,
        units: sameTipView.units.map((u) => (u.id === phal2.id ? { ...u, siege_offer: null } : u)),
      };
      expect(strategyTip(onlyP1View, {}, false, { kind: 'unit', id: phal1.id }, disbandP1)?.title).toBe('Get Iron to equip Siege');

      // 5. Free actions (RenameUnit and PromoteUnit) before DisbandUnit or UpgradeUnit do not consume
      // the unit's turn action in TS or Rust, while competing real actions (SkipUnit) still do.
      const { s: freeS, at: freeAt } = upgradeFixture();
      freeS.players[1]!.techs.push('Mathematics');
      const vet1 = spawnUnit(freeS, 1, 'Phalangite', freeAt, false);
      vet1.xp = 100; // level 3 veteran: eligible for both RenameUnit and PromoteUnit
      const vet2Pos = fromOffset(3, 10);
      const vet2 = spawnUnit(freeS, 1, 'Phalangite', vet2Pos, false);
      freeS.owner[idxOf(freeS, vet2Pos)] = 1;
      const spear3Pos = fromOffset(4, 10);
      const spear3 = spawnUnit(freeS, 1, 'Spearman', spear3Pos, false);
      spear3.xp = 100;
      freeS.owner[idxOf(freeS, spear3Pos)] = 1;
      const freeCore = load(freeS);
      const freeView = freeCore.view(1);
      const freeIron = freeView.supply!.find((x) => x.resource === 'Iron')!;
      expect(freeIron.spare).toBe(0);
      const vet1View = freeView.units.find((x) => x.id === vet1.id)!;
      const spear3View = freeView.units.find((x) => x.id === spear3.id)!;
      const vet1Perk = vet1View.promotion_choices![0]!;
      const spear3Perk = spear3View.promotion_choices![0]!;
      const freeSiege2: Order = { type: 'UpgradeSiege', unit: vet2.id };
      const freeTipView = { ...freeView, turn: Math.max(freeView.turn, 5) };

      for (const freeOrder of [
        { type: 'RenameUnit', unit: vet1.id, name: 'Iron Guard' } as Order,
        { type: 'PromoteUnit', unit: vet1.id, perk: vet1Perk } as Order,
      ]) {
        const disbandAfterFree: Order[] = [freeOrder, { type: 'DisbandUnit', unit: vet1.id }];
        expect(freeCore.validate(1, disbandAfterFree)).toEqual([]);
        expect(freeCore.validate(1, [...disbandAfterFree, freeSiege2])).toEqual([]);
        expect(pendingSupply(freeView, disbandAfterFree, []).effectiveSupply(freeIron).spare).toBe(1);
        expect(pendingSpend(freeView, disbandAfterFree, []).available(freeSiege2).supply.get('Iron')).toBe(-1);
        expect(strategyTip(freeTipView, {}, false, { kind: 'unit', id: vet2.id }, disbandAfterFree)?.title).toBe('Equip Siege to break Walls');

        // Free action before UpgradeUnit also reserves Iron cleanly.
        const upgradeAfterFree: Order[] = [
          ...disbandAfterFree,
          freeOrder.type === 'RenameUnit'
            ? { type: 'RenameUnit', unit: spear3.id, name: 'Vanguard' }
            : { type: 'PromoteUnit', unit: spear3.id, perk: spear3Perk },
          { type: 'UpgradeUnit', unit: spear3.id },
        ];
        expect(freeCore.validate(1, upgradeAfterFree)).toEqual([]);
        expect(pendingSupply(freeView, upgradeAfterFree, []).effectiveSupply(freeIron).spare).toBe(0);
        expect(pendingSpend(freeView, upgradeAfterFree, []).available(freeSiege2).supply.get('Iron')).toBe(0);
      }

      // Control: a competing real unit action (SkipUnit) ahead of DisbandUnit still claims the unit's turn action.
      const skipThenDisband: Order[] = [{ type: 'SkipUnit', unit: vet1.id }, { type: 'DisbandUnit', unit: vet1.id }];
      expect(pendingSupply(freeView, skipThenDisband, []).effectiveSupply(freeIron).spare).toBe(0);
      expect(pendingSpend(freeView, skipThenDisband, []).available(freeSiege2).supply.get('Iron') ?? 0).toBe(0);
    } finally {
      useGame.setState(prevGame, true);
    }
  });
});
