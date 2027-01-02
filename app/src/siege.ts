// A city under attack is never a surprise (user, 2026-10-08, playtest Switzerland T59: "this was
// the first turn I realized this city was even under attack"). The selection and forecast logic
// behind every surface that says so: the This Turn item, the map banner and the turn-report line.
// Public numbers only: the player's fogged view (city HP and defense, visible units, war status)
// plus last turn's visible events and `CityDetail.attacked_last_turn` (which survives a save).
import { isThreat } from './diplomacy';
import { armourCloseTerrainPenalty, CITY_HEAL, CITY_HP, cityDefenseCovered, damage, fightClassBonus, idiv, mountedCityPenalty, unitAttackStrength, unitDefenseStrength, unitRangedStrength, wallDamagePercent } from './combat';
import { attacksInMelee, builtInSiege, itemName, pluralUnit, wallTierOf } from './data';
import { distance, hexEq, tileIndex } from './hex';
import { handicapLoss } from './map/unitEra';
import { empireOfPlayer } from './empires';
import { isBarbarian } from './barbarians';
import { capitalFallLine } from './buyCity';
import { withThe } from './resources';
import type { Event, Faction, Hex, PlayerView, UnitKind, UnitView } from './types';

/** An enemy army this close to a city (and not yet beside it) raises the early warning. */
const APPROACH_RANGE = 3;
/** Enemies in the army needed for the early warning; one scout-sized visitor is not an army. */
const ARMY_SIZE = 2;
/** The forecast gives up beyond this many turns ("holds for now"). */
const HORIZON = 12;

export interface CityStrikeAllocation {
  /** Raw `damage_to_defender` reported by core (`hit.walls + hit.hp + hit.past`). */
  damage: number;
  /** Portion absorbed by standing Walls. */
  walls: number;
  /** Walls HP immediately before and after this strike (null when `wallsBefore` is unknown). */
  wallsBefore: number | null;
  wallsAfter: number | null;
  /** Portion debited from city health (capped at observed city HP loss across all strikes). */
  hp: number;
  /** Overflow past 0 city HP (carried to garrison / bombard spill). */
  past: number;
}

export interface CityDamageAllocation {
  /** Whether Walls/HP debits could be attributed reliably; false when starting bars are unknown on a 0-HP outcome. */
  splitKnown: boolean;
  hpBefore: number;
  hpAfter: number;
  hpLost: number;
  wallsBefore: number | null;
  wallsAfter: number | null;
  wallsLost: number;
  strikes: CityStrikeAllocation[];
}

/**
 * Shared damage allocation routine for a city's battles in a single turn.
 * Core reports `damage_to_defender = hit.walls + hit.hp + hit.past`, so standing Walls consume
 * damage first, then city health up to the observed health loss, and any remainder carried past 0 HP.
 * Never infers Walls from unchanged 0 HP; when starting HP is unknown on a 0-HP outcome, marks
 * `splitKnown = false` so callers report total damage only rather than inventing health debits.
 */
