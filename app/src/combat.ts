// Combat card projections call the same Rust functions as resolution and forecasts.
import type { Breakdown, CityView, Faction, Hex, PlayerView, RuleSwitches, TechId, Terrain, UnitKind, UnitView } from './types';
import { RULES, itemName } from './data';
import { atWar } from './diplomacy';
import { factionIfMet } from './empires';
import { hexEq } from './hex';
import { engineWork } from './frameTelemetry';
import { Game } from './wasm-pkg/legatum.js';

const PROJECTION_CACHE_LIMIT = 2048;
const projectionCache = new Map<string, unknown>();

function cloneProjection<T>(value: T): T {
  if (value === null || typeof value !== 'object') return value;
  if ('parts' in (value as Record<string, unknown>) && Array.isArray((value as unknown as Breakdown).parts)) {
    const b = value as unknown as Breakdown;
    return { total: b.total, parts: b.parts.map(([label, amount]) => [label, amount] as [string, number]) } as unknown as T;
  }
  return { ...(value as Record<string, unknown>) } as T;
}

const projection = <T>(query: Record<string, unknown>): T => {
  const key = JSON.stringify(query);
  if (projectionCache.has(key)) return cloneProjection(projectionCache.get(key) as T);
  const parsed = engineWork(() => JSON.parse(Game.combat_projection(key)) as T);
  if (projectionCache.size >= PROJECTION_CACHE_LIMIT) {
    const oldest = projectionCache.keys().next().value;
    if (oldest !== undefined) projectionCache.delete(oldest);
  }
  projectionCache.set(key, parsed);
  return cloneProjection(parsed);
};

export const CITY_HP = RULES.cityHp;
/** The Walls bar: level I and each level above it (core `combat::walls_max_hp`). */
export const WALLS_BASE_HP = RULES.wallsBaseHp;
export const WALLS_HP_PER_LEVEL = RULES.wallsHpPerLevel;
/** Core `combat::WALLS_REPAIR_PER_TURN` and `WALLS_QUIET_TURNS`: standing regular Walls passively repair this much each turn once this many quiet turns pass with no adjacent enemy. */
export const WALLS_REPAIR_PER_TURN: number = RULES.wallsRepairPerTurn;
export const WALLS_QUIET_TURNS: number = RULES.wallsQuietTurns;
/** Core `combat::CONSTANTINOPLE_WALLS_HP`: the Walls of Constantinople's bar at each Walls level (I to IX). */
export const CONSTANTINOPLE_WALLS_HP: number[] = RULES.constantinopleWallsHp;
/** Core `combat::CONSTANTINOPLE_WALLS_RECOVERY_PERCENT` and `CONSTANTINOPLE_WALLS_QUIET_TURNS`: they mend this share of the bar each turn once this many turns pass with no hit. */
export const CONSTANTINOPLE_WALLS_RECOVERY_PERCENT: number = RULES.constantinopleWallsRecoveryPercent;
export const CONSTANTINOPLE_WALLS_QUIET_TURNS: number = RULES.constantinopleWallsQuietTurns;
/** HP a city regains at the end of a turn unless it took damage that turn or an at-war military unit is adjacent (core `data::CITY_HEAL`). */
export const CITY_HEAL = RULES.cityHeal;

/** Integer division truncating toward zero, like Rust. */
export const idiv = (a: number, b: number) => Math.trunc(a / b);

export function damage(own: number, other: number, rollPct: number): number {
  return projection({ op: 'damage', own, other, roll: rollPct });
}

export function breakdown(): Breakdown {
  return { total: 0, parts: [] };
}

export function addPart(b: Breakdown, label: string, amount: number) {
  if (amount !== 0) {
    b.parts.push([label, amount]);
    b.total += amount;
  }
}


/** Core `combat::class_bonus`; `faction` selects the unit's own strength in faction-sensitive rules. */
export function classBonus(own: UnitKind, other: UnitKind, faction?: Faction): { label: string; bonus: number } {
  return projection({ op: 'classBonus', own, other, faction });
}

export const MELEE_VS_MOUNTED_LABEL = RULES.meleeVsMountedLabel;
export const MOUNTED_VS_RANGED_LABEL = RULES.mountedVsRangedLabel;
export const ARMOUR_CLOSE_TERRAIN_LABEL = RULES.armourCloseTerrainLabel;
/** Core `combat::class_bonus_strength`, used by card copy and tests. */
export const classBonusStrength = (base: number): number => projection({ op: 'classBonusStrength', base });
/** Core's pre-Modern mounted penalty when charging a city; shots pay none. */
export const mountedCityPenalty = (faction: Faction, kind: UnitKind, shot: boolean): number =>
  projection({ op: 'mountedCityPenalty', faction, kind, shot });
