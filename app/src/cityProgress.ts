// What a city is working toward, read from the core's forecasts (CityDetail). The city panel, the
// map banners and the turn report all read these, so the numbers agree everywhere. Nothing here
// forecasts on its own.
import { itemName, projectPercent, sameItem, TERRAIN_NAME, terrainYieldsFor, WORK_RADIUS } from './data';
import { bearing } from './empires';
import { distance, tileIndex } from './hex';
import { nileYields } from './resources';
import type { CityDetail, CityView, CityYields, Faction, Hex, PlayerView, ProductionItem, ProductionStall, Terrain, Yields } from './types';

type GrowthState = 'growing' | 'starving' | 'stagnant' | 'shortage' | 'resisting';

export interface GrowthProgress {
  stored: number;
  needed: number;
  state: GrowthState;
  /** Turns to the next population while growing; turns to losing one while starving. */
  turns: number | null;
  /** What the next population unlocks (e.g. the Settler at 2), if anything. */
  unlocks: ProductionItem[];
}

/** Items gated at exactly this population, from the core's `population_unlocks`. */
function unlocksAt(d: CityDetail, population: number): ProductionItem[] {
  return (d.population_unlocks ?? []).filter((u) => u.population === population).map((u) => u.item);
}

/**
 * `preview` lets the city panel pass its forecast for a not-yet-submitted build (which changes
 * the worked tiles); otherwise the core's `turns_to_grow` and `turns_to_starve` are used.
 */
export function growthProgress(city: CityView, preview?: { turnsToGrow: number | null; surplus: number; razing?: boolean }): GrowthProgress | null {
  const d = city.detail;
  if (!d) return null;
  const razing = preview?.razing ?? !!city.razing;
  const grow = razing ? null : (preview ? preview.turnsToGrow : d.turns_to_grow);
  // A not-yet-submitted build changes the worked tiles: the panel previews its surplus with core's
  // growth rule (rules/cities.rs grow_city: a deficit below 0 stored Food costs a population).
  // Voluntary razing pauses the entire growth/starvation phase (rules/cities.rs process_cities).
  const starve = razing ? null
    : preview ? (preview.surplus < 0 && city.population > 1 ? Math.floor(d.food_stored / -preview.surplus) + 1 : null)
    : d.turns_to_starve ?? null;
  const surplus = preview ? preview.surplus : null;
  const state: GrowthState = d.resistance > 0 ? 'resisting'
    : razing ? 'stagnant'
    : grow !== null ? 'growing'
    : starve !== null ? 'starving'
    : city.population <= 1 && (surplus ?? d.yields.total.food - 2) < 0 ? 'shortage' : 'stagnant';
  return {
    stored: d.food_stored,
    needed: d.growth_threshold,
    state,
    turns: state === 'growing' ? grow : state === 'starving' ? starve : null,
    unlocks: unlocksAt(d, city.population + 1),
  };
}

const foodTakenOn = (y: CityYields, label: string): number => -(y.sources.find((s) => s.label.startsWith(label))?.yields.food ?? 0);
/** The surplus Food an Egyptian city's build takes this turn (core `economy::nile`), 0 when none. */
export const nileBuildFood = (y: CityYields): number => foodTakenOn(y, 'The Nile: surplus Food builds');
/** The surplus Food the Royal Tomb takes from a city with nothing in production, or on Grow; a build's is on the Nile's line. */
export const tombFood = (y: CityYields): number => foodTakenOn(y, 'The Royal Tomb:');

/** The yields once the Royal Tomb is paused: what it took comes back. */
export function withoutTomb(y: CityYields): CityYields {
  const taken = y.sources.find((s) => s.label.startsWith('The Royal Tomb:'))?.yields;
  if (!taken) return y;
  const { food, production } = y.total;
  return { ...y, total: { ...y.total, food: food - taken.food, production: production - taken.production }, sources: y.sources.filter((s) => s.yields !== taken) };
}