export function allocateCityDamage(
  damages: readonly number[],
  hpAfter: number,
  hpBefore: number | null,
  wallsBefore: number | null,
): CityDamageAllocation {
  const totalRaw = damages.reduce((s, d) => s + d, 0);
  const knownHp = hpBefore !== null && hpBefore >= hpAfter ? hpBefore : null;
  const observedHpLost = knownHp !== null ? knownHp - hpAfter : null;

  if (knownHp === null && hpAfter <= 0 && (wallsBefore === null || totalRaw > wallsBefore)) {
    return {
      splitKnown: false,
      hpBefore: hpAfter,
      hpAfter,
      hpLost: 0,
      wallsBefore,
      wallsAfter: wallsBefore,
      wallsLost: 0,
      strikes: damages.map((damage) => ({ damage, walls: 0, wallsBefore: null, wallsAfter: null, hp: 0, past: damage })),
    };
  }

  let wallsBudget = 0;
  let hasWallsBar = false;
  if (wallsBefore !== null && wallsBefore > 0) {
    wallsBudget = observedHpLost !== null
      ? Math.min(wallsBefore, Math.max(0, totalRaw - observedHpLost))
      : Math.min(wallsBefore, totalRaw);
    hasWallsBar = wallsBudget > 0;
  } else if (wallsBefore === null && knownHp !== null && hpAfter > 0 && observedHpLost! < totalRaw) {
    // Only infer Walls when the city survived with positive HP (`hpAfter > 0`) and lost less HP than raw damage.
    wallsBudget = totalRaw - observedHpLost!;
  }

  const hpBudget = observedHpLost !== null ? observedHpLost : Math.max(0, totalRaw - wallsBudget);
  let wallsRem = wallsBudget;
  let wallsCur = hasWallsBar ? wallsBefore! : null;
  let hpRem = hpBudget;

  const strikes: CityStrikeAllocation[] = damages.map((damage) => {
    const walls = Math.min(wallsRem, damage);
    wallsRem -= walls;
    const wBefore = wallsCur;
    const wAfter = wallsCur !== null ? wallsCur - walls : null;
    if (wAfter !== null) wallsCur = wAfter;
    const remAfterWalls = damage - walls;
    const hp = Math.min(hpRem, remAfterWalls);
    hpRem -= hp;
    const past = remAfterWalls - hp;
    return { damage, walls, wallsBefore: wBefore, wallsAfter: wAfter, hp, past };
  });

  const wallsLost = wallsBudget - wallsRem;
  const resolvedHpBefore = knownHp !== null ? knownHp : hpAfter + (hpBudget - hpRem);
  const hpLost = resolvedHpBefore - hpAfter;

  return {
    splitKnown: true,
    hpBefore: resolvedHpBefore,
    hpAfter,
    hpLost,
    wallsBefore: hasWallsBar ? wallsBefore : null,
    wallsAfter: hasWallsBar ? wallsBefore! - wallsLost : null,
    wallsLost,
    strikes,
  };
}

/** Last turn's hits on one city, from its visible battle events. */
export interface CityHit {
  city: number;
  /** The city's owner, from the battle event (its Walls go by that empire's name). */
  owner?: number;
  /** Whether Walls/HP debits could be separated; false when starting bars are unknown on a 0-HP outcome. */
  splitKnown?: boolean;
  /** Sum of raw `damage_to_defender` across all strikes on this city. */
  rawDamage?: number;
  /** HP before the first hit and after the last, as the battle events report them. */
  before: number;
  after: number;
  lost: number;
  /** Walls HP before the first hit and after the last, when standing Walls absorbed any damage. */
  wallsBefore?: number;
  wallsAfter?: number;
  wallsLost?: number;
  /** The units that struck it, once each, in order of first strike. A city's own shot is not an attacker. */
  attackers: { unit: number; owner: number; kind: UnitKind | null }[];
  /** Where the first attacker stood, for the report's arrow. */
  from: Hex | null;
  /** Hits in order: attacker unit, damage and HP left, for the line's details. */
  strikes: {
    unit: number;
    owner: number;
    kind: UnitKind | null;
    damage: number;
    /** Portion of `damage` absorbed by standing Walls. */
    wallsDamage?: number;
    /** Portion of `damage` debited from city health (capped at observed health loss). */
    hpDamage?: number;
    /** Portion of `damage` carried past 0 city health. */
    pastDamage?: number;
    left: number;
    ranged: boolean;
  }[];
}

/**
 * Every team city that took damage in these events, in the order first hit. `mine` says whose
 * cities count (the viewer's team); `kindOf` names an attacker's unit kind when the viewer knows it;
 * `hpBefore` and `wallsBefore` are the city's HP and Walls HP at the start of the turn when the
 * view before it is known. One stage's attacks are all aimed from the same snapshot, so every
 * Battle of a stage reports the same HP left: without the earlier view the starting HP is the HP
 * left plus every hit (more than it really had when a hit overshoots 0).
 */
