import { hasBuilding, RULES } from '../data';
import { hexAt, tileIndex } from '../hex';
import type { Resource } from '../types';
import type { MCity, MKnownCity, MState } from './fixtureState';

// Translate fixture data only, including what each team has already observed.
// Write bitset words as exact decimal u64s, never lossy JavaScript numbers. After
// loading, WASM save strings stay opaque on every round trip.
// Fixtures use the current core save version.
// Each spread at the end of an object is what the fixture doesn't name (`stateFromCore` leaves the named fields out of it).
type Land = NonNullable<MState['land']>[number];
/** Only an improved tile has a kind of improvement, and only that can be pillaged. */
const landOf = (rest: Land | null | undefined, improved: boolean): Land => improved ? { ...rest } : { ...rest, terrain_improvement: undefined, pillaged: undefined };
/** Only a strategic resource has an amount in the ground, and only a tile without a resource can be one that ran out. */
const groundOf = (rest: Land, resource: Resource | null | undefined): Land => ({ ...rest,
  ...(!resource || !RULES.supply.strategic.some((r) => r === resource) ? { deposit_size: undefined, dug: undefined, low_warned: undefined } : {}), ...(resource ? { emptied: undefined } : {}) });
/** A remembered city's fields the fixture doesn't name. A test may also put a whole city in memory. */
const seenRest = (c: MKnownCity | MCity) => 'foundedTurn' in c ? {} : (({ buildings: _b, wallsLevel: _w, isCapital: _c, pos: _p, ...rest }) => rest)(c);
/** A city without the fixture's own names for its fields. */
const cityRest = ({ food: _a, prod: _b, productionQueue: _c, productionBanked: _d, productionQueueNotified: _e, lastPurchaseTurn: _f, lastAttackedTurn: _g, grownTiles: _h, tilesClaimed: _i, isCapital: _j, originalCapital: _k, foundedTurn: _l, wallsLevel: _m, ...rest }: MCity) => rest;

