import { BUILDING_KINDS, UNIT_KINDS, UNIT_STATS, availableToPlayer, itemName, sameItem, unitStatsFor } from '../data';
import type { GrowthProgress } from '../cityProgress';
import { neighbors, tileIndex } from '../hex';
import { recipeMakes, recipeUses } from '../industry';
import { vowelSound } from '../plural';
import type { BuildingKind, CityId, Faction, Hex, IndustryView, PlayerView, ProductionItem, ProductionOption, UnavailableOption, UnitKind } from '../types';
import { shortReason } from '../whereToBuild';

/**
 * Fold only real upgrade paths with no loss of combat or movement capability. A line leads with the
 * most advanced unit the city can start now: a newer one short of its strategic resource (Iron) is
 * the line's `better`, shown under it with the reason, as the AI builds (`best_buildable_in_line`).
 */
export function unitLines(options: ProductionOption[], faction: Faction) {
  const units = options.filter((o) => o.item.kind === 'Unit');
  const startable = units.filter((o) => !o.resource_blocker);
  const parent = (o: ProductionOption): ProductionOption => {
    if (o.item.kind !== 'Unit') return o;
    const stats = unitStatsFor(faction, o.item.unit);
    let kind: UnitKind | null = UNIT_STATS[o.item.unit].upgradesTo;
    let best = o;
    while (kind) {
      const candidate = units.find((u) => u.item.kind === 'Unit' && u.item.unit === kind);
      const next = unitStatsFor(faction, kind);
      if (candidate && next.moves >= stats.moves && next.strength >= stats.strength && next.ranged >= stats.ranged && next.range >= stats.range &&
        (next.strength > stats.strength || next.ranged > stats.ranged || next.moves > stats.moves || next.range > stats.range)) best = candidate;
      kind = UNIT_STATS[kind].upgradesTo;
    }
    return best;
  };
  // Oldest first: the further down the upgrade chain from the main unit, the earlier it is listed.
  const hopsTo = (o: ProductionOption, main: ProductionOption): number => {
    let hops = 0;
    for (let kind: UnitKind | null = o.item.kind === 'Unit' ? o.item.unit : null; kind && !(main.item.kind === 'Unit' && kind === main.item.unit); kind = UNIT_STATS[kind].upgradesTo) hops++;
    return hops;
  };
  // A unit with a startable successor that did not fold it is better at something: its card says what ("3 moves; the Arquebusier has 2").
  const keeps = (o: ProductionOption): string | undefined => {
    if (o.item.kind !== 'Unit') return undefined;
    let later: UnitKind | null = null;
    for (let kind: UnitKind | null = UNIT_STATS[o.item.unit].upgradesTo; kind; kind = UNIT_STATS[kind].upgradesTo) {
      const k = kind;
      if (startable.some((u) => u.item.kind === 'Unit' && u.item.unit === k)) later = k;
    }
    if (!later) return undefined;
    const mine = unitStatsFor(faction, o.item.unit), theirs = unitStatsFor(faction, later);
    const name = itemName({ kind: 'Unit', unit: later }, faction);
    const parts = ([['moves', 'moves'], ['strength', 'strength'], ['ranged', 'ranged strength'], ['range', 'range']] as const)
      .filter(([key]) => mine[key] > theirs[key]).map(([key, label]) => `${mine[key]} ${label}; the ${name} has ${theirs[key]}`);
    return parts.length ? parts.join(' · ') : undefined;
  };
  return units.filter((o) => parent(o) === o).map((top) => {
    const line = units.filter((o) => o !== top && parent(o) === top).sort((a, b) => hopsTo(b, top) - hopsTo(a, top));
    // Short of the resource for the newest unit: lead with the newest one that can start now.
    const lead = top.resource_blocker ? [...line].reverse().find((o) => !o.resource_blocker) : undefined;
    if (!lead) return { main: top, keeps: keeps(top), better: undefined, older: line };
    return { main: lead, keeps: keeps(lead), better: top, older: line.filter((o) => o !== lead) };
  });
}