export interface ClaimSummary {
  tile: Hex;
  /** Worked by the claiming city as soon as it is claimed. */
  worked: boolean;
  /** Another city of this empire that will receive and work an out-of-reach claim. */
  handoffTo: string | null;
  /** Hex distance from the city: the ring the claim fills. */
  ring: number;
  /** "Plains W": the tile's terrain and its bearing from the city. */
  place: string;
  /** What it adds to the claiming city; zero for a claim that passes to another city. */
  yields: Yields;
  /** "claims Plains W": the territory bar's phrase (the ring is in its tooltip, the yields sit under the bar). */
  text: string;
  /** The yields as words, its recipient, or "no yield · blocks rivals". */
  effect: string;
}

const YIELD_NAMES: [keyof Yields, string][] = [['food', 'Food'], ['production', 'Production'], ['gold', 'Gold'], ['science', 'Science']];

/** "+2 Food, +1 Production" for a tile's yields; "no yield" when it has none. */
export function yieldsText(y: Yields): string {
  const parts = YIELD_NAMES.filter(([k]) => y[k] !== 0).map(([k, name]) => `${y[k] > 0 ? '+' : ''}${y[k]} ${name}`);
  return parts.length ? parts.join(', ') : 'no yield';
}

/** Changed yields as before → after (e.g. "Food 2 → 4"). */
export function yieldChangeText(before: Yields, after: Yields): string {
  const parts = YIELD_NAMES.filter(([k]) => after[k] !== before[k]).map(([k, name]) => `${name} ${before[k]} → ${after[k]}`);
  return parts.length ? parts.join(', ') : 'no yield change';
}

/** Before → after yield forecast for building a bare-terrain improvement on a tile (with Egypt Nile rounding). */
export function terrainYieldChange(
  faction: Faction | undefined,
  terrain: Terrain | null | undefined,
  gain: Yields,
): string | null {
  if (!faction || !terrain) return null;
  const rawBefore = terrainYieldsFor(faction, terrain);
  const before = nileYields(faction, rawBefore);
  const after = nileYields(faction, {
    food: rawBefore.food + gain.food,
    production: rawBefore.production + gain.production,
    gold: rawBefore.gold + gain.gold,
    science: rawBefore.science + gain.science,
  });
  if (before.food === after.food && before.production === after.production && before.gold === after.gold && before.science === after.science) {
    return null;
  }
  return yieldChangeText(before, after);
}

/**
 * Population is territory: each growth claims the city's next tile (`next_claim` on CityDetail), so
 * the growth bar is the territory bar. Names the tile and its ring, and what it adds, or says it
 * passes to another own city within range, or only blocks rivals beyond all work radii.
 */
export function claimSummary(city: CityView, view: PlayerView): ClaimSummary | null {
  const claim = city.detail?.next_claim;
  if (!claim) return null;
  const terrain = view.tiles[tileIndex(claim.tile, view.width, view.height)]?.terrain;
  const place = `${terrain ? TERRAIN_NAME[terrain] : 'Unexplored'} ${bearing(city.pos, claim.tile)}`;
  const ring = distance(city.pos, claim.tile);
  const recipient = !claim.worked ? view.cities
    .filter((other) => other.owner === city.owner && other.id !== city.id)
    .map((other) => ({ city: other, distance: distance(claim.tile, other.pos) }))
    .filter(({ distance: d }) => d <= WORK_RADIUS)
    .sort((a, b) => a.distance - b.distance || a.city.id - b.city.id)[0]?.city : undefined;
  // The core quotes the tile's own yields; Egypt's Nile adds 50% Food and drops its Production.
  const tileYields = nileYields(view.players.find((p) => p.id === city.owner)?.faction, claim.yields);
  const yields = claim.worked ? tileYields : { food: 0, production: 0, gold: 0, science: 0 };
  return {
    tile: claim.tile, worked: claim.worked, handoffTo: recipient?.name ?? null, ring, place, yields,
    text: `claims ${place}`,
    effect: claim.worked ? yieldsText(tileYields) : recipient ? `worked by ${recipient.name} after Ready` : 'no yield · blocks rivals',
  };
}