export function cityHits(
  events: readonly Event[],
  mine: (owner: number) => boolean,
  kindOf: (unit: number) => UnitKind | null,
  hpBefore?: (city: number) => number | null,
  wallsBefore?: (city: number) => number | null,
): CityHit[] {
  const out = new Map<number, CityHit>();
  for (const e of events) {
    if (e.type !== 'Battle' || e.defender.kind !== 'City' || !mine(e.defender.owner) || mine(e.attacker_owner) || e.damage_to_defender <= 0) continue;
    if (typeof e.attacker !== 'number') continue;
    const id = e.defender.city;
    const kind = kindOf(e.attacker);
    let hit = out.get(id);
    if (!hit) {
      hit = { city: id, owner: e.defender.owner, before: 0, after: e.defender_hp_after, lost: 0, attackers: [], from: e.attacker_at ?? null, strikes: [] };
      out.set(id, hit);
    }
    hit.after = Math.min(hit.after, e.defender_hp_after);
    if (!hit.attackers.some((a) => a.unit === e.attacker)) hit.attackers.push({ unit: e.attacker, owner: e.attacker_owner, kind });
    hit.strikes.push({ unit: e.attacker, owner: e.attacker_owner, kind, damage: e.damage_to_defender, left: e.defender_hp_after, ranged: e.ranged });
  }
  for (const hit of out.values()) {
    const alloc = allocateCityDamage(
      hit.strikes.map((s) => s.damage),
      hit.after,
      hpBefore?.(hit.city) ?? null,
      wallsBefore?.(hit.city) ?? null,
    );
    hit.splitKnown = alloc.splitKnown;
    hit.rawDamage = hit.strikes.reduce((sum, s) => sum + s.damage, 0);
    hit.before = alloc.hpBefore;
    hit.lost = alloc.hpLost;
    if (alloc.wallsLost > 0) {
      hit.wallsLost = alloc.wallsLost;
      if (alloc.wallsBefore !== null && alloc.wallsAfter !== null) {
        hit.wallsBefore = alloc.wallsBefore;
        hit.wallsAfter = alloc.wallsAfter;
      }
    }
    alloc.strikes.forEach((a, i) => {
      hit.strikes[i].wallsDamage = a.walls;
      hit.strikes[i].hpDamage = a.hp;
      hit.strikes[i].pastDamage = a.past;
    });
  }
  return [...out.values()];
}

/** The hits of the turn that just resolved, for the viewer's team, from the views either side of it. */
export function hitsForTurn(events: readonly Event[], before: PlayerView | null, after: PlayerView): CityHit[] {
  const ours = teamIds(after);
  const kinds = new Map([...(before?.units ?? []), ...after.units].map((u) => [u.id, u.kind]));
  const hp = new Map((before?.cities ?? []).map((c) => [c.id, c.hp]));
  const walls = new Map((before?.cities ?? []).map((c) => [c.id, c.walls_hp ?? 0]));
  return cityHits(events, (o) => ours.has(o), (id) => kinds.get(id) ?? null, (id) => hp.get(id) ?? null, (id) => walls.get(id) ?? null);
}