export function coreFixture(s: MState): string {
  // Every empire starts knowing the technologies its game's tree leaves out (core `data::skipped_techs`).
  const leftOut = (s.setup as { rule_experiments?: { industry?: boolean } }).rule_experiments?.industry ? RULES.industry.techsLeftOut : RULES.techsLeftOut;
  const orNone = <T>(v: T | null | undefined) => v ?? undefined;
  return JSON.stringify({
    save_version: RULES.saveVersion, mission_edition: 6,
    world_age: s.world_age ?? 1,
    ...(s.barbarians ? { barbarians: s.barbarians } : {}),
    diplomacy: s.diplomacy,
    // A seat that names no level plays by the plain rules, also if a test hands it to an AI later: the core's default, the stored 'Normal' (Easy on screen), is handicapped.
    setup: { ...s.setup, players: s.setup.players.map((p) => (p.difficulty ? p : { ...p, difficulty: 'Hard' })) }, turn: s.turn, winner: s.winner, finished: s.finished,
    ...(s.wondersDiscovered?.length ? { wonders_discovered: s.wondersDiscovered.map((i) => hexAt(i, s.width)) } : {}),
    map: { width: s.width, height: s.height, tiles: s.terrain.map((terrain, i) => ({
      terrain, ruin: !!s.ruin[i], owner: s.owner[i] < 0 ? null : s.owner[i], city: s.tileCity[i] < 0 ? null : s.tileCity[i],
      ...(s.wonder?.[i] ? { wonder: s.wonder[i] } : {}),
      ...(s.landmark?.[i] ? { landmark: s.landmark[i] } : {}),
      ...(s.resource?.[i] ? { resource: s.resource[i] } : {}),
      ...(s.improved?.[i] ? { improved: true } : {}),
      ...(s.road?.[i] ? { road: s.road[i] } : {}),
      ...groundOf(landOf(s.land?.[i], !!s.improved?.[i]), s.resource?.[i]),
    })), ...(s.roadHub ? { road_hub: s.roadHub } : {}), ...(s.roaded ? { roaded: true } : {}), ...s.mapRest },
    players: s.players.map((p) => {
      const words = Array<bigint>(Math.ceil(s.terrain.length / 64)).fill(0n);
      for (let i = 0; i < p.explored.length; i++) if (p.explored[i]) words[Math.floor(i / 64)] |= 1n << BigInt(i % 64);
      const observedCities = new Map(Object.values(s.knownCities?.[p.team] ?? {}).map((c) => [tileIndex(c.pos, s.width, s.height), c]));
      const tile_memory = p.explored.map((explored, i) => {
        if (!explored && !s.knownTerrain?.[p.team]?.[i]) return null;
        const c = observedCities.get(i), owner = s.knownOwner[p.team]?.[i] ?? -1;
        return {
          owner: owner < 0 ? null : owner, ruin: s.knownRuins?.[p.team]?.[i] === 1,
          ...(s.knownImproved?.[p.team]?.[i] === 1 ? { improved: true } : {}),
          city: c ? { id: c.id, owner: c.owner, name: c.name, population: c.population, hp: c.hp,
            walls: hasBuilding(c.buildings, 'Walls'), walls_level: c.wallsLevel ?? (hasBuilding(c.buildings, 'Walls') ? 1 : 0), is_capital: c.isCapital, ...(seenRest(c) as object) } : null,
          ...landOf(s.knownRest?.[p.team]?.[i], s.knownImproved?.[p.team]?.[i] === 1),
        };
      });
      const { isHuman: _a, science: _b, research: _c, settlersTrained: _d, militaryPurchases: _e, factionGoalDone: _f, hallCity: _g, diwanCity: _h, coloniaCity: _i, tombWork: _j, tombTurns: _k,
        tombCity: _l, freeTechsPending: _m, freeTechsFrom: _n, citiesBought: _o, veteransRetired: _p, scienceHistory: _q, aggressive: _r, start: _s, citiesNamed: _t, explored: _u, techs: _v, missions: _w, stock: _x, ...rest } = p;
      return {
        id: p.id, name: p.name, faction: p.faction, team: p.team, is_human: p.isHuman, alive: p.alive,
        gold: p.gold, science_stored: p.science, researching: p.research, research_queue: p.research_queue, techs: [...new Set([...p.techs, ...leftOut])],
        explored: { len: s.terrain.length, words }, tile_memory, ruins_explored: 0,
        settlers_trained: p.settlersTrained, military_purchases: p.militaryPurchases ?? 0, science_history: p.scienceHistory,
        faction_goal_done: p.factionGoalDone,
        hall_city: orNone(p.hallCity),
        diwan_city: orNone(p.diwanCity),
        colonia_city: orNone(p.coloniaCity),
        tomb_work: p.tombWork || undefined,
        tomb_turns: p.tombTurns || undefined,
        tomb_city: orNone(p.tombCity),
        cities_bought: p.citiesBought || undefined,
        free_techs_pending: p.freeTechsPending || undefined,
        veterans_retired: p.veteransRetired || undefined,
        free_techs_from: orNone(p.freeTechsFrom),
        missions: p.missions && Object.keys(p.missions).length ? p.missions : undefined,
        // Core leaves out a kind with none.
        stock: p.stock && Object.fromEntries(Object.entries(p.stock).filter(([, n]) => n)),
        ...(rest as object),
      };
    }),
    cities: Object.fromEntries(s.cities.map((c) => [c.id, {
      id: c.id, owner: c.owner, founder: c.founder, name: c.name, pos: c.pos, population: c.population,
      food_stored: c.food, production_stored: c.prod, producing: c.producing, bought: c.bought,
      // Core omits an empty bank.
      production_banked: c.productionBanked?.length ? c.productionBanked : undefined,
      production_queue: c.productionQueue ?? [], production_queue_notified: c.productionQueueNotified ?? [],
      last_purchase_turn: c.lastPurchaseTurn ?? null,
      last_attacked_turn: c.lastAttackedTurn,
      buildings: c.buildings, walls_level: c.wallsLevel ?? (hasBuilding(c.buildings, 'Walls') ? 1 : 0), hp: c.hp, grown_tiles: c.grownTiles, tiles_claimed: c.tilesClaimed,
      is_capital: c.isCapital, original_capital: c.originalCapital || undefined, founded_turn: c.foundedTurn, resistance: c.resistance, ...(cityRest(c) as object),
    }])),
    units: Object.fromEntries(s.units.map(({ moves, fresh: _, ...u }) => [u.id, {
      id: u.id, owner: u.owner, kind: u.kind, pos: u.pos, hp: u.hp, moves_left: moves,
      path: [], path_stop_on_block: false, automation: null, needs_orders: false, standing_order: null, xp: 0, ...(u as object),
    }])),
    next_unit_id: s.nextUnitId, next_city_id: s.nextCityId,
    // Core omits the map while nobody holds a VP target.
    ...(s.vpHolds && Object.keys(s.vpHolds).length ? { vp_holds: s.vpHolds } : {}),
    // Core omits the list until a team has fought.
    ...(s.fought?.length ? { fought: [...s.fought].sort((a, b) => a - b) } : {}),
    ...(s.eraFirsts && Object.keys(s.eraFirsts).length ? { era_firsts: s.eraFirsts } : {}),
    ...s.rest,
  }, (_, value) => typeof value === 'bigint' ? { fixture_u64: value.toString() } : value)
    .replace(/\{"fixture_u64":"(-?\d+)"\}/g, '$1');
}
