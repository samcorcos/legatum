// A city under attack is never a surprise (user, 2026-10-08, playtest Switzerland T59: "this was
// the first turn I realized this city was even under attack"). The selection and forecast logic
// behind every surface that says so: the This Turn item, the map banner and the turn-report line.
// Public numbers only: the player's fogged view (city HP and defense, visible units, war status)
// plus last turn's visible events and `CityDetail.attacked_last_turn` (which survives a save).
import { atWar, isThreat, relationWith } from './diplomacy';
import { armourCloseTerrainPenalty, CITY_HEAL, CITY_HP, cityDefenseCovered, damage, fightClassBonus, idiv, mountedCityPenalty, unitAttackStrength, unitDefenseStrength, unitRangedStrength, wallDamagePercent } from './combat';
import { attacksInMelee, builtInSiege, HOPLITE_PHALANX_STRENGTH, isWaterTerrain, itemName, pluralUnit, unitStatsFor, unitTileMoveCost, wallTierOf } from './data';
import { distance, hexAt, hexEq, neighbors, tileIndex } from './hex';
import { handicapLoss } from './map/unitEra';
import { hasUnbridgedRiver, ignoresRoughTerrain, standingBonus } from './path';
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
  /** Turns until it is taken if the hostile units still on their way join the attack (units that can
   * reach a free tile beside the city and strike this turn count from turn 1, the rest from turn 2),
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

/** Core `data::is_hoplite_rules`: a Spartan Spearman while the phalanx rule is on. */
function isHoplite(view: PlayerView, u: Pick<UnitView, 'owner' | 'kind'>): boolean {
  return factionOf(view, u.owner) === 'Sparta'
    && u.kind === 'Spearman'
    && !view.rule_experiments?.faction_rules_off?.includes('sparta_phalanx');
}

interface PositionedUnit {
  id: number;
  owner: number;
  kind: UnitKind;
  pos: Hex;
}

/** Core `rules::battle::has_phalanx_neighbour`: another visible friendly Hoplite stands on an adjacent tile. */
function hasPhalanxAt(view: PlayerView, u: Pick<UnitView, 'id' | 'owner' | 'kind'>, pos: Hex, units: readonly PositionedUnit[]): boolean {
  if (!isHoplite(view, u)) return false;
  return units.some((o) => o.id !== u.id && o.owner === u.owner && isHoplite(view, o) && distance(pos, o.pos) === 1);
}

/** Core `rules::movement::can_step`: a unit may step if it has moves left and either pays the cost or still has full base moves. */
function canStep(movesLeft: number, maxMoves: number, cost: number): boolean {
  return movesLeft > 0 && (movesLeft >= cost || movesLeft === maxMoves);
}

/** Mirrors core `GameState::passage_allowed` for any visible unit owner without peeking hidden state. */
function canPassBorder(view: PlayerView, moverOwner: number, tileOwner: number | null): boolean {
  if (tileOwner === null || moverOwner === tileOwner || atWar(view, tileOwner, moverOwner)) return true;
  if (isBarbarian(moverOwner)) return false;
  const a = view.players.find((p) => p.id === moverOwner)?.team;
  const b = view.players.find((p) => p.id === tileOwner)?.team;
  if (a === undefined || b === undefined) return false;
  if (a === b || relationWith(view, b, a)?.state === 'Alliance') return true;
  const [lo, hi] = a < b ? [a, b] : [b, a];
  return (view.diplomacy?.open_borders ?? []).some(([x, y]) => x === lo && y === hi);
}

/** Whether `otherOwner` is on the same team or allied with `moverOwner` (barbarians have no allies). */
function isFriendlyOwner(view: PlayerView, moverOwner: number, otherOwner: number): boolean {
  if (moverOwner === otherOwner) return true;
  if (isBarbarian(moverOwner) || isBarbarian(otherOwner)) return false;
  const a = view.players.find((p) => p.id === moverOwner)?.team;
  const b = view.players.find((p) => p.id === otherOwner)?.team;
  if (a === undefined || b === undefined) return false;
  return a === b || relationWith(view, b, a)?.state === 'Alliance';
}