/** "the Mongols and Rome", "the barbarians": whose units these are, as a sentence names them. */
export function fromText(owners: readonly number[], name: (id: number) => string): string {
  const names = [...new Set(owners)].map((id) => (isBarbarian(id) ? 'the barbarians' : name(id)));
  return names.length < 2 ? (names[0] ?? '') : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`;
}

const plural = (name: string, n: number) => (n === 1 ? name : pluralUnit(name));

/** "3 Spearmen", "2 Spearmen and an Archer"; unknown kinds count as units. */
export function forceText(kinds: readonly ({ kind: UnitKind | null; faction?: Faction })[]): string {
  const counts = new Map<string, number>();
  for (const k of kinds) {
    const name = k.kind ? itemName({ kind: 'Unit', unit: k.kind }, k.faction) : 'unseen unit';
    counts.set(name, (counts.get(name) ?? 0) + 1);
  }
  const parts = [...counts].map(([name, n]) => (n === 1 ? `${/^[AEIOU]/i.test(name) ? 'an' : 'a'} ${name}` : `${n} ${plural(name, n)}`));
  return parts.length < 2 ? (parts[0] ?? '') : `${parts.slice(0, -1).join(', ')} and ${parts.at(-1)}`;
}

export type SiegeLevel = 'now' | 'soon' | 'holding' | 'quiet';

export interface Forecast {
  /** Turns until the city is taken at this pace, or null when it is not on course to fall. */
  turns: number | null;
  /** Turns until it is taken if the hostile units still on their way join the attack from the turn after next,
   * when that is sooner than `turns` (the worst case the player should plan for). */
  joinTurns?: number;
  /** The headline: "Falls next turn unless reinforced". */
  text: string;
  /** The same in a few words for the turn's call to action: "falls next turn", "falls in about 2 turns". */
  short: string;
  /** The math behind it, in words (pillar 5). */
  detail: string;
  /** How loudly to say it: `now` falls next turn, `soon` within 3, `holding` otherwise. */
  level: SiegeLevel;
}

export interface CityAlarm {
  kind: 'attack' | 'approach';
  cityId: number;
  name: string;
  hp: number;
  maxHp: number;
  /** The Walls bar in front of the city's health (0 when it has none or they are broken). */
  walls: number;
  /** The owner's name for that bar ("Walls", Switzerland's "Alpine Redoubt"). */
  wallsName: string;
  wallsMax: number;
  /** Last turn's hit, when the turn report is at hand (null after a load). */
  hit: CityHit | null;
  /** The city took damage last turn (from the report or the city's own record). */
  attackedLastTurn: boolean;
  /** Hostile units that can strike it next turn: beside it, or ranged within range. */
  attackers: UnitView[];
  /** The rest of the hostile army within `APPROACH_RANGE`, still on its way. */
  approaching: UnitView[];
  /** Expected damage per turn at average rolls. */
  perTurn: number;
  /** What that does to the Walls bar while it stands (Siege-aware, core `wall_damage_percent`). */
  wallsPerTurn: number;
  forecast: Forecast;
  /** What else goes with the city: a Byzantine capital's fall ends the empire. */
  stake?: string;
  /** What the attackers are, in words: "3 Spearmen". */
  force: string;
  /** Whose they are, in a sentence: "the Mongols", "the barbarians". */
  from: string;
  /** The same as a label, by name alone: "Mongols", "Barbarians". Only an attack's heading shows it. */
  fromLabel?: string;
}

const teamIds = (view: PlayerView) => new Set(view.players.filter((p) => p.team === view.team).map((p) => p.id));
const factionOf = (view: PlayerView, owner: number): Faction | undefined => view.players.find((p) => p.id === owner)?.faction;

/** Visible military units that can strike this team's cities: at war with it (scouts are no army). Barbarians count: raiders
 * strike a city whose Walls can't fire (`rules::barbarians::raid_plan`); `isThreat` spares the Celts. */
function hostileUnits(view: PlayerView): UnitView[] {
  const ours = teamIds(view);
  return view.units.filter((u) => u.military && u.kind !== 'Scout' && u.hp > 0 && !ours.has(u.owner) && isThreat(view, u.owner));
}

/** How a hostile unit can strike a city next turn: ranged from within its range, or melee beside it. */
function strikeMode(u: UnitView, city: { pos: UnitView['pos'] }): 'ranged' | 'melee' | null {
  const d = distance(u.pos, city.pos);
  // A mounted archer beside the city charges (it can take it); a pure shooter fires.
  if (u.ranged > 0 && d <= Math.max(1, u.range) && !(d === 1 && attacksInMelee(u.kind))) return 'ranged';
  if (d === 1 && u.strength > 0) return 'melee';
  return null;
}

/** A unit's strength in a strike on a city tile. Charging the city itself (not its garrison), a horse pays core's mounted penalty (`combat::mounted_city_penalty`); armour pays core's close-terrain penalty (`combat::armour_close_terrain_penalty`) against both the city and its garrison. */
function strikeStrength(view: PlayerView, u: UnitView, mode: 'ranged' | 'melee', atCity: boolean): number {
  const faction = factionOf(view, u.owner);
  if (mode === 'ranged') return unitRangedStrength(u.kind, u.hp, faction, u.level ?? 0, view.rule_experiments).total - handicapLoss(u, u.ranged);
  const f = faction ?? 'India';
  const penalty = (atCity ? mountedCityPenalty(f, u.kind, false) : 0) + armourCloseTerrainPenalty(f, u.kind, false, 'Plains', true);
  return unitAttackStrength(u.kind, u.hp, faction, u.level ?? 0, view.rule_experiments).total - penalty - handicapLoss(u, u.strength);
}

/**
 * The capture forecast from public numbers: each attacker's damage at an average roll against the
 * city's defense (which falls as it is wounded), turn by turn. At 0 HP an ungarrisoned city is
 * taken by the next melee attacker, a garrisoned one when the garrison falls too. Cities do not
 * heal while an enemy is adjacent. `potential`: nothing has hit the city yet, so the words say what could
 * happen if they attack, never that hits are landing (#1665).
 */
export function captureForecast(view: PlayerView, cityId: number, attackers: readonly UnitView[], joining: readonly UnitView[] = [], potential = false): { forecast: Forecast; perTurn: number; wallsPerTurn: number } {
  const city = view.cities.find((c) => c.id === cityId)!;
  const modes = attackers.map((u) => ({ u, mode: strikeMode(u, city) })).filter((m): m is { u: UnitView; mode: 'ranged' | 'melee' } => m.mode !== null);
  // Units still on their way spend next turn closing in and strike from the turn after, as if beside the city.
  const joiners = joining.map((u) => ({ u, mode: u.ranged > 0 && !attacksInMelee(u.kind) ? 'ranged' as const : u.strength > 0 ? 'melee' as const : null }))
    .filter((m): m is { u: UnitView; mode: 'ranged' | 'melee' } => m.mode !== null);
  const later = [...modes, ...joiners];
  const at = (t: number) => (t <= 1 ? modes : later);
  if (!modes.length) return { perTurn: 0, wallsPerTurn: 0, forecast: { turns: null, level: 'quiet', text: 'No enemy in reach', short: 'no enemy in reach', detail: `${city.name} regains ${CITY_HEAL} health a turn while no enemy stands next to it.` } };
  const wound = (h: number) => idiv(CITY_HP - h, 20);
  const defense = (hp: number) => Math.max(1, city.strength + wound(city.hp) - wound(hp));
  const melee = modes.some((m) => m.mode === 'melee');
  // Breakable Walls: each attacker's share of a hit that lands on the Walls bar follows the engine's
  // `wall_damage_percent` (half without Siege, more with partial Siege, all of it when Siege covers the
  // Walls). A unit's Siege tier comes from its owner's techs, which the defender cannot see, so bought
  // Siege counts as covering these Walls: the worst case. Covered attackers also skip the Walls' strength.
  const tier = city.walls_level || wallTierOf(city);
  const owner = view.players.find((p) => p.id === city.owner);
  const wallsStrength = tier > 0
    ? city.strength
      - cityDefenseCovered(city.population, tier, tier, city.hp, owner?.faction, (owner?.era ?? 1) - 1).total
    : 0;
  const coveredOf = (u: UnitView) => (u.siege || builtInSiege(u.kind as UnitKind) ? tier : 0);
  const hitOf = (m: { u: UnitView; mode: 'ranged' | 'melee' }, hp: number) =>
    damage(strikeStrength(view, m.u, m.mode, true), Math.max(1, defense(hp) - (coveredOf(m.u) > 0 ? wallsStrength : 0)), 100);
  const pctOf = (u: UnitView) => (tier > 0 ? wallDamagePercent(tier, coveredOf(u)) : 100);
  const turnDamage = (hp: number) => modes.reduce((sum, m) => sum + hitOf(m, hp), 0);
  const first = turnDamage(city.hp);
  const garrison = view.units.find((u) => u.military && teamIds(view).has(u.owner) && hexEq(u.pos, city.pos)) ?? null;
  const garrisonTerrain = garrison ? (view.tiles[tileIndex(garrison.pos, view.width, view.height)]?.terrain ?? 'Plains') : 'Plains';
  const garrisonFaction = garrison ? factionOf(view, garrison.owner) : undefined;
  // Turn by turn, attacker by attacker (ranged before melee, matching core resolution):
  // wear Walls, then city HP, then garrison; overflow from breaking Walls or dropping city HP
  // to 0 carries into the next layer in the same strike (matching core `combat::carried_share`).
  let hp = city.hp, grHp = garrison?.hp ?? 0, zeroTurn: number | null = hp <= 0 ? 0 : null, fell: number | null = null;
  let walls = city.walls_hp ?? 0;
  const firstWallLoss = modes.reduce((sum, m) => sum + Math.floor((hitOf(m, city.hp) * pctOf(m.u)) / 100), 0);
  const hitGarrison = (m: { u: UnitView; mode: 'ranged' | 'melee' }, defHp: number) => {
    if (!garrison) return damage(strikeStrength(view, m.u, m.mode, false), 1, 100);
    const shot = m.mode === 'ranged';
    const atkBonus = fightClassBonus(m.u.kind, garrison.kind, true, shot, factionOf(view, m.u.owner)).bonus;
    const defBonus = fightClassBonus(garrison.kind, m.u.kind, false, shot, garrisonFaction).bonus;
    const def = unitDefenseStrength(garrison.kind, Math.max(1, defHp), garrisonTerrain, garrison.fortify, garrisonFaction, garrison.level ?? 0, view.rule_experiments).total - handicapLoss(garrison, garrison.strength) + defBonus;
    return damage(strikeStrength(view, m.u, m.mode, false) + atkBonus, def, 100);
  };
  for (let t = 1; t <= HORIZON && fell === null; t++) {
    const turn = at(t);
    for (const stage of [turn.filter((m) => m.mode === 'ranged'), turn.filter((m) => m.mode === 'melee')]) {
      // Simultaneous resolution within each stage: defense reads the stage-start HP snapshot
      // (matching `rules/battle.rs`), while remaining Walls, city HP, and garrison HP are consumed per strike.
      const stageHp = hp, stageGrHp = grHp;
      for (const m of stage) {
        const base = hitOf(m, stageHp);
        let rem = base;
        let hitCityLayer = false;
        if (walls > 0) {
          hitCityLayer = true;
          const pct = pctOf(m.u);
          const toWalls = Math.floor((rem * pct) / 100);
          if (toWalls < walls) { walls -= toWalls; continue; }
          const used = pct > 0 ? Math.ceil((walls * 100) / pct) : rem;
          walls = 0;
          rem = Math.max(0, rem - used);
        }
        if (hp > 0) {
          hitCityLayer = true;
          if (rem < hp) { hp -= rem; continue; }
          rem -= hp;
          hp = 0;
          if (zeroTurn === null) zeroTurn = t;
        }
        if (grHp > 0) {
          if (hitCityLayer) {
            if (rem > 0 && base > 0) {
              grHp = Math.max(0, grHp - Math.floor((hitGarrison(m, stageGrHp) * Math.min(rem, base)) / base));
            }
          } else {
            grHp = Math.max(0, grHp - hitGarrison(m, stageGrHp));
          }
        }
        if (hp <= 0 && grHp <= 0 && m.mode === 'melee') { fell = t; break; }
      }
      if (fell !== null) break;
    }
  }
  const standing = (city.walls_hp ?? 0) > 0;
  const wallLoss = firstWallLoss;
  const force = forceText(modes.map((m) => ({ kind: m.u.kind, faction: factionOf(view, m.u.owner) })));
  // The bar under the owner's own name: Walls are plural, a faction's single fort is not ("its Alpine Redoubt loses").
  const wallsName = itemName({ kind: 'Building', building: 'Walls' }, factionOf(view, city.owner));
  const plural = wallsName === 'Walls';
  const lose = potential ? 'could lose' : standing && plural ? 'lose' : 'loses';
  const ifAttacked = potential ? (modes.length === 1 ? ' if it attacks' : ' if they attack') : '';
  const sum = standing
    ? `${city.name}'s ${wallsName} ${lose} about ${wallLoss} a turn to ${force}${ifAttacked}. Once ${plural ? 'they break' : 'it breaks'}, hits land on ${city.name}'s ${city.hp} health`
    : `${city.name} ${lose} about ${first} health a turn to ${force}${ifAttacked}. ${city.name} doesn't heal while enemies stand next to it`;
  // Barbarians never keep a city: they burn it, or loot a capital (`rules::barbarians::burns`).
  const raiders = modes.every((m) => isBarbarian(m.u.owner));
  const fate = raiders ? (city.is_capital || city.original_capital ? 'barbarians loot it' : 'barbarians burn it') : 'it is taken';
  const guard = garrison ? ` Its ${itemName({ kind: 'Unit', unit: garrison.kind }, factionOf(view, garrison.owner))} (${garrison.hp} health) must fall before ${fate}.` : ` ${city.name} has no garrison.`;
  // One sentence for what enemies beside the city stop (UI review of #2183).
  const wallsNote = standing ? ` While enemies stand next to it, ${city.name} doesn't heal and its ${wallsName} ${plural ? "don't" : "doesn't"} repair.` : '';
  const detail = `${sum}.${wallsNote}${guard}${melee ? '' : raiders ? " Ranged units wear it down but can't break in." : " Ranged units wear it down but can't take it."}`;
  if (fell !== null) {
    const when = fell <= 1 ? 'next turn' : `in about ${fell} turns`;
    const text = potential ? `Could fall ${when} if attacked` : fell <= 1 ? 'Falls next turn unless reinforced' : `Holds about ${fell} turns unless reinforced`;
    return { perTurn: first, wallsPerTurn: wallLoss, forecast: { turns: fell, text, short: `${potential ? 'could fall' : 'falls'} ${when}`, detail, level: fell <= 1 ? 'now' : fell <= 3 ? 'soon' : 'holding' } };
  }
  if (!melee && zeroTurn !== null) {
    const when = zeroTurn <= 1 ? 'next turn' : `in about ${zeroTurn} turns`;
    return { perTurn: first, wallsPerTurn: wallLoss, forecast: { turns: null,
      short: city.hp <= 0 ? 'at 0 health' : `${potential ? 'could reach ' : ''}0 health ${zeroTurn <= 1 ? 'next turn' : `in about ${zeroTurn} turns`}`,
      text: city.hp <= 0 ? 'At 0 health; no melee unit to take it yet' : potential ? `Could drop to 0 health ${when} if attacked; no melee unit to take it yet` : `Drops to 0 health ${when}; no melee unit to take it yet`,
      detail, level: zeroTurn <= 1 ? 'soon' : 'holding' } };
  }
  return { perTurn: first, wallsPerTurn: wallLoss, forecast: { turns: null, short: 'holding for now', text: standing ? `Holds for now: its ${wallsName} ${lose} about ${wallLoss} a turn` : `Holds for now: it ${potential ? 'could lose' : 'loses'} about ${first} health a turn`, detail, level: 'holding' } };
}