/** Core's armour penalty when attacking in melee into a city, Hills, or Forest; shots pay none. */
export const armourCloseTerrainPenalty = (faction: Faction, kind: UnitKind, shot: boolean, terrain: Terrain, inCity: boolean): number =>
  projection({ op: 'armourCloseTerrainPenalty', faction, kind, shot, terrain, in_city: inCity });

/** Core `combat::outrider_blocks`: a horse outruns a melee attacker that was not adjacent at turn start. */
export const outriderBlocks = (attacker: UnitKind, defender: UnitKind, startDistance: number): boolean =>
  projection({ op: 'outriderBlocks', attacker, defender, distance: startDistance });

/** Core `combat::fight_class_bonus`, including the Keshig's shot class. */
export function fightClassBonus(own: UnitKind, other: UnitKind, attackerSide: boolean, shot: boolean, faction?: Faction): { label: string; bonus: number } {
  return projection({ op: 'fightBonus', own, other, attacker_side: attackerSide, shot, faction });
}

/** The breakdown line the Spartan phalanx adds (core `combat::PHALANX_LABEL`). */
export const PHALANX_LABEL = RULES.phalanxLabel;

/** Core `combat::add_fight_class_bonus`: add `own`'s class bonus against `other` in a fight to a strength breakdown (nothing when it has none). */
export function addFightClassBonus(b: Breakdown, own: UnitKind, other: UnitKind, attackerSide: boolean, shot: boolean, faction?: Faction) {
  const { label, bonus } = fightClassBonus(own, other, attackerSide, shot, faction);
  addPart(b, label, bonus);
}

export function unitAttackStrength(kind: UnitKind, hp: number, faction: Faction = 'India', level = 0, rules?: RuleSwitches): Breakdown {
  return projection({ op: 'unitAttack', faction, kind, hp, level, peoples_test: rules?.peoples_test });
}

export function unitDefenseStrength(kind: UnitKind, hp: number, terrain: Terrain, fortify: number, faction: Faction = 'India', level = 0, rules?: RuleSwitches): Breakdown {
  return projection({ op: 'unitDefense', faction, kind, hp, level, terrain, fortify, peoples_test: rules?.peoples_test });
}

export function unitRangedStrength(kind: UnitKind, hp: number, faction: Faction = 'India', level = 0, rules?: RuleSwitches): Breakdown {
  return projection({ op: 'unitRanged', faction, kind, hp, level, peoples_test: rules?.peoples_test });
}

/**
 * Core `combat::city_can_fire`: only a walled city fires, as in Civ 6 (any Walls tier; the
 * Switzerland' Alpine Redoubt is their Walls), and only while it has HP left.
 */
export function cityCanFire(walls: boolean, hp: number): boolean {
  return projection({ op: 'cityCanFire', walls, hp });
}

/**
 * Core `combat::city_tile_defender` (Civ 6): while a city has HP it absorbs every attack on its
 * tile and its garrison is safe; at 0 HP its garrison defends, and a melee win against it
 * captures the city. Each hit is aimed from the stage's snapshot, so damage past 0 HP never
 * carries into the garrison.
 */
export function cityTileDefender(cityHp: number, garrisoned: boolean): 'City' | 'Garrison' {
  return projection({ op: 'cityTileDefender', hp: cityHp, garrisoned });
}

/**
 * Who defends a target hex, as the viewer knows it. On a city's tile the city defends while it has
 * HP and its garrison only at 0 HP (core `combat::city_tile_defender`); elsewhere a military unit
 * first, then any unit.
 */
export function defenderAt(view: PlayerView, target: Hex) {
  const here = view.cities.find((c) => hexEq(c.pos, target));
  // A city at Peace is no target: a shot there hits only the enemy's guard inside, at any city health (core `battle::target_at`).
  const city = here && !atWar(view, here.owner) && view.units.some((u) => hexEq(u.pos, target) && u.military && atWar(view, u.owner)) ? undefined : here;
  // Another empire's guard at Peace steps aside from an attack on the city (core `occupation::make_way`).
  const stepsAside = (u: UnitView) => !!city && atWar(view, city.owner) && !atWar(view, u.owner);
  const garrison = view.units.find((u) => hexEq(u.pos, target) && u.military && !stepsAside(u));
  const unit = city
    ? (cityTileDefender(city.hp, !!garrison) === 'Garrison' ? garrison : undefined)
    : garrison ?? view.units.find((u) => hexEq(u.pos, target));
  const owner = unit?.owner ?? city?.owner ?? 0;
  const name = unit && (!city || unit.military) ? itemName({ kind: 'Unit', unit: unit.kind }, factionIfMet(view, unit.owner)) : city?.name ?? 'Target';
  return { city, unit, owner, name };
}