/** "6 worked · 9 owned": the city's tiles at work against the tiles it holds (centre excluded from both). */
export function territoryCounts(d: CityDetail): { worked: number; owned: number } {
  return { worked: d.yields.worked.length, owned: Math.max(0, d.territory.length - 1) };
}

export function productionStallText(
  stall: ProductionStall | null | undefined,
  item?: ProductionItem | null,
  faction?: Faction,
): string | null {
  if (!stall) return null;
  switch (stall.kind) {
    case 'Population': {
      const subject = item ? itemName(item, faction) : 'This build';
      return `Build stalled: ${subject} needs population ${stall.required} (${stall.available} after growth next turn). Its progress stays banked; grow the city or choose another build.`;
    }
    case 'SpawnBlocked':
      return 'Build stalled: no room for the new unit. Move a unit away from the city.';
  }
}

type ProductionBannerState = 'building' | 'stalled' | 'waiting' | 'idle';

export interface ProductionProgress {
  /** The item to show (producing, else the head of the queue); null only when nothing is queued. */
  item: ProductionItem | null;
  stored: number;
  needed: number;
  state: ProductionBannerState;
  /** Turns to complete, only while actively building and not stalled. */
  turns: number | null;
  /** Why a build can't start, when stalled. */
  stallText: string | null;
}

/**
 * What a city's production banner meter shows: actively building, stalled (can't start, but
 * banks Production), waiting (something is queued but hasn't started), or idle (nothing queued at
 * all - the map banner's attention-grabbing "choose" state).
 */
export function productionProgress(city: CityView, faction?: Faction): ProductionProgress | null {
  const d = city.detail;
  if (!d) return null;
  if (d.producing) {
    const stallText = productionStallText(d.production_stall, d.producing, faction);
    return { item: d.producing, stored: d.production_stored, needed: d.production_cost ?? 0, state: stallText ? 'stalled' : 'building', turns: stallText ? null : d.turns_to_complete, stallText };
  }
  const queued = d.production_queue?.[0] ?? null;
  if (queued) {
    const needed = d.options.find((o) => sameItem(o.item, queued))?.cost ?? d.idle_production_cap;
    return { item: queued, stored: d.production_stored, needed, state: 'waiting', turns: null, stallText: null };
  }
  return { item: null, stored: d.production_stored, needed: d.idle_production_cap, state: 'idle', turns: null, stallText: null };
}

/**
 * A project's per-turn result, shared by the city panel, the Cities overview and the tile card so they cannot drift:
 * the Gold, Science or Food it makes from the city's Production, or how soon Grow grows the city.
 * The amount is the core's own "<Kind> project (N% of …)" breakdown line: the core takes it from Production before
 * decadence and before Science converted to Production, so the final Production total would overstate it.
 */
export function projectRate(
  project: 'Gold' | 'Science' | 'Food' | 'Grow',
  yields: { total: Yields; sources?: { label: string; yields: Yields }[] },
  faction: Faction | undefined,
  population: number,
  growth: { growth_threshold: number; food_stored: number },
): string {
  if (project === 'Grow') {
    const gain = yields.total.food - 2 * population;
    if (gain <= 0) return 'No surplus Food';
    const turns = Math.max(1, Math.ceil((growth.growth_threshold - growth.food_stored) / gain));
    return `Grows in ${turns} turn${turns === 1 ? '' : 's'}`;
  }
  const key = project === 'Gold' ? 'gold' : project === 'Science' ? 'science' : 'food';
  const line = yields.sources?.find((src) => src.label.startsWith(`${project} project (`));
  // A full breakdown drops a zero line, so no line means none made; only a summary view (no sources) estimates.
  const made = line ? line.yields[key]
    : yields.sources?.length ? 0
    : Math.floor(Math.max(0, yields.total.production) * projectPercent(faction, project) / 100);
  return `+${made} ${project}/turn`;
}

/** Grow's line when an item waits behind it: the core grows the city once, then starts that item (never, with no surplus). */
export function growThenText(rate: string, next: string): string {
  return rate.startsWith('Grows in') ? `${rate}, then ${next}` : `${rate}: ${next} waits`;
}