/** Core `GameState::unit_step_cost_from` for any visible unit without peeking hidden enemy tech. */
function unitStepCost(
  view: PlayerView,
  u: Pick<UnitView, 'kind' | 'owner' | 'max_moves'>,
  from: Hex,
  to: Hex,
  canEmbark: boolean,
  canOcean: boolean,
): number | null {
  const ti = tileIndex(to, view.width, view.height);
  if (ti < 0 || ti >= view.tiles.length) return null;
  const t = view.tiles[ti];
  if (!t?.explored) return null;
  if (t.terrain === 'Ocean') return canOcean ? 1 : null;
  if (t.terrain === 'Coast') return canEmbark ? 1 : null;
  const base = unitTileMoveCost(view, t.terrain, t.road, u.owner);
  if (base === null) return null;
  const fi = tileIndex(from, view.width, view.height);
  const fromTile = fi >= 0 ? view.tiles[fi] : undefined;
  // Both shore transitions (embarking onto water or disembarking onto passable land) cost 1 move.
  if (isWaterTerrain(fromTile?.terrain)) return 1;
  const terrainCost = ignoresRoughTerrain(view, u) && (t.terrain === 'Hills' || t.terrain === 'Forest') ? 1 : base;
  const river = hasUnbridgedRiver(view, from, to) ? 1 : 0;
  return terrainCost + river;
}

/**
 * Free tiles beside `cityPos` that melee joiner `u` can reach on Turn 1 and still melee-attack
 * `cityPos` in the same turn, mapped to the minimum movement steps (rounds) needed to reach each.
 * Uses only explored tiles and visible units (never peeks fog or hidden enemy tech).
 */
