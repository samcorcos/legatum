import { describe, expect, it } from 'vitest';
import { FixtureClient, refreshVision, spawnUnit } from './test/fixtureEngine';
import { siegeFixture } from './test/siegeFixture';
import { playAs } from './test/playAs';
import { alarmedCities, captureForecast, citiesUnderAttack, cityHits, forceText } from './siege';
import { pendingDecisions, nextDecision } from './turnFlow';
import { contextFromViews, formatEvents, groupLines } from './format';
import { directionTo, distance, fromOffset, hexEq, tileIndex } from './hex';
import { useGame } from './store';
import { whoLine } from './ui/SiegeAlerts';
import { HOPLITE_PHALANX_STRENGTH, unitStatsFor } from './data';
import { armourCloseTerrainPenalty, damage, fightClassBonus, mountedCityPenalty, unitAttackStrength, unitDefenseStrength } from './combat';
import type { Event, Faction, PlayerView, Terrain, UnitKind, UnitView } from './types';

function setup() {
  const client = new FixtureClient();
  const s = siegeFixture();
  client.load(JSON.stringify(s.fixture));
  return { client, view: client.view(0), ...s };
}

/** A copy of the view with the first own city's HP and the attackers' count changed. */
function variant(view: PlayerView, patch: { hp?: number; wallsHp?: number; keep?: number; attackedLastTurn?: boolean; add?: { kind: UnitKind; at: [number, number]; owner?: number }[] }): PlayerView {
  const own = view.cities.find((c) => c.owner === view.me)!;
  const enemies = view.units.filter((u) => u.owner !== view.me && u.military);
  const kept = new Set(enemies.slice(0, patch.keep ?? enemies.length).map((u) => u.id));
  const extra = (patch.add ?? []).map((a, i): UnitView => {
    const stats = unitStatsFor('Byzantium', a.kind);
    return { ...enemies[0], id: 900 + i, kind: a.kind, owner: a.owner ?? enemies[0].owner, pos: fromOffset(...a.at), strength: stats.strength, ranged: stats.ranged, range: stats.range, military: stats.military };
  });
  return { ...view,
    cities: view.cities.map((c) => c.id !== own.id ? c : { ...c, hp: patch.hp ?? c.hp, walls_hp: patch.wallsHp ?? c.walls_hp, detail: c.detail ? { ...c.detail, attacked_last_turn: patch.attackedLastTurn ?? c.detail.attacked_last_turn } : c.detail }),
    units: [...view.units.filter((u) => u.owner === view.me || !u.military || kept.has(u.id)), ...extra] };
}