/** Picker order, as core `all_items`: units, then buildings, then projects. */
function itemOrder(item: ProductionItem): number {
  if (item.kind === 'Unit') return UNIT_KINDS.indexOf(item.unit);
  if (item.kind === 'Building') return 100 + BUILDING_KINDS.indexOf(item.building);
  return 200;
}

export type PickerRow<T> = { row: T; unavailable?: undefined } | { row?: undefined; unavailable: UnavailableOption };

export interface BuildingLineNode {
  entry: { row: ProductionOption; unavailable?: undefined } | { row?: undefined; unavailable: UnavailableOption };
  upgrades: BuildingLineNode[];
}

/** Nest only core-identified, missing in-city building predecessors; preserve picker order. */
export function nestBuildingUpgrades(rows: BuildingLineNode['entry'][]): BuildingLineNode[] {
  const nodes = rows.map((entry) => ({ entry, upgrades: [] as BuildingLineNode[] }));
  const keyOf = (node: BuildingLineNode) => {
    const item = node.entry.row ? node.entry.row.item : node.entry.unavailable!.item;
    return item.kind === 'Building' ? item.building : null;
  };
  const root: BuildingLineNode[] = [];
  for (const node of nodes) {
    const unavailable = node.entry.unavailable;
    const prerequisite = unavailable?.prerequisite_building;
    const parent = prerequisite ? nodes.find((candidate) => keyOf(candidate) === prerequisite) : undefined;
    if (parent && parent !== node) parent.upgrades.push(node);
    else root.push(node);
  }
  return root;
}

/**
 * The builds a "+ Queue after" adds for an upgrade on a building line: every building of `path` (the line from its root
 * down to the upgrade) not yet built here or already queued. An Upgrade Walls counts against the upgrades left
 * (`wallsLeft`), since the queue may hold one per stack.
 */
export function missingForQueue(path: ProductionItem[], buildings: readonly string[], queue: readonly ProductionItem[], wallsLeft: number): ProductionItem[] {
  const isUpgradeWalls = (item: ProductionItem) => item.kind === 'Building' && item.building === 'UpgradeWalls';
  return path.filter((item) => item.kind === 'Building' && !buildings.includes(item.building)
    && (isUpgradeWalls(item) ? queue.filter(isUpgradeWalls).length < wallsLeft : !queue.some((q) => sameItem(q, item))));
}

/** The working Farms a Fertilizer Works would feed. */
export const fertilizerFarms = (o: ProductionOption): number => o.fertilizer_farms?.length ?? 0;

/** Show the engine's local forecast alongside the permanent commitment on both pickers. */
export function industryForecast(o: ProductionOption, city: CityId, industry?: IndustryView | null): string | null {
  if (o.fertilizer_food != null) {
    const farms = fertilizerFarms(o);
    return `+${o.fertilizer_food} Food${farms ? ` from ${farms} Farm${farms === 1 ? '' : 's'}` : ''} · +2 per working Farm`;
  }
  if (o.item.kind !== 'Building' || o.item.building !== 'HaberBoschPlant' || !industry) return null;
  const link = industry.active_corridors?.find(c => c.from === city && !c.blocked_at);
  return `Turns ${recipeUses('Niter')} into ${recipeMakes('Niter')} a turn · makes no Steel${link ? ` · ends ${link.production} Production by road` : ''}`;
}

/** Faction exclusions use structured eligibility; reason wording can change independently. */
export function isPermanentlyUnavailable(u: UnavailableOption, faction: Faction | undefined, industry = false): boolean {
  return faction !== undefined && !availableToPlayer(faction, u.item, industry);
}

/** Greyed-out items take their usual place in a section, without reordering the choosable ones. */
export function withUnavailable<T>(rows: T[], itemOf: (row: T) => ProductionItem, unavailable: UnavailableOption[]): PickerRow<T>[] {
  const out: PickerRow<T>[] = rows.map((row) => ({ row }));
  for (const u of [...unavailable].sort((a, b) => itemOrder(a.item) - itemOrder(b.item))) {
    const at = out.findIndex((r) => itemOrder(r.row ? itemOf(r.row) : r.unavailable!.item) > itemOrder(u.item));
    out.splice(at < 0 ? out.length : at, 0, { unavailable: u });
  }
  return out;
}