function turn1AdjReach(
  view: PlayerView,
  cityPos: Hex,
  u: UnitView,
  allUnits: readonly UnitView[],
  canEmbark: boolean,
  canOcean: boolean,
): Map<number, number> {
  const reach = new Map<number, number>();
  if (!u.military || u.hp <= 0 || u.strength <= 0 || !attacksInMelee(u.kind) || u.occupation_lock != null) return reach;
  const startIdx = tileIndex(u.pos, view.width, view.height);
  if (startIdx < 0 || startIdx >= view.tiles.length) return reach;
  const maxMoves = u.max_moves ?? unitStatsFor(factionOf(view, u.owner) ?? 'India', u.kind).moves;
  if (maxMoves <= 0) return reach;
  const startMoves = maxMoves + standingBonus(view, u.pos, u.owner);
  if (startMoves <= 1) return reach;

  const cityAdj = new Set<number>();
  for (const h of neighbors(cityPos)) {
    const i = tileIndex(h, view.width, view.height);
    if (i >= 0 && i < view.tiles.length) cityAdj.add(i);
  }
  const tileBlocked = new Set<number>();
  const tilePassThrough = new Set<number>();
  for (const c of view.cities) {
    const ci = tileIndex(c.pos, view.width, view.height);
    if (ci < 0) continue;
    if (!isFriendlyOwner(view, u.owner, c.owner)) tileBlocked.add(ci);
    else if (c.owner !== u.owner && view.players.find((p) => p.id === c.owner)?.team !== view.players.find((p) => p.id === u.owner)?.team) {
      tilePassThrough.add(ci);
    }
  }
  for (const o of allUnits) {
    if (o.id === u.id || o.hp <= 0) continue;
    const oi = tileIndex(o.pos, view.width, view.height);
    if (oi < 0) continue;
    if (!isFriendlyOwner(view, u.owner, o.owner)) tileBlocked.add(oi);
    else if (o.military) tilePassThrough.add(oi);
  }

  // Key by (tileIdx, hopping, steps) -> best remaining moves. `steps` is bounded by `startMoves` (< 16).
  const best = new Map<number, number>();
  const key = (idx: number, hopping: number, steps: number) => ((idx * 2 + hopping) * 16) + steps;
  const dominated = (idx: number, hopping: number, steps: number, moves: number) => {
    for (let s = 0; s <= steps; s++) {
      if ((best.get(key(idx, hopping, s)) ?? -1) >= moves) return true;
    }
    return false;
  };
  const queue: { idx: number; hopping: number; steps: number; moves: number }[] = [{ idx: startIdx, hopping: 0, steps: 0, moves: startMoves }];
  best.set(key(startIdx, 0, 0), startMoves);

  while (queue.length) {
    let bestPos = 0;
    for (let i = 1; i < queue.length; i++) {
      if (queue[i].moves > queue[bestPos].moves || (queue[i].moves === queue[bestPos].moves && queue[i].steps < queue[bestPos].steps)) bestPos = i;
    }
    const cur = queue.splice(bestPos, 1)[0];
    if ((best.get(key(cur.idx, cur.hopping, cur.steps)) ?? -1) > cur.moves) continue;
    const fromHex = hexAt(cur.idx, view.width);
    for (const nbHex of neighbors(fromHex)) {
      const nb = tileIndex(nbHex, view.width, view.height);
      if (nb < 0 || nb >= view.tiles.length || tileBlocked.has(nb)) continue;
      const nbTile = view.tiles[nb];
      if (!nbTile?.explored || !canPassBorder(view, u.owner, nbTile.owner)) continue;
      const cost = unitStepCost(view, u, fromHex, nbHex, canEmbark, canOcean);
      if (cost === null) continue;
      const pass = tilePassThrough.has(nb);
      if (cur.hopping || pass) {
        // Core `path::hop`: crossing friendly military units requires paying the full hop cost.
        if (cur.moves < cost) continue;
        const left = cur.moves - cost;
        if (left <= 0) continue;
        const nextHopping = pass ? 1 : 0;
        const nextSteps = pass ? cur.steps : cur.steps + 1;
        if (nextSteps >= 16 || dominated(nb, nextHopping, nextSteps, left)) continue;
        best.set(key(nb, nextHopping, nextSteps), left);
        if (!nextHopping && cityAdj.has(nb)) {
          const atkCost = unitStepCost(view, u, nbHex, cityPos, canEmbark, canOcean);
          if (atkCost !== null && canStep(left, maxMoves, atkCost)) {
            const prev = reach.get(nb);
            if (prev === undefined || nextSteps < prev) reach.set(nb, nextSteps);
          }
        }
        queue.push({ idx: nb, hopping: nextHopping, steps: nextSteps, moves: left });
      } else {
        if (!canStep(cur.moves, maxMoves, cost)) continue;
        const left = Math.max(0, cur.moves - cost);
        if (left <= 0) continue;
        const nextSteps = cur.steps + 1;
        if (nextSteps >= 16 || dominated(nb, 0, nextSteps, left)) continue;
        best.set(key(nb, 0, nextSteps), left);
        if (cityAdj.has(nb)) {
          const atkCost = unitStepCost(view, u, nbHex, cityPos, canEmbark, canOcean);
          if (atkCost !== null && canStep(left, maxMoves, atkCost)) {
            const prev = reach.get(nb);
            if (prev === undefined || nextSteps < prev) reach.set(nb, nextSteps);
          }
        }
        queue.push({ idx: nb, hopping: 0, steps: nextSteps, moves: left });
      }
    }
  }
  return reach;
}