/** Core `data::wall_tier`: 0 no Walls, 1 through 9 completed Walls levels. `fort` counts levels above I. */
export const wallTier = (walls: boolean, fort = 0): number => RULES.wallTiers[Number(walls)][fort];

/** Core `data::siege_tier`: the siege tier of an empire's Siege units, the highest siege technology it knows (Mathematics 1, Machinery 2, Metallurgy 3; 0 ignores nothing). */
export function siegeTier(techs: readonly TechId[]): number {
  return projection({ op: 'siegeTier', techs });
}

/**
 * Core `data::siege_cover`: the Walls tier an attack by a unit of `kind` ignores. Industrial+ melee/ranged units and mechanised
 * armour (Early Tank onward) have Siege built in and cover levels through their own era; pre-Industrial melee/ranged units that
 * bought Siege (`siege`) reach their owner's siege tier (`techs`); horse-mounted units, Scouts, and aircraft get 0.
 */
export function siegeCover(kind: UnitKind, siege: boolean, techs: readonly TechId[]): number {
  return projection({ op: 'siegeCover', kind, siege, techs });
}

/**
 * Core `combat::wall_damage_percent`: the percent of its normal damage an attack deals to a walled city's HP. `covered` is the
 * siege tier of the attacker (0 when it has no Siege): at the city's tier or above the Walls do nothing,
 * below it the attack takes back part, and uncovered it deals half. Air strikes are not halved.
 */
export function wallDamagePercent(tier: number, covered: number, air = false): number {
  return projection({ op: 'wallDamagePercent', tier, covered, air });
}

/** Core `combat::city_defense_covered`: the city's strength against an attacker with Siege of tier `covered`: Walls tiers up to it are left out. Every line but the wounds rides the owner's era curve (core `data::era_scaled`). */
export function cityDefenseCovered(population: number, tier: number, covered: number, hp: number, faction: Faction = 'India', era = 0): Breakdown {
  return projection({ op: 'cityDefense', faction, population, tier, covered, hp, era });
}

/** Core labels the city strength table words for the player. */
const CITY_STRENGTH_LABEL: Record<string, (city: CityView) => string> = {
  Population: (c) => `${c.population} population`,
  Wounded: (c) => `Damage: ${c.max_hp - c.hp} health lost`,
  'Experimental small unwalled city': () => 'Small city without Walls',
  'Experimental wall masonry': () => 'Stronger Walls',
};

/**
 * The parts of the strength a city shows, from the same core sum and rules as `CityView.strength`, so they always add up
 * to it. An empire you have not met has plain "Walls", since the name would say who it is (#2805).
 */
export function cityStrengthParts(view: Pick<PlayerView, 'players' | 'team' | 'diplomacy' | 'rule_experiments'>, city: CityView): Breakdown {
  const owner = view.players.find((p) => p.id === city.owner);
  const tier = city.walls_level || Number(city.walls);
  const unfinished_hp = !city.walls && tier > 0 ? city.walls_hp : undefined;
  const b: Breakdown = projection({ op: 'cityDefense', faction: owner?.faction ?? 'India', population: city.population, tier, unfinished_hp, covered: 0, hp: city.hp, era: (owner?.era ?? 1) - 1, rules: view.rule_experiments ?? {} });
  const ownWalls = itemName({ kind: 'Building', building: 'Walls' }, owner?.faction);
  const word = (label: string) => CITY_STRENGTH_LABEL[label]?.(city) ?? (label === ownWalls && !factionIfMet(view, city.owner) ? 'Walls' : label);
  // An online guest is not told an unmet empire's people, so its people's Walls are the rest of the strength the host sent.
  const rest = owner?.unmet ? city.strength - b.total : 0;
  return { ...b, total: b.total + rest, parts: b.parts.map(([label, n]) => [word(label), label === ownWalls ? n + rest : n]) };
}

/**
 * Exact odds over every pair of integer rolls in 80..=120 (41 × 41 outcomes), the same way the
 * core's forecast is specified. `ranged` means the attacker takes no damage.
 */
export function exactOdds(
  atk: number,
  def: number,
  atkHp: number,
  defHp: number,
  ranged: boolean,
  cityPercent = 100,
): { win: number; loss: number; expToAtk: number; expToDef: number } {
  return projection({ op: 'exactOdds', atk, def, atk_hp: atkHp, def_hp: defHp, ranged, city_percent: cityPercent });
}

/** Chance of losing to one share of a pooled melee counterattack, computed with core's rolls. */
export const splitCounterattackLoss = (defender: number, attacker: number, attackerHp: number, attackers: number): number =>
  projection({ op: 'splitCounterattackLoss', defender, attacker, attacker_hp: attackerHp, attackers });