describe('cities under attack', () => {
  it('flags a city with enemies beside it and one that took damage last turn, with the attackers named', () => {
    const { view, own } = setup();
    const alarms = citiesUnderAttack(view, null);
    expect(alarms).toHaveLength(1);
    expect(alarms[0]).toMatchObject({ kind: 'attack', cityId: own, name: 'Waypost Seven', hp: 120, maxHp: 200, attackedLastTurn: true, force: '3 Spearmen' });
    expect(alarms[0].attackers).toHaveLength(3);
    expect(alarmedCities(alarms).get(own)).toBeDefined();
  });

  it('lists the soonest to fall first at the same danger level, whatever their health', () => {
    const { fixture } = siegeFixture({ alarms: 4 });
    fixture.cities.find((c) => c.name === 'Granary Bend')!.hp = 100;
    const client = new FixtureClient();
    client.load(JSON.stringify(fixture));
    const alarms = citiesUnderAttack(client.view(0), null);
    expect(alarms).toHaveLength(4);
    const level = (name: string) => alarms.find((a) => a.name === name)!.forecast.level;
    expect(level('Copper Hill')).toBe(level('Granary Bend'));
    expect(alarms.map((a) => a.name)).toEqual(['Waypost Seven', 'Copper Hill', 'Granary Bend', 'Northwatch']);
    // Archers alone never take a city, but one they will wear down to 0 health still comes before one that is only holding.
    fixture.cities.find((c) => c.name === 'Granary Bend')!.hp = 150;
    const hill = fixture.cities.find((c) => c.name === 'Copper Hill')!;
    for (const u of fixture.units) if (u.owner === 1 && distance(u.pos, hill.pos) <= 1) u.kind = 'Archer';
    client.load(JSON.stringify(fixture));
    const worn = citiesUnderAttack(client.view(0), null);
    expect(worn.find((a) => a.name === 'Copper Hill')!.forecast.short).toMatch(/0 health in/);
    expect(worn.map((a) => a.name)).toEqual(['Waypost Seven', 'Copper Hill', 'Granary Bend', 'Northwatch']);
  });

  it('is quiet with no enemy near and no damage last turn', () => {
    const { view } = setup();
    expect(citiesUnderAttack(variant(view, { keep: 0, attackedLastTurn: false }), null)).toEqual([]);
  });

  it('still flags a city hit last turn when nothing stands beside it now, saying so', () => {
    const { view } = setup();
    const [alarm] = citiesUnderAttack(variant(view, { keep: 0 }), null);
    expect(alarm).toMatchObject({ kind: 'attack', attackers: [], attackedLastTurn: true });
    expect(alarm.forecast).toMatchObject({ level: 'quiet', turns: null });
  });

  it('ignores peace, scouts and the viewer\'s own team', () => {
    const { view } = setup();
    const peace = { ...view, diplomacy: { ...view.diplomacy, relations: view.diplomacy.relations.map((r) => ({ ...r, state: 'Peace' as const })) } };
    expect(citiesUnderAttack(variant(peace, { attackedLastTurn: false }), null)).toEqual([]);
    const scouts = variant(view, { keep: 0, attackedLastTurn: false, add: [{ kind: 'Scout', at: [3, 4] }, { kind: 'Scout', at: [4, 5] }] });
    expect(citiesUnderAttack(scouts, null)).toEqual([]);
  });

  it('forecasts the capture from public numbers: falls next turn when one turn of hits is enough', () => {
    const { view, own } = setup();
    const weak = variant(view, { hp: 40, wallsHp: 0 });
    const { forecast, perTurn } = captureForecast(weak, own, citiesUnderAttack(weak, null)[0].attackers);
    expect(forecast).toMatchObject({ turns: 1, level: 'now', text: 'Falls next turn unless reinforced' });
    expect(perTurn).toBeGreaterThan(40);
    expect(forecast.detail).toContain('loses about 84 health a turn to 3 Spearmen');
    expect(forecast.detail).toContain('Waypost Seven has no garrison.');
  });

  it('a rider charging the city loses the mounted penalty, as the engine charges it', () => {
    const { view, own, attackers } = setup();
    const horseman = unitStatsFor('Byzantium', 'Horseman');
    const riders = { ...view, units: view.units.map((u) => attackers.includes(u.id) ? { ...u, kind: 'Horseman' as const, strength: horseman.strength, ranged: horseman.ranged, range: horseman.range } : u) };
    const units = riders.units.filter((u) => attackers.includes(u.id));
    const city = riders.cities.find((c) => c.id === own)!;
    const hit = (u: UnitView, penalty: boolean) => {
      const faction = riders.players.find((p) => p.id === u.owner)?.faction ?? 'India';
      const strength = unitAttackStrength('Horseman', u.hp, faction, u.level ?? 0).total - (penalty ? mountedCityPenalty(faction, 'Horseman', false) : 0);
      return damage(strength, Math.max(1, city.strength), 100);
    };
    const { perTurn } = captureForecast(riders, own, units);
    expect(perTurn).toBe(units.reduce((sum, u) => sum + hit(u, true), 0));
    expect(perTurn).toBeLessThan(units.reduce((sum, u) => sum + hit(u, false), 0));
  });

  it('armour charging the city loses the close-terrain penalty, as the engine charges it', () => {
    const { view, own, attackers } = setup();
    const unwalled: PlayerView = { ...view, cities: view.cities.map((c) => c.id === own ? { ...c, walls: false, walls_level: 0, walls_hp: 0 } : c) };
    const tank = unitStatsFor('Byzantium', 'Tank');
    const tanks = { ...unwalled, units: unwalled.units.map((u) => attackers.includes(u.id) ? { ...u, kind: 'Tank' as const, strength: tank.strength, ranged: tank.ranged, range: tank.range } : u) };
    const units = tanks.units.filter((u) => attackers.includes(u.id));
    const city = tanks.cities.find((c) => c.id === own)!;
    const hit = (u: UnitView, penalty: boolean) => {
      const faction = tanks.players.find((p) => p.id === u.owner)?.faction ?? 'India';
      const strength = unitAttackStrength('Tank', u.hp, faction, u.level ?? 0).total - (penalty ? armourCloseTerrainPenalty(faction, 'Tank', false, 'Plains', true) : 0);
      return damage(strength, Math.max(1, city.strength), 100);
    };
    const { perTurn } = captureForecast(tanks, own, units);
    expect(perTurn).toBe(units.reduce((sum, u) => sum + hit(u, true), 0));
    expect(perTurn).toBeLessThan(units.reduce((sum, u) => sum + hit(u, false), 0));
  });

  it('an easier AI hits the city for less', () => {
    const { view, own, attackers } = setup();
    const perTurn = (handicap: number) => captureForecast(view, own, view.units.filter((u) => attackers.includes(u.id)).map((u) => ({ ...u, handicap }))).perTurn;
    expect(perTurn(20)).toBeLessThan(perTurn(0));
    const archers = (handicap: number) => captureForecast(view, own, view.units.filter((u) => attackers.includes(u.id)).map((u) => ({ ...u, kind: 'Archer', strength: 8, ranged: 15, range: 2, handicap }))).perTurn;
    expect(archers(20)).toBeLessThan(archers(0));
  });

  it('Siege makes the attackers hit the Walls bar in full, not at half', () => {
    const { view, own, attackers } = setup();
    const plain = captureForecast(view, own, view.units.filter((u) => attackers.includes(u.id)));
    const sieged = { ...view, units: view.units.map((u) => attackers.includes(u.id) ? { ...u, siege: true } : u) };
    const withSiege = captureForecast(sieged, own, sieged.units.filter((u) => attackers.includes(u.id)));
    expect(plain.wallsPerTurn).toBeGreaterThan(0);
    // Siege covers the Walls: the full hit lands on the bar, and the Walls' strength no longer counts.
    expect(withSiege.wallsPerTurn).toBe(withSiege.perTurn);
    expect(withSiege.wallsPerTurn).toBeGreaterThan(plain.wallsPerTurn * 2 - 2);
  });

  it('counts the turns it holds, and a garrison adds the turns it takes to fall', () => {
    const { view: walled, own, attackers } = setup();
    // Breakable Walls (rules 62): with the Walls already broken, only the health stands.
    const view = variant(walled, { wallsHp: 0 });
    const open = captureForecast(view, own, view.units.filter((u) => attackers.includes(u.id)));
    expect(open.forecast.turns).toBe(2);
    const standing = captureForecast(walled, own, walled.units.filter((u) => attackers.includes(u.id)));
    expect(standing.forecast.turns!).toBeGreaterThan(open.forecast.turns!);
    expect(standing.forecast.detail).toContain("While enemies stand next to it, Waypost Seven doesn't heal and its Walls don't repair.");
    expect(open.forecast).toMatchObject({ level: 'soon', text: 'Holds about 2 turns unless reinforced' });
    const ownCity = view.cities.find((c) => c.id === own)!;
    const garrisoned = { ...view, units: [...view.units, { ...view.units.find((u) => u.owner === view.me)!, id: 800, kind: 'Spearman' as const, military: true, strength: 9, ranged: 0, range: 0, hp: 100, fortify: 2, pos: ownCity.pos }] };
    const guard = captureForecast(garrisoned, own, garrisoned.units.filter((u) => attackers.includes(u.id)));
    expect(guard.forecast.turns!).toBeGreaterThan(open.forecast.turns!);
    expect(guard.forecast.detail).toContain('must fall before it is taken');
  });

  it('carries overflow and follow-up strikes into the garrison on the same turn (#1726)', () => {
    const { view: walled, own, attackers } = setup();
    const ownCity = walled.cities.find((c) => c.id === own)!;
    const howitzerStats = unitStatsFor('India', 'Howitzer');
    const make = (hp: number, withGarrison: boolean, attackerKind: UnitKind) => {
      const stats = unitStatsFor('Byzantium', attackerKind);
      const two = new Set(attackers.slice(0, 2));
      const base: PlayerView = {
        ...walled,
        cities: walled.cities.map((c) => c.id !== own ? c : { ...c, hp, walls_hp: 0 }),
        units: walled.units
          .filter((u) => u.owner === walled.me || !u.military || two.has(u.id))
          .map((u) => two.has(u.id) ? { ...u, kind: attackerKind, strength: stats.strength, ranged: stats.ranged, range: stats.range } : u),
      };
      if (!withGarrison) return base;
      const tmpl = base.units.find((u) => u.owner === base.me)!;
      return { ...base, units: [...base.units, { ...tmpl, id: 801, kind: 'Howitzer' as const, military: true, strength: howitzerStats.strength, ranged: howitzerStats.ranged, range: howitzerStats.range, hp: 100, fortify: 0, pos: ownCity.pos }] };
    };
    // Two Early Tanks beside an unwalled city at 4 HP with a Howitzer garrison can drop it and take it on turn 1
    // (+40% mounted vs ranged overcomes the −25% armour close-terrain penalty).
    const at4 = make(4, true, 'EarlyTank');
    const at0 = make(0, true, 'EarlyTank');
    const open4 = make(4, false, 'EarlyTank');
    expect(captureForecast(at4, own, citiesUnderAttack(at4, null)[0].attackers).forecast).toMatchObject({ turns: 1, level: 'now', text: 'Falls next turn unless reinforced' });
    expect(captureForecast(at0, own, citiesUnderAttack(at0, null)[0].attackers).forecast).toMatchObject({ turns: 1, level: 'now' });
    expect(captureForecast(open4, own, citiesUnderAttack(open4, null)[0].attackers).forecast).toMatchObject({ turns: 1, level: 'now' });
    // Two Tanks against an Artillery garrison in a 0-HP Plains city take it on turn 1 (69 damage each:
    // +40% mounted vs ranged plus −25% armour close-terrain), while one Tank needs 2 turns.
    const artStats = unitStatsFor('India', 'Artillery');
    const tanksAt0Base = make(0, true, 'Tank');
    const tanksAt0: PlayerView = {
      ...tanksAt0Base,
      units: tanksAt0Base.units.map((u) => u.id !== 801 ? u : { ...u, kind: 'Artillery' as const, strength: artStats.strength, ranged: artStats.ranged, range: artStats.range, hp: 100 }),
    };
    const twoTanks = citiesUnderAttack(tanksAt0, null)[0].attackers;
    expect(captureForecast(tanksAt0, own, twoTanks).forecast.turns).toBe(1);
    expect(captureForecast(tanksAt0, own, twoTanks.slice(0, 1)).forecast.turns).toBe(2);
    // Ranged-only attackers still cannot capture a city even when they empty both city HP and garrison.
    const ranged4 = make(4, true, 'Artillery');
    expect(captureForecast(ranged4, own, citiesUnderAttack(ranged4, null)[0].attackers).forecast.turns).toBeNull();
    // Nonzero Walls: scaling carry-over by remainder / original hit prevents a false turn-1 loss when
    // breaking Walls + city HP leaves too little remainder to kill the garrison.
    const single = new Set(attackers.slice(0, 1));
    const tankStats = unitStatsFor('Byzantium', 'EarlyTank');
    const trenchStats = unitStatsFor('India', 'TrenchInfantry');
    const walledBreak = (wallsHp: number, cityHp: number, garrisonHp: number): PlayerView => ({
      ...walled,
      cities: walled.cities.map((c) => c.id !== own ? c : { ...c, hp: cityHp, walls_hp: wallsHp }),
      units: [
        ...walled.units
          .filter((u) => u.owner === walled.me || !u.military || single.has(u.id))
          .map((u) => single.has(u.id) ? { ...u, kind: 'EarlyTank' as const, siege: true, strength: tankStats.strength, ranged: 0, range: 0 } : u),
        { ...walled.units.find((u) => u.owner === walled.me)!, id: 802, kind: 'TrenchInfantry' as const, military: true, strength: trenchStats.strength, ranged: 0, range: 0, hp: garrisonHp, fortify: 0, pos: ownCity.pos },
      ],
    });
    const probe = walledBreak(1, 15, 100);
    const baseHit = captureForecast(probe, own, citiesUnderAttack(probe, null)[0].attackers).perTurn;
    // Spend half of baseHit on Walls and a quarter on city HP -> 25% carries over (core), vs 50% if dividing by post-wall remainder.
    const wallCost = Math.floor(baseHit / 2);
    const hpCost = Math.floor(baseHit / 4);
    const midGarrisonHp = 5;
    const defStrength = unitDefenseStrength('TrenchInfantry', midGarrisonHp, 'Plains', 0, 'India', 0).total
      + fightClassBonus('TrenchInfantry', 'EarlyTank', false, false, 'India').bonus;
    const directHit = damage(
      tankStats.strength - armourCloseTerrainPenalty('Byzantium', 'EarlyTank', false, 'Plains', true),
      defStrength,
      100,
    );
    const carried = Math.floor((directHit * (baseHit - wallCost - hpCost)) / baseHit);
    const wrongCarried = Math.floor((directHit * (baseHit - wallCost - hpCost)) / (baseHit - wallCost));
    expect(carried).toBeLessThan(midGarrisonHp);
    expect(wrongCarried).toBeGreaterThanOrEqual(midGarrisonHp);
    const holdsWalls = walledBreak(wallCost, hpCost, midGarrisonHp);
    expect(captureForecast(holdsWalls, own, citiesUnderAttack(holdsWalls, null)[0].attackers).forecast.turns).toBe(2);
    // Breaking Walls at 0 city HP with no remainder left deals 0 garrison damage on that strike.
    const zeroHpWalls = walledBreak(baseHit, 0, 5);
    expect(captureForecast(zeroHpWalls, own, citiesUnderAttack(zeroHpWalls, null)[0].attackers).forecast.turns).toBe(2);
    // Simultaneous melee hits share the stage-start garrison defense snapshot (battle.rs): two Infantry
    // against an 81-HP Infantry at 0 city HP cannot benefit from mid-stage wounds to finish on turn 1.
    const infAt0 = make(0, true, 'Infantry');
    const infantryStats = unitStatsFor('India', 'Infantry');
    const simTwo: PlayerView = {
      ...infAt0,
      units: infAt0.units.map((u) => u.id !== 801 ? u : { ...u, kind: 'Infantry' as const, strength: infantryStats.strength, ranged: 0, range: 0, hp: 81 }),
    };
    expect(captureForecast(simTwo, own, citiesUnderAttack(simTwo, null)[0].attackers).forecast.turns).toBe(2);
  });

  it('folds the units still on their way into the forecast when they would take the city sooner', () => {
    const { view, own } = setup();
    const alone = variant(view, { keep: 1, hp: 200, wallsHp: 0 });
    const [solo] = citiesUnderAttack(alone, null);
    expect(solo.approaching).toHaveLength(0);
    expect(solo.forecast.joinTurns).toBeUndefined();
    const pressed = variant(view, { keep: 1, hp: 200, wallsHp: 0, add: [{ kind: 'Spearman', at: [6, 5] }, { kind: 'Spearman', at: [6, 6] }] });
    const [alarm] = citiesUnderAttack(pressed, null);
    expect(alarm.cityId).toBe(own);
    expect(alarm.attackers).toHaveLength(1);
    expect(alarm.approaching).toHaveLength(2);
    // The adjacent-only count stays; the joined one is sooner, and the headline gives both.
    expect(alarm.forecast.turns).toBe(solo.forecast.turns);
    const n = alarm.forecast.joinTurns!;
    expect(n).toBeGreaterThan(1);
    expect(n).toBeLessThan(alarm.forecast.turns!);
    expect(alarm.forecast.text).toBe(`${solo.forecast.text}. It falls in about ${n} turns if the 2 enemy units nearby join`);
    expect(alarm.forecast.short).toBe(`falls in ${n}–${alarm.forecast.turns} turns`);
    expect(alarm.forecast.detail).toContain(`If the 2 enemy units nearby join, it falls in about ${n} turns.`);
    // Joiners strike from the turn after next: never sooner than having all three beside it now.
    const allNow = captureForecast(pressed, own, alarm.approaching.map((u) => ({ ...u, pos: alarm.attackers[0].pos })).concat(alarm.attackers));
    expect(n).toBeGreaterThanOrEqual(allNow.forecast.turns!);
  });

  it('says ranged units cannot take a city, and when it drops to 0 HP', () => {
    const { view, own } = setup();
    const rangers = variant(view, { keep: 0, hp: 30, wallsHp: 0, add: [{ kind: 'Archer', at: [5, 5] }, { kind: 'Archer', at: [4, 4] }] });
    const alarm = citiesUnderAttack(rangers, null)[0];
    expect(alarm.attackers).toHaveLength(2);
    expect(alarm.forecast.turns).toBeNull();
    expect(alarm.forecast.text).toMatch(/Drops to 0 health next turn; no melee unit to take it yet/);
    expect(alarm.cityId).toBe(own);
    const atZero = citiesUnderAttack(variant(view, { keep: 0, hp: 0, add: [{ kind: 'Archer', at: [5, 5] }, { kind: 'Archer', at: [4, 4] }] }), null)[0];
    expect(atZero.forecast).toMatchObject({ short: 'at 0 health', text: 'At 0 health; no melee unit to take it yet' });
  });

  it('gives one deadline when only ranged units are beside it and melee units are on their way', () => {
    const { view, own } = setup();
    const archers = [{ kind: 'Archer' as const, at: [5, 5] as [number, number] }];
    const solo = citiesUnderAttack(variant(view, { keep: 0, hp: 30, wallsHp: 0, add: archers }), null)[0];
    expect(solo.forecast.turns).toBeNull();
    expect(solo.forecast.text).toMatch(/no melee unit to take it yet/);
    const one = citiesUnderAttack(variant(view, { keep: 0, hp: 30, wallsHp: 0, add: [...archers, { kind: 'Spearman', at: [6, 5] }] }), null)[0];
    expect(one.cityId).toBe(own);
    expect(one.attackers).toHaveLength(1);
    expect(one.approaching).toHaveLength(1);
    const n = one.forecast.joinTurns!;
    expect(n).toBeGreaterThan(1);
    expect(one.forecast.turns).toBeNull();
    expect(one.forecast.text).toBe(`Ranged attacks alone can't take it. It falls in about ${n} turns if the enemy unit nearby joins`);
    expect(one.forecast.text).not.toMatch(/0 health/);
    expect(one.forecast.text.split(/\s+/).length).toBeLessThanOrEqual(25);
    // The 0-health estimate stays in the detail.
    expect(one.forecast.detail.startsWith(`${solo.forecast.text}. `)).toBe(true);
    expect(one.forecast.short).toBe(`may fall in about ${n} turns`);
    const two = citiesUnderAttack(variant(view, { keep: 0, hp: 30, wallsHp: 0, add: [...archers, { kind: 'Spearman', at: [6, 5] }, { kind: 'Spearman', at: [6, 6] }] }), null)[0];
    expect(two.forecast.text).toMatch(/^Ranged attacks alone can't take it\. It falls (next turn|in about \d+ turns) if the 2 enemy units nearby join$/);
  });

  it('warns when an army of two or more closes within three tiles, but not for a lone unit', () => {
    const { view } = setup();
    const near = variant(view, { keep: 0, attackedLastTurn: false, add: [{ kind: 'Spearman', at: [6, 5] }, { kind: 'Spearman', at: [6, 6] }] });
    const [alarm] = citiesUnderAttack(near, null);
    expect(alarm).toMatchObject({ kind: 'approach', force: '2 Spearmen' });
    expect(alarm.forecast.text).toContain('Reaches it');
    expect(alarmedCities([alarm]).size).toBe(0);
    const lone = variant(view, { keep: 0, attackedLastTurn: false, add: [{ kind: 'Spearman', at: [6, 5] }] });
    expect(citiesUnderAttack(lone, null)).toEqual([]);
    const far = variant(view, { keep: 0, attackedLastTurn: false, add: [{ kind: 'Spearman', at: [8, 5] }, { kind: 'Spearman', at: [8, 6] }] });
    expect(citiesUnderAttack(far, null)).toEqual([]);
  });

  it('puts the city that falls soonest first, attacks before warnings', () => {
    const { view } = setup();
    const alarms = citiesUnderAttack(variant(view, { hp: 40, wallsHp: 0 }), null);
    expect(alarms[0].forecast.level).toBe('now');
    expect(alarms.map((a) => a.kind)).toEqual(['attack']);
  });

  it('is a pending decision until the player opens the city this turn, and then keeps showing', () => {
    const { view, own } = setup();
    const first = pendingDecisions(view, []);
    expect(first[0]).toMatchObject({ kind: 'siege', id: own });
    expect(first[0].label).toContain('Waypost Seven is under attack');
    expect(nextDecision(first, null)).toBe(first[0]);
    const opened = pendingDecisions(view, [], [], { humans: [0], orders: [[]], errors: [[]], siegeSeen: { 0: { turn: view.turn, cities: [own] } } });
    expect(opened.some((d) => d.kind === 'siege')).toBe(false);
    // Last turn's opening does not count.
    const stale = pendingDecisions(view, [], [], { humans: [0], orders: [[]], errors: [[]], siegeSeen: { 0: { turn: view.turn - 1, cities: [own] } } });
    expect(stale.some((d) => d.kind === 'siege')).toBe(true);
    expect(citiesUnderAttack(view, null)).toHaveLength(1);
  });

  it('opening the city from anywhere answers the decision for this turn only', () => {
    const { client, view, own } = setup();
    useGame.setState(useGame.getInitialState(), true);
    useGame.setState({ client, humans: [0], views: [view], screen: 'game', seat: 0, orders: [[]], errors: [[]], ready: [false] });
    const open = () => pendingDecisions(view, [], [], useGame.getState()).some((d) => d.kind === 'siege');
    expect(open()).toBe(true);
    useGame.getState().nextDecision();
    expect(useGame.getState().selection).toEqual({ kind: 'city', id: own });
    expect(useGame.getState().siegeSeen[0]).toEqual({ turn: view.turn, cities: [own] });
    expect(open()).toBe(false);
    // Selecting it again does not duplicate the record, and a later turn starts unopened.
    useGame.getState().select({ kind: 'city', id: own });
    expect(useGame.getState().siegeSeen[0].cities).toEqual([own]);
    expect(pendingDecisions({ ...view, turn: view.turn + 1 }, [], [], useGame.getState()).some((d) => d.kind === 'siege')).toBe(true);
  });

  it('writes the unit force in words', () => {
    expect(forceText([{ kind: 'Spearman' }, { kind: 'Spearman' }, { kind: 'Spearman' }])).toBe('3 Spearmen');
    expect(forceText([{ kind: 'Spearman' }, { kind: 'Archer' }])).toBe('a Spearman and an Archer');
    expect(forceText([{ kind: null }])).toBe('an unseen unit');
  });
});

describe('the turn report line', () => {
  let city = 0;
  const battle = (attacker: number, damage: number, hpAfter: number, extra: Partial<Extract<Event, { type: 'Battle' }>> = {}): Event => ({
    type: 'Battle', attacker, attacker_owner: 1, defender: { kind: 'City', city, owner: 0 }, at: fromOffset(3, 5), attacker_at: fromOffset(4, 5),
    attacker_strength: { total: 9, parts: [] }, defender_strength: { total: 16, parts: [] }, damage_to_attacker: 10, damage_to_defender: damage,
    attacker_roll: 100, defender_roll: 100, attacker_hp_after: 90, defender_hp_after: hpAfter, ranged: false, meeting: false, ...extra,
  });

  it('sums a city\'s hits into one before-and-after line, first in the report', () => {
    const { client, attackers, view, own } = setup();
    city = own;
    const [a, b, c] = attackers;
    // One stage's attacks share a snapshot, so each reports the same HP left.
    const events: Event[] = [battle(a, 27, 120), battle(b, 27, 120), battle(c, 26, 120),
      { type: 'UnitDestroyed', unit: 99, owner: 1, unit_kind: 'Spearman', at: fromOffset(1, 1) }];
    const ctx = contextFromViews(variant(client.view(0), { hp: 200 }), view);
    const lines = formatEvents(events, ctx);
    expect(lines[0]).toMatchObject({ category: 'attack', tone: 'bad', weight: 2, icon: 'ui-siege' });
    expect(lines[0].text).toBe('Waypost Seven was attacked: 200 → 120 health by 3 Spearmen from Byzantium');
    expect(lines[0].hp).toEqual([{ text: '200 → 120 health', tone: 'bad' }]);
    expect(lines[0].at).toEqual(view.cities.find((x) => x.name === 'Waypost Seven')!.pos);
    expect(groupLines(lines)[0].category).toBe('attack');
    expect(cityHits(events, (o) => o === 0, () => 'Spearman', () => 200)[0]).toMatchObject({ before: 200, after: 120, lost: 80 });
    // Without the earlier view, the start is what is left plus every hit; only an overshoot makes that more than it really had.
    expect(cityHits(events, (o) => o === 0, () => 'Spearman')[0]).toMatchObject({ before: 200, after: 120, lost: 80 });
  });

  it('says a city that reached 0 HP, ignores attacks on other empires\' cities and the city\'s own shots', () => {
    const { client, attackers, view, own } = setup();
    city = own;
    const events: Event[] = [battle(attackers[0], 120, 0),
      battle(attackers[1], 30, 70, { defender: { kind: 'City', city: 5, owner: 2 } }),
      battle(attackers[2], 10, 50, { attacker: { city: own } as unknown as number, attacker_owner: 0 })];
    const lines = formatEvents(events, contextFromViews(client.view(0), view)).filter((l) => l.category === 'attack');
    expect(lines).toHaveLength(1);
    expect(lines[0].text).toBe('Waypost Seven was attacked: 120 → 0 health by a Spearman from Byzantium, and it is at 0 health');
  });

  it('reports Walls-only damage without calling it a loss of city health (#1723)', () => {
    const { client, attackers, view, own } = setup();
    city = own;
    const before = variant(client.view(0), { hp: 200, wallsHp: 179 });
    const after = variant(view, { hp: 200, wallsHp: 169 });
    const rangedHit = battle(attackers[0], 10, 200, { ranged: true, damage_to_attacker: 0 });
    const lines = formatEvents([rangedHit], contextFromViews(before, after));

    const siege = lines.find((l) => l.category === 'attack')!;
    expect(siege.text).toBe('Waypost Seven was attacked: Walls 179 → 169 by a Spearman from Byzantium');
    expect(siege.hp).toEqual([{ text: 'Walls 179 → 169', tone: 'bad' }]);
    expect(siege.details[0]).toContain('its Walls for −10.');
    expect(siege.details[0]).not.toContain('health');
    expect(siege.details[1]).toContain('city health stayed at 200');

    const combat = lines.find((l) => l.category === 'combat')!;
    expect(combat.text).toContain('−10 Walls (169 Walls left)');
    expect(combat.text).not.toContain('−10 health');
    expect(combat.hp).toEqual([{ text: '−10 Walls', tone: 'bad' }]);
    expect(combat.details[1]).toContain('Dealt 10 to Walls (179 → 169), no health lost');

    // Melee Walls-only hit also reports Walls loss and remaining Walls instead of health.
    const meleeHit = battle(attackers[0], 10, 200, { ranged: false, damage_to_attacker: 12 });
    const meleeLines = formatEvents([meleeHit], contextFromViews(before, after));
    const meleeCombat = meleeLines.find((l) => l.category === 'combat')!;
    expect(meleeCombat.text).toContain(` −12 health, ${after.cities.find((c) => c.id === (meleeHit as { defender: { city: number } }).defender.city)!.name} −10 Walls (169 Walls left)`);
    expect(meleeCombat.hp).toEqual([{ text: '−12 health', tone: 'good' }, { text: '−10 Walls', tone: 'bad' }]);

    // Combined melee assault fully absorbed by Walls.
    const combined = formatEvents([battle(attackers[0], 6, 200), battle(attackers[1], 4, 200)], contextFromViews(before, after));
    const combinedCombat = combined.find((l) => l.category === 'combat')!;
    expect(combinedCombat.text).toContain('(169 Walls left)');
    expect(combinedCombat.details[0]).toContain('dealt 6 to Walls');
    expect(combinedCombat.details[1]).toContain('dealt 4 to Walls');

    // Fallback when cityWallsBefore is absent but cityHpBefore shows HP stayed at 200.
    const ctxNoWalls = { ...contextFromViews(before, after), cityWallsBefore: undefined };
    const fallbackLines = formatEvents([rangedHit], ctxNoWalls);
    expect(fallbackLines.find((l) => l.category === 'attack')!.text).toBe('Waypost Seven was attacked: −10 Walls by a Spearman from Byzantium');
    expect(fallbackLines.find((l) => l.category === 'combat')!.text).toContain('−10 Walls (no health lost)');
  });

  it('separates Walls and city health losses when a hit breaches Walls (#1723)', () => {
    const { client, attackers, view, own } = setup();
    city = own;
    const before = variant(client.view(0), { hp: 200, wallsHp: 20 });
    const after = variant(view, { hp: 170, wallsHp: 0 });
    const breachHit = battle(attackers[0], 50, 170, { ranged: true, damage_to_attacker: 0 });
    const lines = formatEvents([breachHit], contextFromViews(before, after));

    const siege = lines.find((l) => l.category === 'attack')!;
    expect(siege.text).toBe('Waypost Seven was attacked: Walls 20 → 0, 200 → 170 health by a Spearman from Byzantium');
    expect(siege.hp).toEqual([
      { text: 'Walls 20 → 0', tone: 'bad' },
      { text: '200 → 170 health', tone: 'bad' },
    ]);
    expect(siege.details[0]).toContain('−20 Walls and −30 health');

    const combat = lines.find((l) => l.category === 'combat')!;
    expect(combat.text).toContain('−20 Walls and −30 health (170 health left)');
    expect(combat.hp).toEqual([
      { text: '−20 Walls', tone: 'bad' },
      { text: '−30 health', tone: 'bad' },
    ]);
    expect(combat.details[1]).toContain('Dealt 20 to Walls (breached) and 30 to city health');

    // Multi-strike sequence: strike 1 chips Walls (20 -> 5), strike 2 breaches + overflows (5 Walls + 15 HP), strike 3 hits HP (15 HP).
    const multi = formatEvents([
      battle(attackers[0], 15, 170, { ranged: true, damage_to_attacker: 0 }),
      battle(attackers[1], 20, 170, { ranged: true, damage_to_attacker: 0 }),
      battle(attackers[2], 15, 170, { ranged: true, damage_to_attacker: 0 }),
    ], contextFromViews(before, after));
    const multiSiege = multi.find((l) => l.category === 'attack')!;
    expect(multiSiege.text).toBe('Waypost Seven was attacked: Walls 20 → 0, 200 → 170 health by 3 Spearmen from Byzantium');
    expect(multiSiege.details[0]).toContain('its Walls for −15.');
    expect(multiSiege.details[1]).toContain('−5 Walls and −15 health.');
    expect(multiSiege.details[2]).toContain('−15 health.');
    const multiCombats = multi.filter((l) => l.category === 'combat');
    expect(multiCombats).toHaveLength(1);
    expect(multiCombats[0].text).toContain('−20 Walls and −30 health (170 health left)');
    expect(multiCombats[0].hp).toEqual([
      { text: '−20 Walls', tone: 'bad' },
      { text: '−30 health', tone: 'bad' },
    ]);
    expect(multiCombats[0].details[0]).toContain('−15 Walls');
    expect(multiCombats[0].details[1]).toContain('−5 Walls and −15 health');
    expect(multiCombats[0].details[2]).toContain('−15 health');
  });

  it('keeps unwalled city combat and siege lines unchanged (#1723)', () => {
    const { client, attackers, view, own } = setup();
    city = own;
    const before = variant(client.view(0), { hp: 200, wallsHp: 0 });
    const after = variant(view, { hp: 160, wallsHp: 0 });
    const hit = battle(attackers[0], 40, 160, { ranged: true, damage_to_attacker: 0 });
    const lines = formatEvents([hit], contextFromViews(before, after));

    const siege = lines.find((l) => l.category === 'attack')!;
    expect(siege.text).toBe('Waypost Seven was attacked: 200 → 160 health by a Spearman from Byzantium');
    expect(siege.hp).toEqual([{ text: '200 → 160 health', tone: 'bad' }]);
    expect(siege.details[0]).toContain('−40 health');

    const combat = lines.find((l) => l.category === 'combat')!;
    expect(combat.text).toContain('−40 health (160 left)');
    expect(combat.hp).toEqual([{ text: '−40 health', tone: 'bad' }]);
  });

  it('caps health debit at observed loss when single or multiple hits breach Walls and end at 0 HP (#1723)', () => {
    const { client, attackers, view, own } = setup();
    city = own;
    const before = variant(client.view(0), { hp: 10, wallsHp: 5 });
    const after = variant(view, { hp: 0, wallsHp: 0 });

    // Single hit: 5 Walls, 10 health, 25 damage (10 carried past 0 HP).
    const single = battle(attackers[0], 25, 0, { ranged: true, damage_to_attacker: 0 });
    const [singleHit] = cityHits([single], (o) => o === 0, () => 'Spearman', () => 10, () => 5);
    expect(singleHit).toMatchObject({ before: 10, after: 0, lost: 10, wallsBefore: 5, wallsAfter: 0, wallsLost: 5 });
    expect(singleHit.strikes[0]).toMatchObject({ wallsDamage: 5, hpDamage: 10, pastDamage: 10 });

    const singleLines = formatEvents([single], contextFromViews(before, after));
    const singleSiege = singleLines.find((l) => l.category === 'attack')!;
    expect(singleSiege.text).toBe('Waypost Seven was attacked: Walls 5 → 0, 10 → 0 health by a Spearman from Byzantium, and it is at 0 health');
    expect(singleSiege.details[0]).toContain('−5 Walls and −10 health.');
    expect(singleSiege.details[0]).not.toContain('−20 health');
    const singleCombat = singleLines.find((l) => l.category === 'combat')!;
    expect(singleCombat.text).toContain('−5 Walls and −10 health, the city fell to 0 health');
    expect(singleCombat.text).not.toContain('−20 health');
    expect(singleCombat.details[1]).toContain('Dealt 5 to Walls (breached) and 10 to city health (10 carried past 0 health)');

    // Multiple ranged hits: [3, 10, 12] -> Walls 3+2+0=5, health 0+8+2=10, past 0+0+10=10.
    const multiEvents = [
      battle(attackers[0], 3, 0, { ranged: true, damage_to_attacker: 0 }),
      battle(attackers[1], 10, 0, { ranged: true, damage_to_attacker: 0 }),
      battle(attackers[2], 12, 0, { ranged: true, damage_to_attacker: 0 }),
    ];
    const [multiHit] = cityHits(multiEvents, (o) => o === 0, () => 'Spearman', () => 10, () => 5);
    expect(multiHit.strikes.map((s) => [s.wallsDamage, s.hpDamage, s.pastDamage])).toEqual([
      [3, 0, 0],
      [2, 8, 0],
      [0, 2, 10],
    ]);
    const multiLines = formatEvents(multiEvents, contextFromViews(before, after));
    const multiSiege = multiLines.find((l) => l.category === 'attack')!;
    expect(multiSiege.text).toBe('Waypost Seven was attacked: Walls 5 → 0, 10 → 0 health by 3 Spearmen from Byzantium, and it is at 0 health');
    expect(multiSiege.details[0]).toContain('its Walls for −3.');
    expect(multiSiege.details[1]).toContain('−2 Walls and −8 health.');
    expect(multiSiege.details[2]).toContain('−2 health.');
    const multiCombats = multiLines.filter((l) => l.category === 'combat');
    expect(multiCombats).toHaveLength(1);
    expect(multiCombats[0].text).toContain('−5 Walls and −10 health, the city fell to 0 health');
    expect(multiCombats[0].details[0]).toContain('−3 Walls');
    expect(multiCombats[0].details[1]).toContain('−2 Walls and −8 health');
    expect(multiCombats[0].details[2]).toContain('−2 health');
    expect(multiCombats[0].details[2]).not.toContain('−12 health');

    // Two ranged hits on one city that exhaust both Walls and health: [8, 17] -> hit 1 takes 5 Walls + 3 HP, hit 2 takes 7 HP (10 carried past 0).
    const twoHitEvents = [
      battle(attackers[0], 8, 0, { ranged: true, damage_to_attacker: 0 }),
      battle(attackers[1], 17, 0, { ranged: true, damage_to_attacker: 0 }),
    ];
    const [twoHit] = cityHits(twoHitEvents, (o) => o === 0, () => 'Spearman', () => 10, () => 5);
    expect(twoHit.strikes.map((s) => [s.wallsDamage, s.hpDamage, s.pastDamage])).toEqual([
      [5, 3, 0],
      [0, 7, 10],
    ]);
    const twoHitLines = formatEvents(twoHitEvents, contextFromViews(before, after));
    expect(twoHitLines.find((l) => l.category === 'attack')!.text)
      .toBe('Waypost Seven was attacked: Walls 5 → 0, 10 → 0 health by 2 Spearmen from Byzantium, and it is at 0 health');
    const twoHitCombat = twoHitLines.filter((l) => l.category === 'combat');
    expect(twoHitCombat).toHaveLength(1);
    expect(twoHitCombat[0].text).toContain('−5 Walls and −10 health, the city fell to 0 health');
    expect(twoHitCombat[0].hp).toEqual([
      { text: '−5 Walls', tone: 'bad' },
      { text: '−10 health', tone: 'bad' },
    ]);
    expect(twoHitCombat[0].details[0]).toContain('−5 Walls and −3 health');
    expect(twoHitCombat[0].details[1]).toContain('−7 health');
    expect(twoHitCombat[0].details[1]).not.toContain('−17 health');

    // Combined melee assault ending at 0 HP with past-zero carry: [15, 10] -> hit 1 takes 5 Walls + 10 HP, hit 2 is already at 0 HP.
    const combinedEvents = [battle(attackers[0], 15, 0), battle(attackers[1], 10, 0)];
    const combinedLines = formatEvents(combinedEvents, contextFromViews(before, after));
    const combinedCombat = combinedLines.find((l) => l.category === 'combat')!;
    expect(combinedCombat.details[0]).toContain('dealt 5 to Walls and 10 to city health');
    expect(combinedCombat.details[1]).toContain('dealt 10 damage (already at 0 health)');
  });

  it('never infers Walls from unchanged 0 HP and shows total damage only when starting bars are unknown (#1723)', () => {
    const { client, attackers, view, own } = setup();
    city = own;
    const hit = battle(attackers[0], 10, 0, { ranged: true, damage_to_attacker: 0 });

    // Already at 0 HP with unknown Walls: must not infer Walls or debit health.
    const zeroBefore = variant(client.view(0), { hp: 0, wallsHp: 0 });
    const zeroAfter = variant(view, { hp: 0, wallsHp: 0 });
    const ctxZeroUnknownWalls = { ...contextFromViews(zeroBefore, zeroAfter), cityWallsBefore: undefined };
    const [zeroHit] = cityHits([hit], (o) => o === 0, () => 'Spearman', () => 0);
    expect(zeroHit.wallsLost).toBeUndefined();
    expect(zeroHit.lost).toBe(0);
    const zeroLines = formatEvents([hit], ctxZeroUnknownWalls);
    const zeroSiege = zeroLines.find((l) => l.category === 'attack')!;
    expect(zeroSiege.text).toBe('Waypost Seven was attacked: 10 damage by a Spearman from Byzantium, and it is at 0 health');
    expect(zeroSiege.text).not.toContain('Walls');
    const zeroCombat = zeroLines.find((l) => l.category === 'combat')!;
    expect(zeroCombat.text).toContain('10 damage (already at 0 health)');
    expect(zeroCombat.text).not.toContain('Walls');
    expect(zeroCombat.text).not.toContain('−10 health');

    // Both cityHpBefore and cityWallsBefore unknown, ending at 0 HP: total damage only.
    const ctxUnknown = { ...contextFromViews(null, zeroAfter), cityHpBefore: undefined, cityWallsBefore: undefined };
    const [unknownHit] = cityHits([hit], (o) => o === 0, () => 'Spearman');
    expect(unknownHit.splitKnown).toBe(false);
    const unknownLines = formatEvents([hit], ctxUnknown);
    expect(unknownLines.find((l) => l.category === 'attack')!.text).toBe('Waypost Seven was attacked: 10 damage by a Spearman from Byzantium, and it is at 0 health');
    expect(unknownLines.find((l) => l.category === 'combat')!.text).toContain('10 damage, the city fell to 0 health');
    expect(unknownLines.find((l) => l.category === 'combat')!.text).not.toContain('−10 health');
  });
});

it('an alarm on Byzantium’s capital says the empire falls with it', () => {
  const { view, own } = setup();
  expect(citiesUnderAttack(view, null)[0].stake).toBeUndefined();
  const capital = { ...view, byzantine_capitals: [{ player: view.me, capital: own, towns: 2 }] };
  expect(citiesUnderAttack(capital, null)[0].stake).toBe('Lose this city and your empire falls.');
});

describe('a threat before any hit lands (#1665)', () => {
  it('keeps the alarm on a full-health city an enemy can strike, and says what could happen, not what is happening', () => {
    const { view, own } = setup();
    const full = view.cities.find((c) => c.id === own)!.max_hp;
    const threatened = variant(view, { hp: full, wallsHp: 0, attackedLastTurn: false });
    const alarm = citiesUnderAttack(threatened, null)[0];
    expect(alarm).toMatchObject({ kind: 'attack', cityId: own, hp: full, attackedLastTurn: false });
    expect(alarm.attackers.length).toBeGreaterThan(0);
    expect(alarm.forecast.text).toMatch(/^Could (fall|drop to 0 health) .* if attacked|^Holds for now: it could lose/);
    expect(alarm.forecast.short).not.toMatch(/^falls/);
    expect(alarm.forecast.detail).toContain('could lose');
    expect(alarm.forecast.detail).toContain('if they attack');
    expect(whoLine(alarm)).toMatch(/ can hit the city for about \d+ health a turn\./);
    expect(whoLine(alarm)).not.toMatch(/hitting/);
  });

  it('says a ranged unit in reach could drop the city to 0 health, never that it drops it', () => {
    const { view } = setup();
    const ranger = variant(view, { keep: 0, hp: 30, wallsHp: 0, attackedLastTurn: false, add: [{ kind: 'Archer', at: [5, 5] }, { kind: 'Archer', at: [4, 4] }] });
    const alarm = citiesUnderAttack(ranger, null)[0];
    expect(alarm.forecast.text).toBe('Could drop to 0 health next turn if attacked; no melee unit to take it yet');
    expect(alarm.forecast.short).toBe('could reach 0 health next turn');
    expect(whoLine(alarm)).toMatch(/^2 Archers from (?:the )?\S+ can hit the city for about \d+ health a turn\.$/);
  });

  it('says "the" before a people', () => {
    const { view } = setup();
    const near = variant(view, { keep: 0, hp: 30, wallsHp: 0, attackedLastTurn: false, add: [{ kind: 'Archer', at: [5, 5] }, { kind: 'Archer', at: [4, 4] }] });
    const from = (faction: Faction) => whoLine(citiesUnderAttack(playAs(near, citiesUnderAttack(near, null)[0].attackers[0].owner, faction), null)[0]);
    expect(from('Mongols')).toMatch(/^2 Archers from the Mongols can hit /);
    // The heading is a label: the name alone.
    expect(citiesUnderAttack(playAs(near, citiesUnderAttack(near, null)[0].attackers[0].owner, 'Mongols'), null)[0].fromLabel).toBe('Mongols');
    expect(from('Rome')).toMatch(/^2 Archers from Rome can hit /);
  });

  it('keeps the observed wording once a hit has landed', () => {
    const { view, own } = setup();
    const hitCity = variant(view, { attackedLastTurn: true });
    const alarm = citiesUnderAttack(hitCity, null).find((a) => a.cityId === own)!;
    expect(alarm.attackedLastTurn).toBe(true);
    expect(alarm.forecast.text).not.toMatch(/Could|could/);
    expect(whoLine(alarm)).toMatch(/ (is|are) hitting /);
  });
});

describe('the siege card line', () => {
  it('says who is hitting what in plain sentences', () => {
    const alarm = { kind: 'attack', attackedLastTurn: true, attackers: [{}], approaching: [{}], walls: 100, wallsPerTurn: 75, perTurn: 30, force: 'a Field Cannon', from: 'Sparta' } as unknown as Parameters<typeof whoLine>[0];
    expect(whoLine(alarm)).toBe('A Field Cannon from Sparta is hitting the Walls for about 75 a turn. One more is within 3 tiles.');
    // A Swiss city's bar goes by its own name (#2176).
    expect(whoLine({ ...alarm, wallsName: 'Alpine Redoubt' } as typeof alarm)).toBe('A Field Cannon from Sparta is hitting the Alpine Redoubt for about 75 a turn. One more is within 3 tiles.');
    expect(whoLine({ ...alarm, attackers: [{}, {}, {}], approaching: [], walls: 0, perTurn: 84, force: '3 Spearmen' } as unknown as typeof alarm))
      .toBe('3 Spearmen from Sparta are hitting the city for about 84 health a turn.');
  });
});

describe('nearby turn-1 reach and Spartan Hoplite phalanx (#5247)', () => {
  /** Build an unwalled, undefended city under attack by `attackerFaction` with custom units and terrain edits. */
  function buildScenario(opts: {
    attackerFaction?: Faction;
    defenderFaction?: Faction;
    cityHp?: number;
    cityPop?: number;
    cityName?: string;
    units: { owner?: number; kind: UnitKind; at: [number, number]; hp?: number; occupationLock?: number | null }[];
    terrain?: { at: [number, number]; terrain: Terrain; road?: number; explored?: boolean }[];
    rivers?: [[number, number], [number, number]][];
    factionRulesOff?: string[];
  }) {
    const s = siegeFixture({ fresh: true });
    const f = s.fixture;
    f.players[0].faction = opts.defenderFaction ?? 'India';
    f.setup.players[0].faction = opts.defenderFaction ?? 'India';
    f.players[1].faction = opts.attackerFaction ?? 'Sparta';
    f.setup.players[1].faction = opts.attackerFaction ?? 'Sparta';
    if (opts.factionRulesOff) {
      f.setup.rule_experiments = { ...(f.setup.rule_experiments ?? {}), faction_rules_off: opts.factionRulesOff };
    }
    const own = f.cities.find((c) => c.id === s.own)!;
    own.name = opts.cityName ?? 'Agra';
    own.population = opts.cityPop ?? 3;
    own.hp = opts.cityHp ?? 200;
    own.buildings = [];
    own.wallsLevel = 0;
    own.lastAttackedTurn = f.turn - 1;
    // Remove fixture's default attackers near `own`.
    f.units = f.units.filter((u) => !(u.owner === 1 && distance(u.pos, own.pos) <= 4));
    for (const u of opts.units) {
      const spawned = spawnUnit(f, u.owner ?? 1, u.kind, fromOffset(...u.at), false);
      if (u.hp !== undefined) spawned.hp = u.hp;
    }
    for (const t of opts.terrain ?? []) {
      const i = tileIndex(fromOffset(...t.at), f.width, f.height);
      f.terrain[i] = t.terrain;
      if (t.road !== undefined) {
        f.road ??= new Array(f.width * f.height).fill(0);
        f.road[i] = t.road;
        if (t.road) f.roaded = true;
      }
    }
    if (opts.rivers?.length) {
      if (!f.land || f.land.length !== f.width * f.height) {
        f.land = Array.from({ length: f.width * f.height }, () => ({}));
      }
      for (const [aOff, bOff] of opts.rivers) {
        const a = fromOffset(...aOff), b = fromOffset(...bOff);
        const dir = directionTo(a, b);
        const ai = tileIndex(a, f.width, f.height);
        const bi = tileIndex(b, f.width, f.height);
        const la = (f.land[ai] ?? {}) as { river?: number };
        const lb = (f.land[bi] ?? {}) as { river?: number };
        f.land[ai] = { ...la, river: (la.river ?? 0) | (1 << dir) };
        f.land[bi] = { ...lb, river: (lb.river ?? 0) | (1 << ((dir + 3) % 6)) };
      }
    }
    refreshVision(f);
    const client = new FixtureClient();
    client.load(JSON.stringify(f));
    let view = client.view(0);
    // Apply view-level overrides (unexplored fog or occupation_lock) if requested.
    const unexplored = (opts.terrain ?? []).filter((t) => t.explored === false);
    if (unexplored.length) {
      const tiles = view.tiles.slice();
      for (const t of unexplored) {
        const i = tileIndex(fromOffset(...t.at), view.width, view.height);
        tiles[i] = { ...tiles[i], explored: false, visible: false };
      }
      view = { ...view, tiles };
    }
    const locks = opts.units.filter((u) => u.occupationLock !== undefined);
    if (locks.length) {
      view = {
        ...view,
        units: view.units.map((u) => {
          const match = locks.find((l) => hexEq(u.pos, fromOffset(...l.at)));
          return match ? { ...u, occupation_lock: match.occupationLock ?? null } : u;
        }),
      };
    }
    return { client, view, own: s.own, cityPos: own.pos };
  }

  it('forecasts Agra falling in 2 turns to three Spartan Hoplites at 1, 2, and 3 tiles (and matches real core turns)', () => {
    // Agra at (3,5), 200 HP, unwalled, ungarrisoned.
    // H1 at (4,5) [dist 1], H2 at (4,3) [dist 2 from Agra, dist 2 from H1], H3 at (5,2) [dist 3 from Agra].
    const { client, view, own, cityPos } = buildScenario({
      attackerFaction: 'Sparta',
      defenderFaction: 'India',
      cityHp: 200,
      cityName: 'Agra',
      units: [
        { kind: 'Spearman', at: [4, 5] },
        { kind: 'Spearman', at: [4, 3] },
        { kind: 'Spearman', at: [5, 2] },
      ],
    });
    const hoplites = view.units.filter((u) => u.owner === 1 && u.kind === 'Spearman');
    expect(hoplites.map((u) => distance(u.pos, cityPos)).sort()).toEqual([1, 2, 3]);

    const [alarm] = citiesUnderAttack(view, null);
    expect(alarm.name).toBe('Agra');
    expect(alarm.attackers).toHaveLength(1);
    expect(alarm.approaching).toHaveLength(2);
    // H1 alone (no adjacent Hoplite at Round 1) deals ~35/turn -> 5 turns; with H2 moving+hitting on T1 (phalanx)
    // and H3 joining on T2 (all 3 in phalanx), Agra falls in 2 turns.
    expect(alarm.forecast.joinTurns).toBe(2);
    expect(alarm.forecast.level).toBe('soon');
    expect(alarm.forecast.text).toContain('falls in about 2 turns if the 2 enemy units nearby join');
    expect(captureForecast(view, own, alarm.attackers, alarm.approaching).forecast.turns).toBe(2);

    // Verify in real core WASM: order all three Hoplites onto Agra and step 2 turns.
    const attackOrders = (v: PlayerView) => ({
      0: [],
      1: v.units.filter((u) => u.owner === 1 && u.kind === 'Spearman').map((u) => ({ type: 'MoveUnit' as const, unit: u.id, to: cityPos })),
      2: [],
    });
    const t1 = client.endTurn(attackOrders(client.view(1)));
    const t1CityBattles = t1.events.filter((e): e is Extract<Event, { type: 'Battle' }> => e.type === 'Battle' && e.defender.kind === 'City' && e.defender.city === own);
    // Both H1 (dist 1) and H2 (dist 2) strike Agra on Turn 1, and H2 gets the phalanx bonus (+5).
    expect(t1CityBattles).toHaveLength(2);
    expect(t1CityBattles.some((b) => b.attacker_strength.parts.some(([label, n]) => /phalanx/i.test(label) && n === HOPLITE_PHALANX_STRENGTH))).toBe(true);
    // On Turn 2, all three Hoplites strike in phalanx and capture Agra.
    client.endTurn(attackOrders(client.view(1)));
    const afterT2 = client.view(1).cities.find((c) => c.id === own)!;
    expect(afterT2.owner).toBe(1);
  });

  it('applies the Spartan Hoplite +5 phalanx bonus only when another visible friendly Hoplite stands adjacent', () => {
    // Adjacent pair of Spartan Hoplites beside the city: (4,5) and (4,4) are adjacent (distance 1).
    const adj = buildScenario({
      attackerFaction: 'Sparta',
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 4] }],
    });
    // Separated pair on opposite sides of the city: (4,5) and (2,5) are distance 2 apart (no phalanx).
    const sep = buildScenario({
      attackerFaction: 'Sparta',
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [2, 5] }],
    });
    const adjAtk = citiesUnderAttack(adj.view, null)[0];
    const sepAtk = citiesUnderAttack(sep.view, null)[0];
    expect(adjAtk.perTurn).toBeGreaterThan(sepAtk.perTurn);
    // Exact check: each adjacent Hoplite hits with strength + HOPLITE_PHALANX_STRENGTH vs city defense.
    const city = adj.view.cities.find((c) => c.id === adj.own)!;
    const baseStr = unitAttackStrength('Spearman', 100, 'Sparta', 1).total;
    expect(sepAtk.perTurn).toBe(2 * damage(baseStr, city.strength, 100));
    expect(adjAtk.perTurn).toBe(2 * damage(baseStr + HOPLITE_PHALANX_STRENGTH, city.strength, 100));

    // Three adjacent Hoplites do NOT stack phalanx (+5 max, never +10).
    const triple = buildScenario({
      attackerFaction: 'Sparta',
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 4] }, { kind: 'Spearman', at: [3, 4] }],
    });
    expect(citiesUnderAttack(triple.view, null)[0].perTurn).toBe(3 * damage(baseStr + HOPLITE_PHALANX_STRENGTH, city.strength, 100));

    // A friendly Hoplite 2 tiles from the city standing directly beside the adjacent Hoplite grants phalanx in `alone`.
    const behind = buildScenario({
      attackerFaction: 'Sparta',
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [5, 5] }],
    });
    expect(citiesUnderAttack(behind.view, null)[0].perTurn).toBe(damage(baseStr + HOPLITE_PHALANX_STRENGTH, city.strength, 100));

    // Upgraded Phalangite does NOT get Hoplite phalanx.
    const phalangites = buildScenario({
      attackerFaction: 'Sparta',
      units: [{ kind: 'Phalangite', at: [4, 5] }, { kind: 'Phalangite', at: [4, 4] }],
    });
    const phalStr = unitAttackStrength('Phalangite', 100, 'Sparta', 1).total;
    expect(citiesUnderAttack(phalangites.view, null)[0].perTurn).toBe(2 * damage(phalStr, city.strength, 100));

    // Non-Spartan Spearmen do NOT get phalanx.
    const indian = buildScenario({
      attackerFaction: 'Byzantium',
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 4] }],
    });
    const byzStr = unitAttackStrength('Spearman', 100, 'Byzantium', 0).total;
    expect(citiesUnderAttack(indian.view, null)[0].perTurn).toBe(2 * damage(byzStr, city.strength, 100));

    // Different owners (even both Sparta) do NOT grant phalanx to each other.
    const diffOwners = buildScenario({
      attackerFaction: 'Sparta',
      units: [{ owner: 1, kind: 'Spearman', at: [4, 5] }, { owner: 2, kind: 'Spearman', at: [4, 4] }],
    });
    const twoSpartaView: PlayerView = {
      ...diffOwners.view,
      players: diffOwners.view.players.map((p) => p.id === 2 ? { ...p, faction: 'Sparta' } : p),
      units: diffOwners.view.units.map((u) => u.owner === 2 && u.kind === 'Spearman' ? { ...u, level: 1 } : u),
    };
    expect(citiesUnderAttack(twoSpartaView, null)[0].perTurn).toBe(2 * damage(baseStr, city.strength, 100));

    // Respects `faction_rules_off: ['sparta_phalanx']`.
    const ruleOff = buildScenario({
      attackerFaction: 'Sparta',
      factionRulesOff: ['sparta_phalanx'],
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 4] }],
    });
    expect(citiesUnderAttack(ruleOff.view, null)[0].perTurn).toBe(2 * damage(baseStr, city.strength, 100));

    // A Spartan Hoplite garrison defending a 0-HP city also gets +5 phalanx defense beside another friendly Hoplite.
    const guardAlone = buildScenario({
      attackerFaction: 'Byzantium',
      defenderFaction: 'Sparta',
      cityHp: 0,
      units: [
        { owner: 1, kind: 'Spearman', at: [4, 5] },
        { owner: 1, kind: 'Spearman', at: [4, 4] },
        { owner: 0, kind: 'Spearman', at: [3, 5], hp: 50 },
      ],
    });
    const guardPhalanx = buildScenario({
      attackerFaction: 'Byzantium',
      defenderFaction: 'Sparta',
      cityHp: 0,
      units: [
        { owner: 1, kind: 'Spearman', at: [4, 5] },
        { owner: 1, kind: 'Spearman', at: [4, 4] },
        { owner: 0, kind: 'Spearman', at: [3, 5], hp: 50 },
        { owner: 0, kind: 'Spearman', at: [2, 5] },
      ],
    });
    const aloneTurns = citiesUnderAttack(guardAlone.view, null)[0].forecast.turns!;
    const phalanxTurns = citiesUnderAttack(guardPhalanx.view, null)[0].forecast.turns!;
    expect(phalanxTurns).toBeGreaterThan(aloneTurns);
  });

  it('respects terrain costs, rivers, obstacles, fog, and Inca rough-terrain mobility for turn-1 melee joiners', () => {
    const joinedTurns = (v: PlayerView, id: number) => {
      const a = citiesUnderAttack(v, null)[0];
      return captureForecast(v, id, a.attackers, a.approaching).forecast.turns;
    };
    // One Byzantium Spearman beside the city (deals ~40 to a 65-HP Pop-3 city) and one at (4,3) [dist 2].
    // With HP = 65, two hits on turn 1 take the city on turn 1; one hit on turn 1 needs turn 2.
    const open = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 65,
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 3] }],
    });
    expect(joinedTurns(open.view, open.own)).toBe(1);
    expect(citiesUnderAttack(open.view, null)[0].forecast.joinTurns).toBe(1);

    // Put Hills/Forest on both tiles adjacent to (4,3) and the city: (4,4) and (3,4).
    // A non-Inca 2-move Spearman spends 2 moves entering Hills -> 0 moves left -> cannot attack on turn 1.
    const hills = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 65,
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 3] }],
      terrain: [{ at: [4, 4], terrain: 'Hills' }, { at: [3, 4], terrain: 'Forest' }],
    });
    expect(joinedTurns(hills.view, hills.own)).toBe(2);

    // Inca Spearman ignores Hills/Forest penalty (cost 1) -> still has 1 move left -> attacks on turn 1.
    const inca = buildScenario({
      attackerFaction: 'Inca',
      cityHp: 65,
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 3] }],
      terrain: [{ at: [4, 4], terrain: 'Hills' }, { at: [3, 4], terrain: 'Forest' }],
    });
    expect(joinedTurns(inca.view, inca.own)).toBe(1);

    // Unbridged river on the attack edge into the city: attack cost 2 > 1 move left -> cannot attack on turn 1.
    const river = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 65,
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 3] }],
      terrain: [{ at: [3, 4], terrain: 'Mountains' }],
      rivers: [[[4, 4], [3, 5]]],
    });
    expect(joinedTurns(river.view, river.own)).toBe(2);

    // Bridging both sides of that river with roads waives the crossing penalty -> attacks on turn 1.
    const bridged = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 65,
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 3] }],
      terrain: [{ at: [3, 4], terrain: 'Mountains' }, { at: [4, 4], terrain: 'Plains', road: 1 }, { at: [3, 5], terrain: 'Plains', road: 1 }],
      rivers: [[[4, 4], [3, 5]]],
    });
    expect(joinedTurns(bridged.view, bridged.own)).toBe(1);

    // Mountains and unexplored fog blocking the only adjacent tiles prevent turn-1 reach (never peeks fog).
    const fogged = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 65,
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 3] }],
      terrain: [{ at: [4, 4], terrain: 'Plains', explored: false }, { at: [3, 4], terrain: 'Mountains' }],
    });
    expect(joinedTurns(fogged.view, fogged.own)).toBe(2);
  });

  it('caps turn-1 joiners to distinct free tiles beside the city when multiple units compete for one slot', () => {
    const joinedTurns = (v: PlayerView, id: number) => {
      const a = citiesUnderAttack(v, null)[0];
      return captureForecast(v, id, a.attackers, a.approaching).forecast.turns;
    };
    // City at (3,5) has 1 attacker at (4,5), Mountains on 4 sides, and ONLY ONE free tile beside it: (4,4).
    // Two nearby Spearmen at (3,3) [can reach (4,4) and (3,4)] and (5,4) [can only reach (4,4)] both reach (4,4),
    // but only ONE can occupy (4,4) on turn 1. At 110 HP, 2 hits (~82) leave the city standing on turn 1,
    // while 3 hits (~123) take it on turn 1.
    const contested = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 110,
      units: [
        { kind: 'Spearman', at: [4, 5] },
        { kind: 'Spearman', at: [3, 3] },
        { kind: 'Spearman', at: [5, 4] },
      ],
      terrain: [
        { at: [3, 4], terrain: 'Mountains' },
        { at: [2, 5], terrain: 'Mountains' },
        { at: [3, 6], terrain: 'Mountains' },
        { at: [4, 6], terrain: 'Mountains' },
      ],
    });
    // Only 1 of the 2 nearby Spearmen can use (4,4) on turn 1 -> 2 hits on turn 1 (< 110) -> falls on turn 2, NOT turn 1.
    expect(joinedTurns(contested.view, contested.own)).toBe(2);
    expect(citiesUnderAttack(contested.view, null)[0].forecast.joinTurns).toBe(2);

    // Open a second free tile beside the city at (3,4) -> bipartite matching puts (3,3) on (3,4) and (5,4) on (4,4) -> falls on turn 1.
    const twoSlots = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 110,
      units: [
        { kind: 'Spearman', at: [4, 5] },
        { kind: 'Spearman', at: [3, 3] },
        { kind: 'Spearman', at: [5, 4] },
      ],
      terrain: [
        { at: [2, 5], terrain: 'Mountains' },
        { at: [3, 6], terrain: 'Mountains' },
        { at: [4, 6], terrain: 'Mountains' },
      ],
    });
    expect(joinedTurns(twoSlots.view, twoSlots.own)).toBe(1);
    expect(citiesUnderAttack(twoSlots.view, null)[0].forecast.joinTurns).toBe(1);

    // Turn-2+ cap: 200-HP unwalled city with 1 attacker at (4,5), 4 Mountains leaving only 1 free adjacent tile (4,4),
    // and 3 nearby Spearmen. Only 1 nearby Spearman can take (4,4); the other 2 get no free tile on turn 2+ either,
    // so the city takes 2 hits/turn and falls in 3 turns (not 2), matching real core WASM turns.
    const choke = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 200,
      units: [
        { kind: 'Spearman', at: [4, 5] },
        { kind: 'Spearman', at: [3, 3] },
        { kind: 'Spearman', at: [5, 4] },
        { kind: 'Spearman', at: [4, 2] },
      ],
      terrain: [
        { at: [3, 4], terrain: 'Mountains' },
        { at: [2, 5], terrain: 'Mountains' },
        { at: [3, 6], terrain: 'Mountains' },
        { at: [4, 6], terrain: 'Mountains' },
      ],
    });
    expect(joinedTurns(choke.view, choke.own)).toBe(3);
    expect(citiesUnderAttack(choke.view, null)[0].forecast.joinTurns).toBe(3);
    // Verify against real core WASM: with all 4 Spearmen ordered at the city, it survives turn 2 and falls on turn 3.
    const chokeOrders = (v: PlayerView) => ({
      0: [],
      1: v.units.filter((u) => u.owner === 1 && u.kind === 'Spearman').map((u) => ({ type: 'MoveUnit' as const, unit: u.id, to: choke.cityPos })),
      2: [],
    });
    choke.client.endTurn(chokeOrders(choke.client.view(1)));
    choke.client.endTurn(chokeOrders(choke.client.view(1)));
    expect(choke.client.view(0).cities.find((c) => c.id === choke.own)!.owner).toBe(0);
    choke.client.endTurn(chokeOrders(choke.client.view(1)));
    expect(choke.client.view(1).cities.find((c) => c.id === choke.own)!.owner).toBe(1);
  });

  it('handles blocking units, fast units, ranged vs melee, damaged units, and occupation lock', () => {
    const joinedTurns = (v: PlayerView, id: number) => {
      const a = citiesUnderAttack(v, null)[0];
      return captureForecast(v, id, a.attackers, a.approaching).forecast.turns;
    };
    // Blocking own defender standing on the only free tile (4,4) blocks the nearby Spearman from striking on turn 1.
    const blocked = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 65,
      units: [
        { owner: 1, kind: 'Spearman', at: [4, 5] },
        { owner: 1, kind: 'Spearman', at: [4, 3] },
        { owner: 0, kind: 'Spearman', at: [4, 4] },
      ],
      terrain: [{ at: [3, 4], terrain: 'Mountains' }],
    });
    expect(joinedTurns(blocked.view, blocked.own)).toBe(2);

    // Fast unit: a Horseman (4 moves) at distance 3 ((6,5)) crosses 2 Plains tiles and strikes on turn 1.
    const horseman = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 65,
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Horseman', at: [6, 5] }],
    });
    expect(joinedTurns(horseman.view, horseman.own)).toBe(1);

    // Fast unit: a Tank (5 moves) at distance 3 crosses Forest (cost 2) + Plains (cost 1) and still attacks on turn 1.
    // Place an own Scout at (6,2) so the Tank behind the Forest at (4,3) is visibly spotted (never peeks fog).
    const tank = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 120,
      units: [
        { kind: 'Spearman', at: [4, 5] },
        { kind: 'Tank', at: [5, 2] },
        { owner: 0, kind: 'Scout', at: [6, 2] },
      ],
      terrain: [{ at: [4, 3], terrain: 'Forest' }],
    });
    expect(tank.view.units.some((u) => u.kind === 'Tank')).toBe(true);
    expect(joinedTurns(tank.view, tank.own)).toBe(1);

    // Ranged unit at distance 3 (Archer, range 2) CANNOT move and shoot on turn 1 (ranged phase runs before movement).
    const archer = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 55,
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Archer', at: [6, 5] }],
    });
    expect(joinedTurns(archer.view, archer.own)).toBe(2);

    // Keshig (mounted archer, 4 moves, attacksInMelee) at distance 3 CAN move beside the city and melee-charge on turn 1.
    const keshig = buildScenario({
      attackerFaction: 'Mongols',
      cityHp: 75,
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Knight', at: [6, 5] }],
    });
    expect(joinedTurns(keshig.view, keshig.own)).toBe(1);

    // Damaged nearby Spearman (20 HP) reaches on turn 1 with reduced damage: enough to finish a 65-HP city,
    // not an 85-HP city (which a full-health nearby Spearman DOES finish on turn 1).
    const woundedLow = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 65,
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 3], hp: 20 }],
    });
    const woundedHigh = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 85,
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 3], hp: 20 }],
    });
    const healthyHigh = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 85,
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 3], hp: 100 }],
    });
    expect(joinedTurns(woundedLow.view, woundedLow.own)).toBe(1);
    expect(joinedTurns(woundedHigh.view, woundedHigh.own)).toBe(2);
    expect(joinedTurns(healthyHigh.view, healthyHigh.own)).toBe(1);

    // Occupation-locked nearby unit cannot move to join on turn 1 or later.
    const locked = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 120,
      units: [{ kind: 'Spearman', at: [4, 5] }, { kind: 'Spearman', at: [4, 3], occupationLock: 99 }],
    });
    expect(citiesUnderAttack(locked.view, null)[0].forecast.joinTurns).toBeUndefined();

    // Civilians and Scouts never count as attackers or turn-1 joiners.
    const nonCombat = buildScenario({
      attackerFaction: 'Byzantium',
      cityHp: 50,
      units: [
        { kind: 'Spearman', at: [4, 5] },
        { kind: 'Scout', at: [4, 3] },
        { kind: 'Settler', at: [5, 4] },
      ],
    });
    const [ncAlarm] = citiesUnderAttack(nonCombat.view, null);
    expect(ncAlarm.approaching).toHaveLength(0);
    expect(ncAlarm.forecast.joinTurns).toBeUndefined();
    const settler = nonCombat.view.units.find((u) => u.kind === 'Settler')!;
    expect(captureForecast(nonCombat.view, nonCombat.own, ncAlarm.attackers, [settler]).forecast.turns).toBe(ncAlarm.forecast.turns);
  });
});