/**
 * The forecast with the hostile units still on their way folded in: when they would take the city sooner
 * than the units already beside it, the headline gives both counts and the alarm is as loud as the sooner one.
 */
function withJoiners(alone: Forecast, joined: Forecast, k: number, potential = false): Forecast {
  if (joined.turns === null || (alone.turns !== null && joined.turns >= alone.turns)) return alone;
  const n = joined.turns, who = k === 1 ? 'the enemy unit nearby joins' : `the ${k} enemy units nearby join`;
  const sooner = n <= 1 ? 'next turn' : `in about ${n} turns`;
  // Ranged units alone only wear it to 0 health: one deadline in the headline, the 0-health estimate in the detail.
  const rangedOnly = alone.turns === null && /0 health/.test(alone.short);
  const text = rangedOnly ? `Ranged attacks alone can't take it. It falls ${sooner} if ${who}` : `${alone.text}. It falls ${sooner} if ${who}`;
  const short = alone.turns !== null ? `${potential ? 'could fall' : 'falls'} in ${n}–${alone.turns} turns` : `may fall ${sooner}`;
  const level: SiegeLevel = n <= 1 ? 'now' : n <= 3 ? 'soon' : 'holding';
  const rank = { now: 0, soon: 1, holding: 2, quiet: 3 };
  return { ...alone, joinTurns: n, text, short, level: rank[level] < rank[alone.level] ? level : alone.level,
    detail: `${rangedOnly ? `${alone.text}. ` : ''}${alone.detail} If ${who}, it falls ${sooner}.` };
}