/** A unit's strength in a strike on a city tile. Charging the city itself (not its garrison), a horse pays core's mounted penalty (`combat::mounted_city_penalty`); armour pays core's close-terrain penalty (`combat::armour_close_terrain_penalty`) against both the city and its garrison; a Spartan Hoplite beside another friendly Hoplite adds `HOPLITE_PHALANX_STRENGTH`. */
function strikeStrength(view: PlayerView, u: UnitView, mode: 'ranged' | 'melee', atCity: boolean, phalanx = false): number {
  const faction = factionOf(view, u.owner);
  if (mode === 'ranged') return unitRangedStrength(u.kind, u.hp, faction, u.level ?? 0, view.rule_experiments).total - handicapLoss(u, u.ranged);
  const f = faction ?? 'India';
  const penalty = (atCity ? mountedCityPenalty(f, u.kind, false) : 0) + armourCloseTerrainPenalty(f, u.kind, false, 'Plains', true);
  const bonus = phalanx && isHoplite(view, u) ? HOPLITE_PHALANX_STRENGTH : 0;
  return unitAttackStrength(u.kind, u.hp, faction, u.level ?? 0, view.rule_experiments).total + bonus - penalty - handicapLoss(u, u.strength);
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
  const joiners = joining.map((u) => ({ u, mode: u.ranged > 0 && !attacksInMelee(u.kind) ? 'ranged' as const : u.strength > 0 && attacksInMelee(u.kind) ? 'melee' as const : null }))
    .filter((m): m is { u: UnitView; mode: 'ranged' | 'melee' } => m.mode !== null && m.u.hp > 0 && m.u.occupation_lock == null);
  if (!modes.length) return { perTurn: 0, wallsPerTurn: 0, forecast: { turns: null, level: 'quiet', text: 'No enemy in reach', short: 'no enemy in reach', detail: `${city.name} regains ${CITY_HEAL} health a turn while no enemy stands next to it.` } };

  // Build visible unit roster with passed-in `attackers`/`joining` positions overlaid so synthetic callers work accurately.
  const rosterById = new Map<number, UnitView>();
  for (const u of view.units) if (u.hp > 0) rosterById.set(u.id, u);
  for (const m of modes) if (m.u.hp > 0) rosterById.set(m.u.id, m.u);
  for (const j of joiners) rosterById.set(j.u.id, j.u);
  const allUnits = [...rosterById.values()];
  const startPositions: PositionedUnit[] = allUnits.map((u) => ({ id: u.id, owner: u.owner, kind: u.kind, pos: u.pos }));

  // Never probe hidden enemy research: only project water routes for empires with a unit visibly embarked right now.
  const visiblyEmbarked = new Set<number>();
  const visiblyOcean = new Set<number>();
  for (const u of allUnits) {
    const ti = tileIndex(u.pos, view.width, view.height);
    const terr = ti >= 0 ? view.tiles[ti]?.terrain : undefined;
    if (isWaterTerrain(terr)) visiblyEmbarked.add(u.owner);
    if (terr === 'Ocean') visiblyOcean.add(u.owner);
  }

  // Assign melee joiners that can reach a free tile beside the city and still attack on Turn 1 to distinct free tiles
  // via bipartite matching (strongest first; Hoplites prefer tiles adjacent to another friendly Hoplite).
  const turn1Candidates = joiners
    .filter((j) => j.mode === 'melee' && distance(j.u.pos, city.pos) > 1)
    .map((j) => ({
      ...j,
      reach: turn1AdjReach(view, city.pos, j.u, allUnits, visiblyEmbarked.has(j.u.owner), visiblyOcean.has(j.u.owner)),
      hoplite: isHoplite(view, j.u),
      power: strikeStrength(view, j.u, 'melee', true, isHoplite(view, j.u)),
    }))
    .filter((c) => c.reach.size > 0)
    .sort((a, b) => b.power - a.power || Math.min(...a.reach.values()) - Math.min(...b.reach.values()) || a.u.id - b.u.id);

  const ownerOfTile = new Map<number, number>(); // adjTileIdx -> index in turn1Candidates
  const tileOrderFor = (idx: number): number[] => {
    const c = turn1Candidates[idx];
    const tiles = [...c.reach.keys()];
    if (!c.hoplite) return tiles.sort((a, b) => c.reach.get(a)! - c.reach.get(b)! || a - b);
    const existingFriendlyHopliteHexes = modes.filter((m) => m.u.owner === c.u.owner && isHoplite(view, m.u)).map((m) => m.u.pos);
    for (const [ti, ci] of ownerOfTile) {
      if (ci !== idx && turn1Candidates[ci].hoplite && turn1Candidates[ci].u.owner === c.u.owner) {
        existingFriendlyHopliteHexes.push(hexAt(ti, view.width));
      }
    }
    const otherHopliteTiles = new Set<number>();
    for (let k = 0; k < turn1Candidates.length; k++) {
      if (k === idx || !turn1Candidates[k].hoplite || turn1Candidates[k].u.owner !== c.u.owner) continue;
      for (const ti of turn1Candidates[k].reach.keys()) otherHopliteTiles.add(ti);
    }
    const score = (ti: number) => {
      const h = hexAt(ti, view.width);
      if (existingFriendlyHopliteHexes.some((p) => distance(h, p) === 1)) return 2;
      for (const oti of otherHopliteTiles) {
        if (oti !== ti && distance(h, hexAt(oti, view.width)) === 1) return 1;
      }
      return 0;
    };
    return tiles.sort((a, b) => score(b) - score(a) || c.reach.get(a)! - c.reach.get(b)! || a - b);
  };
  const tryMatch = (ci: number, seen: Set<number>): boolean => {
    for (const ti of tileOrderFor(ci)) {
      if (seen.has(ti)) continue;
      seen.add(ti);
      const prev = ownerOfTile.get(ti);
      if (prev === undefined || tryMatch(prev, seen)) {
        ownerOfTile.set(ti, ci);
        return true;
      }
    }
    return false;
  };
  for (let i = 0; i < turn1Candidates.length; i++) tryMatch(i, new Set());

  const turn1Landing = new Map<number, { adj: Hex; steps: number }>();
  for (const [ti, ci] of ownerOfTile) {
    const c = turn1Candidates[ci];
    turn1Landing.set(c.u.id, { adj: hexAt(ti, view.width), steps: c.reach.get(ti)! });
  }
  // If a melee joiner is somehow already adjacent (direct caller), treat it as attacking in Round 1.
  const directAdjacentJoiners = joiners.filter((j) => j.mode === 'melee' && distance(j.u.pos, city.pos) === 1);
  const turn1Joiners = turn1Candidates
    .filter((c) => turn1Landing.has(c.u.id))
    .map((c) => ({ u: c.u, mode: 'melee' as const, ...turn1Landing.get(c.u.id)! }));

  // Turn 2+ positions: Turn-1 joiners stand on their landing tiles; remaining melee joiners take remaining free passable
  // tiles beside the city (preferring phalanx adjacency for Hoplites).
  const turn2PosById = new Map<number, Hex>();
  for (const u of allUnits) turn2PosById.set(u.id, u.pos);
  for (const j of turn1Joiners) turn2PosById.set(j.u.id, j.adj);
  const occupiedAdjTurn2 = new Set<number>();
  for (const [id, pos] of turn2PosById) {
    const u = rosterById.get(id);
    if (u?.military && distance(pos, city.pos) === 1) {
      const ti = tileIndex(pos, view.width, view.height);
      if (ti >= 0) occupiedAdjTurn2.add(ti);
    }
  }
  const adjHexes = neighbors(city.pos).filter((h) => {
    const ti = tileIndex(h, view.width, view.height);
    return ti >= 0 && ti < view.tiles.length && view.tiles[ti]?.explored;
  });
  for (const j of joiners) {
    if (j.mode !== 'melee' || turn1Landing.has(j.u.id) || distance(j.u.pos, city.pos) === 1 || j.u.occupation_lock != null) continue;
    const canEmbark = visiblyEmbarked.has(j.u.owner);
    const canOcean = visiblyOcean.has(j.u.owner);
    const free = adjHexes.filter((h) => {
      const ti = tileIndex(h, view.width, view.height);
      if (occupiedAdjTurn2.has(ti)) return false;
      const t = view.tiles[ti];
      if (!canPassBorder(view, j.u.owner, t.owner)) return false;
      if (view.cities.some((c) => hexEq(c.pos, h) && !isFriendlyOwner(view, j.u.owner, c.owner))) return false;
      if (allUnits.some((o) => o.id !== j.u.id && hexEq(o.pos, h) && !isFriendlyOwner(view, j.u.owner, o.owner))) return false;
      // Check terrain passability of tile `h` itself (using `h` as both ends to avoid spurious river penalty).
      return unitStepCost(view, j.u, h, h, canEmbark, canOcean) !== null;
    });
    if (!free.length) continue;
    const hop = isHoplite(view, j.u);
    const friendlyHopliteHexes = hop
      ? allUnits.filter((o) => o.id !== j.u.id && o.owner === j.u.owner && isHoplite(view, o)).map((o) => turn2PosById.get(o.id) ?? o.pos)
      : [];
    free.sort((a, b) => {
      const pa = hop && friendlyHopliteHexes.some((p) => distance(a, p) === 1) ? 1 : 0;
      const pb = hop && friendlyHopliteHexes.some((p) => distance(b, p) === 1) ? 1 : 0;
      return pb - pa || distance(j.u.pos, a) - distance(j.u.pos, b) || tileIndex(a, view.width, view.height) - tileIndex(b, view.width, view.height);
    });
    turn2PosById.set(j.u.id, free[0]);
    occupiedAdjTurn2.add(tileIndex(free[0], view.width, view.height));
  }
  const turn2Positions: PositionedUnit[] = allUnits.map((u) => ({ id: u.id, owner: u.owner, kind: u.kind, pos: turn2PosById.get(u.id) ?? u.pos }));

  const later = [...modes, ...joiners];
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
  const hitOf = (m: { u: UnitView; mode: 'ranged' | 'melee' }, hp: number, phalanx: boolean) =>
    damage(strikeStrength(view, m.u, m.mode, true, phalanx), Math.max(1, defense(hp) - (coveredOf(m.u) > 0 ? wallsStrength : 0)), 100);
  const pctOf = (u: UnitView) => (tier > 0 ? wallDamagePercent(tier, coveredOf(u)) : 100);
  const first = modes.reduce((sum, m) => sum + hitOf(m, city.hp, hasPhalanxAt(view, m.u, m.u.pos, startPositions)), 0);
  const garrison = view.units.find((u) => u.military && teamIds(view).has(u.owner) && hexEq(u.pos, city.pos)) ?? null;
  const garrisonTerrain = garrison ? (view.tiles[tileIndex(garrison.pos, view.width, view.height)]?.terrain ?? 'Plains') : 'Plains';
  const garrisonFaction = garrison ? factionOf(view, garrison.owner) : undefined;
  // Turn by turn, stage by stage (ranged before melee, then Turn-1 joiner movement rounds, matching core resolution):
  // wear Walls, then city HP, then garrison; overflow from breaking Walls or dropping city HP
  // to 0 carries into the next layer in the same strike (matching core `combat::carried_share`).
  let hp = city.hp, grHp = garrison?.hp ?? 0, zeroTurn: number | null = hp <= 0 ? 0 : null, fell: number | null = null;
  let walls = city.walls_hp ?? 0;
  const firstWallLoss = modes.reduce((sum, m) => sum + Math.floor((hitOf(m, city.hp, hasPhalanxAt(view, m.u, m.u.pos, startPositions)) * pctOf(m.u)) / 100), 0);
  const hitGarrison = (m: { u: UnitView; mode: 'ranged' | 'melee' }, defHp: number, atkPhalanx: boolean, defPhalanx: boolean) => {
    if (!garrison) return damage(strikeStrength(view, m.u, m.mode, false, atkPhalanx), 1, 100);
    const shot = m.mode === 'ranged';
    const atkBonus = fightClassBonus(m.u.kind, garrison.kind, true, shot, factionOf(view, m.u.owner)).bonus;
    const defBonus = fightClassBonus(garrison.kind, m.u.kind, false, shot, garrisonFaction).bonus
      + (defPhalanx ? HOPLITE_PHALANX_STRENGTH : 0);
    const def = unitDefenseStrength(garrison.kind, Math.max(1, defHp), garrisonTerrain, garrison.fortify, garrisonFaction, garrison.level ?? 0, view.rule_experiments).total - handicapLoss(garrison, garrison.strength) + defBonus;
    return damage(strikeStrength(view, m.u, m.mode, false, atkPhalanx) + atkBonus, def, 100);
  };
  const applyStage = (
    t: number,
    stage: readonly { u: UnitView; mode: 'ranged' | 'melee'; pos: Hex }[],
    positions: readonly PositionedUnit[],
  ) => {
    if (!stage.length || fell !== null) return;
    // Simultaneous resolution within each stage: defense reads the stage-start HP snapshot
    // (matching `rules/battle.rs`), while remaining Walls, city HP, and garrison HP are consumed per strike.
    const stageHp = hp, stageGrHp = grHp;
    const defPhalanx = !!garrison && hasPhalanxAt(view, garrison, garrison.pos, positions);
    for (const m of stage) {
      const atkPhalanx = hasPhalanxAt(view, m.u, m.pos, positions);
      const base = hitOf(m, stageHp, atkPhalanx);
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
            grHp = Math.max(0, grHp - Math.floor((hitGarrison(m, stageGrHp, atkPhalanx, defPhalanx) * Math.min(rem, base)) / base));
          }
        } else {
          grHp = Math.max(0, grHp - hitGarrison(m, stageGrHp, atkPhalanx, defPhalanx));
        }
      }
      if (hp <= 0 && grHp <= 0 && m.mode === 'melee') { fell = t; break; }
    }
  };
  const turn1StepRounds = [...new Set(turn1Joiners.map((j) => j.steps))].sort((a, b) => a - b);
  for (let t = 1; t <= HORIZON && fell === null; t++) {
    if (t === 1) {
      applyStage(t, modes.filter((m) => m.mode === 'ranged').map((m) => ({ ...m, pos: m.u.pos })), startPositions);
      applyStage(t, [...modes.filter((m) => m.mode === 'melee'), ...directAdjacentJoiners].map((m) => ({ ...m, pos: m.u.pos })), startPositions);
      for (const s of turn1StepRounds) {
        if (fell !== null) break;
        const roundPositions: PositionedUnit[] = [];
        for (const u of allUnits) {
          const moved = turn1Landing.get(u.id);
          if (!moved) roundPositions.push({ id: u.id, owner: u.owner, kind: u.kind, pos: u.pos });
          else if (moved.steps <= s) roundPositions.push({ id: u.id, owner: u.owner, kind: u.kind, pos: moved.adj });
        }
        const roundAttackers = turn1Joiners.filter((j) => j.steps === s).map((j) => ({ u: j.u, mode: j.mode, pos: j.adj }));
        applyStage(t, roundAttackers, roundPositions);
      }
    } else {
      const turn2WithPos = later.map((m) => ({ ...m, pos: turn2PosById.get(m.u.id) ?? m.u.pos }));
      applyStage(t, turn2WithPos.filter((m) => m.mode === 'ranged'), turn2Positions);
      applyStage(t, turn2WithPos.filter((m) => m.mode === 'melee'), turn2Positions);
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