const turnsText = (n: number) => `${n} turn${n === 1 ? '' : 's'}`;

/** Plain sentence starters safe to lowercase after a colon; proper nouns, unit/building names and acronyms stay untouched. */
const SENTENCE_STARTER = /^(?:Build|Needs|Requires|Only|Already|Wait(?:s|ing)?|Can['’]t|Cannot|Not|Your|The|This|That|One|Must|No|Does|Choose)\b/;

/**
 * Why an item can't be chosen here yet, in plain words with what fixes it. `short` fits the card;
 * `growth` is the forecast for population gates (null otherwise); `taken` is what takes the city's surplus Food, when
 * something does; `full` is the tooltip.
 */
export function unavailableText(u: UnavailableOption, cityName: string, population: number, growth: Pick<GrowthProgress, 'state' | 'turns'> | null, name: string, taken?: string) {
  const pop = /population (\d+) \(currently (\d+)\)/.exec(u.reason);
  if (pop) {
    const required = Number(pop[1]);
    const turns = growth?.state === 'growing' ? growth.turns : null;
    const growthText = turns === null
      ? growth?.state === 'resisting' ? `${cityName} can't grow during resistance`
        : growth?.state === 'starving' ? `${cityName} is starving: work more Food first`
        : taken ? `${cityName} is not growing: ${taken}`
        : `${cityName} is not growing: work more Food or build something else first`
      : required === population + 1 ? `${cityName} grows to ${required} in ${turnsText(turns)}`
        : `${cityName} has ${population}; next growth in ${turnsText(turns)}`;
    const why = u.item.kind === 'Unit' && u.item.unit === 'Settler' ? ' A Settler takes 1 population with it to found the new city.' : '';
    return { short: `Needs ${required} population`, growth: growthText, line: `Needs ${required} population · ${growthText}`, full: `${name} needs ${required} population; ${cityName} has ${population}.${why} ${growthText.replace(`${cityName} has ${population}; next`, 'Next')}.` };
  }
  const tier = /^Requires (.+)$/.exec(u.reason)?.[1];
  const short = tier ? `Build ${tier} here first` : u.reason;
  const reason = short.replace(/\.$/, '');
  const afterColon = SENTENCE_STARTER.test(reason) ? `${reason.charAt(0).toLowerCase()}${reason.slice(1)}` : reason;
  return { short, growth: null, line: short, full: `${name} can't be built in ${cityName} now: ${tier ? `build ${/^an? /.test(tier) ? '' : vowelSound(tier) ? 'an ' : 'a '}${tier} here first` : afterColon}.` };
}

/**
 * The word for a build's progress: the active build's own is "so far", an item's banked progress is "kept", and
 * unassigned Production (overflow, idle storage) that joins whatever starts next is "carried over".
 */
export const progressWord = (active: boolean, banked: number): string => active ? 'so far' : banked > 0 ? 'kept' : 'carried over';

/** A card's progress, when there is any. */
export function progressText(stored: number, banked: number, cost: number, active: boolean): string | null {
  if (stored <= 0) return null;
  return `${stored}/${cost} ${progressWord(active, banked)}`;
}

/** What an option with progress of its own (the build the turn began on, or one an earlier switch banked) would resume at, as its card
 * shows it: unassigned Production in the city joins the banked part. 0 without any. */
export const heldProgress = (o: ProductionOption, active: ProductionItem | null | undefined): number =>
  sameItem(o.item, active) || (o.production_banked ?? 0) > 0 ? o.production_stored : 0;

/** Water wonders whose placement suggests a tile beside a river or the sea first (no rule forbids inland placement). */
export const prefersWaterSite = (building: BuildingKind | null | undefined): boolean =>
  building === 'MaribDam' || building === 'GrandCanal';

/** Whether `tile` borders a river edge or an adjacent Coast/Ocean hex in `view`. */
export function tileBordersWater(
  view: Pick<PlayerView, 'width' | 'height' | 'tiles'> | null | undefined,
  tile: Hex,
): boolean {
  if (!view?.tiles?.length || !view.width || !view.height) return false;
  const idx = tileIndex(tile, view.width, view.height);
  if (idx < 0) return false;
  if ((view.tiles[idx]?.river ?? 0) !== 0) return true;
  return neighbors(tile).some((nb) => {
    const ni = tileIndex(nb, view.width, view.height);
    const terrain = ni >= 0 ? view.tiles[ni]?.terrain : undefined;
    return terrain === 'Coast' || terrain === 'Ocean';
  });
}

/**
 * A tile-placed build (a world wonder) is one card per building, and progress belongs to one tile. The option the card
 * stands for: the tile already chosen, else the one holding the most progress, else (for water wonders when `view` is
 * supplied) a legal tile beside a river or the sea first, else any eligible tile.
 */
export function siteOption(
  options: ProductionOption[],
  chosen: (o: ProductionOption) => boolean,
  active: ProductionItem | null | undefined,
  view?: Pick<PlayerView, 'width' | 'height' | 'tiles'> | null,
): ProductionOption | undefined {
  const picked = options.find(chosen);
  if (picked) return picked;
  const byWater = (o: ProductionOption) =>
    o.item.kind === 'Wonder' && prefersWaterSite(o.item.building) && tileBordersWater(view, o.item.tile);
  const lostWeight = (o: ProductionOption) => {
    const l = o.wonder?.lost;
    return l ? l.food * 3 + l.production * 4 + l.gold * 2 + l.science * 4 : 0;
  };
  return options.reduce<ProductionOption | undefined>((best, o) => {
    if (!best) return o;
    const bestProg = heldProgress(best, active);
    const curProg = heldProgress(o, active);
    if (curProg !== bestProg) return curProg > bestProg ? o : best;
    const bestWater = byWater(best);
    const curWater = byWater(o);
    if (curWater !== bestWater) return curWater ? o : best;
    if (curWater && lostWeight(o) < lostWeight(best)) return o;
    return best;
  }, undefined);
}

export interface QueueEditContext {
  /** Standing active build at turn start (`city.detail.producing`). */
  producing: ProductionItem | null;
  /** Buildings already built in the city (`city.detail.buildings`). */
  buildings?: readonly BuildingKind[];
  /** Currently legal options (with live `resource_blocker` from pending orders). */
  options: readonly ProductionOption[];
  /** Engine-provided unavailable options (`prerequisite_building`, `queue_blocker`, `reason`). */
  unavailable: readonly UnavailableOption[];
  /** Plain faction-aware display name for an item. */
  nameOf: (item: ProductionItem) => string;
}

export type QueueEdit =
  | { kind: 'move' }
  | { kind: 'remove'; index: number };

const lowerStart = (text: string) => SENTENCE_STARTER.test(text) ? `${text.charAt(0).toLowerCase()}${text.slice(1)}` : text;

function cleanQueueReason(raw: string): string {
  const pop = /population (\d+) \(currently \d+\)/.exec(raw);
  if (pop) return `needs ${pop[1]} population`;
  const trimmed = raw.trim().replace(/\.$/, '').replace(/^Requires /, 'needs ');
  return lowerStart(trimmed);
}

const prereqBuildingOf = (u: UnavailableOption, buildings?: readonly BuildingKind[]): BuildingKind | null =>
  u.prerequisite_building ?? (/^Needs a working Factory\b/.test(u.reason) && !buildings?.includes('Factory') ? 'Factory' : null);

type QueueItemBlocker =
  | { kind: 'missingPrereq'; prereq: BuildingKind }
  | { kind: 'supply'; reason: string }
  | { kind: 'unavailable'; reason: string | null; continuingLost?: boolean };

/**
 * Validate `queue[index]` against the engine's `SetProductionQueue` rules using only engine-supplied
 * `CityDetail` data (`options`, `unavailable`, `producing`). Works identically in local and online play.
 */
function itemBlockerAt(ctx: QueueEditContext, queue: readonly ProductionItem[], index: number): QueueItemBlocker | null {
  const item = queue[index]!;
  const continuing = index === 0 && sameItem(item, ctx.producing);
  const opt = ctx.options.find((o) => sameItem(o.item, item));
  if (opt) {
    if (index === 0 && !continuing && opt.resource_blocker) {
      return { kind: 'supply', reason: lowerStart(shortReason(opt.resource_blocker)) };
    }
    return null;
  }
  const unavail = ctx.unavailable.find((u) => sameItem(u.item, item));
  // A non-unit standing build (`d.producing`) can continue at index 0 when only start gates
  // (population/farm/factory) fail, not when its prerequisite building is missing (`crates/core/src/economy.rs`).
  if (continuing && item.kind !== 'Unit' && (!unavail?.prerequisite_building || (item.kind === 'Building' && item.building === 'HaberBoschPlant'))) {
    return null;
  }
  const prereq = unavail ? prereqBuildingOf(unavail, ctx.buildings) : null;
  if (prereq) {
    const hasPrereqBefore = queue.slice(0, index).some((q) => q.kind === 'Building' && q.building === prereq);
    if (!hasPrereqBefore) return { kind: 'missingPrereq', prereq };
    if (unavail?.queue_blocker) {
      return { kind: 'unavailable', reason: cleanQueueReason(unavail.queue_blocker.reason) };
    }
    return null;
  }
  if (sameItem(item, ctx.producing) && item.kind !== 'Unit') {
    return { kind: 'unavailable', reason: unavail ? cleanQueueReason(unavail.reason) : null, continuingLost: true };
  }
  return { kind: 'unavailable', reason: unavail ? cleanQueueReason(unavail.reason) : null };
}

/**
 * Why a proposed desktop queue edit (move up/down, remove, or stop active build) would be rejected
 * by `Order::SetProductionQueue`, in plain board-game language; `null` when legal.
 */
export function queueEditBlocker(
  ctx: QueueEditContext,
  queue: readonly ProductionItem[],
  next: readonly ProductionItem[],
  edit: QueueEdit,
): string | null {
  // Removing or stopping an item that is already invalid in the current queue stays allowed so
  // cleanup never deadlocks when sibling stale items share the same missing prerequisite.
  if (edit.kind === 'remove' && itemBlockerAt(ctx, queue, edit.index) !== null) return null;
  // Check prerequisite order first so no edit can ever strand a dependent building.
  for (let i = 0; i < next.length; i++) {
    const blocker = itemBlockerAt(ctx, next, i);
    if (blocker?.kind !== 'missingPrereq') continue;
    const dep = ctx.nameOf(next[i]!);
    const prereq = ctx.nameOf({ kind: 'Building', building: blocker.prereq });
    return edit.kind === 'remove'
      ? `${dep} needs ${prereq}. Remove ${dep} first.`
      : `${dep} needs ${prereq} first.`;
  }
  for (let i = 0; i < next.length; i++) {
    const blocker = itemBlockerAt(ctx, next, i);
    if (!blocker) continue;
    const name = ctx.nameOf(next[i]!);
    if (blocker.kind === 'supply') {
      return edit.kind === 'remove'
        ? `${name} can’t start yet: ${blocker.reason}. Remove ${name} first.`
        : `${name} can’t start yet: ${blocker.reason}.`;
    }
    if (blocker.kind === 'unavailable' && blocker.continuingLost) {
      return blocker.reason
        ? `${name} can’t move back: ${blocker.reason}.`
        : `${name} can’t move back in the queue.`;
    }
    if (blocker.kind === 'unavailable') {
      return blocker.reason
        ? `${name} can’t be built here: ${blocker.reason}. Remove ${name} first.`
        : `${name} can’t be built here now. Remove ${name} first.`;
    }
  }
  return null;
}