/**
 * One alarm per team city that took damage last turn or has an enemy beside it (or in ranged
 * reach), then an early warning for each other city an enemy army is closing on. Most urgent first.
 * `lastHits` are the hits of the turn that just resolved (`hitsForTurn`; null after a load).
 */
export function citiesUnderAttack(view: PlayerView, lastHits: readonly CityHit[] | null): CityAlarm[] {
  if (view.finished || view.players.find((p) => p.id === view.me)?.alive === false) return [];
  const ours = teamIds(view);
  const hostileAll = hostileUnits(view);
  const hits = new Map((lastHits ?? []).map((h) => [h.city, h]));
  const out: CityAlarm[] = [];
  for (const city of view.cities) {
    if (!ours.has(city.owner)) continue;
    const stake = capitalFallLine(view, city) ?? undefined;
    // Raiders never strike a city whose Walls can fire (`rules::barbarians::raid_plan`), so they raise no alarm there.
    const walled = (city.walls_max_hp ?? 0) > 0 && city.hp > 0;
    const hostile = walled ? hostileAll.filter((u) => !isBarbarian(u.owner)) : hostileAll;
    const attackers = hostile.filter((u) => strikeMode(u, city) !== null);
    const hit = hits.get(city.id) ?? null;
    const attackedLastTurn = !!hit || !!city.detail?.attacked_last_turn;
    const nearby = hostile.filter((u) => distance(u.pos, city.pos) <= APPROACH_RANGE && !attackers.includes(u));
    if (attackers.length || attackedLastTurn) {
      // Nothing has hit it yet: an enemy in reach is a threat, so the forecast says what could happen (#1665).
      const potential = !attackedLastTurn;
      const { forecast: alone, perTurn, wallsPerTurn } = captureForecast(view, city.id, attackers, [], potential);
      const forecast = attackers.length && nearby.length ? withJoiners(alone, captureForecast(view, city.id, attackers, nearby, potential).forecast, nearby.length, potential) : alone;
      out.push({ kind: 'attack', cityId: city.id, name: city.name, hp: city.hp, maxHp: city.max_hp, walls: city.walls_hp ?? 0, wallsName: itemName({ kind: 'Building', building: 'Walls' }, factionOf(view, city.owner)), wallsMax: city.walls_max_hp ?? 0, hit, attackedLastTurn, attackers, approaching: nearby, perTurn, wallsPerTurn, forecast, ...(stake ? { stake } : {}),
        force: forceText(attackers.map((u) => ({ kind: u.kind, faction: factionOf(view, u.owner) }))),
        from: fromText(attackers.map((u) => u.owner), (id) => withThe(empireOfPlayer(view, id))),
        fromLabel: [...new Set(attackers.map((u) => u.owner))].map((id) => (isBarbarian(id) ? 'Barbarians' : empireOfPlayer(view, id))).join(', ') });
      continue;
    }
    // Early warning: an army (two or more of one empire) within three tiles, not yet beside the city.
    const byOwner = new Map<number, UnitView[]>();
    for (const u of nearby) byOwner.set(u.owner, [...(byOwner.get(u.owner) ?? []), u]);
    const army = [...byOwner.values()].filter((g) => g.length >= ARMY_SIZE).sort((a, b) => b.length - a.length)[0];
    if (!army) continue;
    const nearest = Math.min(...army.map((u) => distance(u.pos, city.pos)));
    out.push({ kind: 'approach', cityId: city.id, name: city.name, hp: city.hp, maxHp: city.max_hp, walls: city.walls_hp ?? 0, wallsName: itemName({ kind: 'Building', building: 'Walls' }, factionOf(view, city.owner)), wallsMax: city.walls_max_hp ?? 0, hit: null, attackedLastTurn: false, attackers: [], approaching: army, perTurn: 0, wallsPerTurn: 0, ...(stake ? { stake } : {}),
      force: forceText(army.map((u) => ({ kind: u.kind, faction: factionOf(view, u.owner) }))),
      from: fromText(army.map((u) => u.owner), (id) => withThe(empireOfPlayer(view, id))),
      forecast: { turns: null, level: 'soon', short: `army ${nearest} tiles away`, text: `Reaches it ${nearest <= 2 ? 'next turn' : 'in about 2 turns'}: reinforce or prepare`,
        detail: `${forceText(army.map((u) => ({ kind: u.kind, faction: factionOf(view, u.owner) })))} stand${army.length === 1 ? 's' : ''} ${nearest} tiles from ${city.name}, ${army.length} units${army.every((u) => isBarbarian(u.owner)) ? '' : ', at War with you'}.` } });
  }
  const rank = (a: CityAlarm) => (a.kind === 'attack' ? 0 : 10) + { now: 0, soon: 1, holding: 2, quiet: 3 }[a.forecast.level];
  // A city ranged units will wear down to 0 health comes after any that falls, before one that is only holding.
  const falls = (a: CityAlarm) => Math.min(a.forecast.joinTurns ?? Infinity, a.forecast.turns ?? Infinity, /0 health/.test(a.forecast.short) ? 998 : 999);
  return out.sort((a, b) => rank(a) - rank(b) || falls(a) - falls(b) || a.hp - b.hp || a.cityId - b.cityId);
}

/** Cities the map should draw alarmed: the attacked ones (an approaching army only warns in This Turn). */
export function alarmedCities(alarms: readonly CityAlarm[]): Map<number, SiegeLevel> {
  return new Map(alarms.filter((a) => a.kind === 'attack').map((a) => [a.cityId, a.forecast.level]));
}
