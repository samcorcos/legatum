// "Where to build this": for one item, what each of your cities would do with it. Nothing here
// computes a turn count: the turns come from the core's view, the same figures the city's own
// production list shows (`ProductionOption.turns`, which already counts banked progress), or from
// the research preview (`TechUnlock.cities`) for an item not yet researched. This module only picks
// the right figure per city, words the reasons plainly and chooses the fastest.
import { isGreatWork, itemName, sameItem } from './data';
import { effectiveProduction, isProductionOrder, productionQueue, queueAfterBuild, setProductionQueue } from './orders';
import { tombOnAfterOrders } from './goalCities';
import { vowelSound } from './plural';
import { cityAfterOrders, unlockAfterTombOrder } from './tombForecast';
import type { CityView, Order, PlayerView, ProductionItem, ProductionOption, Resource } from './types';

/** Supply breakdown chip that a production refusal can open on the top bar. */
export type SupplyChipKey = Resource | 'Steel' | 'Munitions' | 'Machines' | 'Microchips';

/**
 * Buildings whose listed price is this much or more are worth comparing between
 * cities: the Factory and Upgrade Walls. world wonders always are. A display threshold, not a game rule.
 */
export const COSTLY_LISTED_COST = 300;

/**
 * ready: this city can build it now. building: it is the current build (or chosen this turn). queued: waiting in
 * the queue. elsewhere: the one allowed copy is already in another of your cities. blocked: a requirement is missing.
 * later: the technology is not researched yet; the turns are what the city would take once it is.
 */
type SiteState = 'ready' | 'building' | 'queued' | 'elsewhere' | 'blocked' | 'later';

export interface BuildSite {
  cityId: number;
  name: string;
  state: SiteState;
  /** Turns to finish here from now, counting progress already in this city. Null when it cannot be told. */
  turns: number | null;
  /** Production already in this city for the item (the active build's, or banked from a switch). */
  stored: number;
  /** The part of `stored` that is this build's own; the rest is unassigned Production that joins whatever starts next. */
  banked: number;
  cost: number;
  /** Plain words for a state that is not "ready" ("Needs a Library first"). */
  reason: string | null;
  /** What the city is making now, which choosing this item here would replace (its progress stays banked). */
  replaces: string | null;
  idle: boolean;
  /** The choice was made this turn and has not been played yet. */
  pending: boolean;
  /** Position in the queue (1 is first), when queued. */
  position: number | null;
  /** The Royal Tomb stops the city: it could build this, but nothing goes into a build until the work ends. */
  waits?: boolean;
  /** Short of the resource it uses ("Needs Oil"): it can't start here now, only wait in the queue behind another build. */
  short?: boolean;
  /** The city has a build for this one to queue behind (read with `short`). */
  busy?: boolean;
}

export interface WhereToBuild {
  item: ProductionItem;
  researched: boolean;
  cost: number;
  /** The listed price before faction changes, from the core's own cost breakdown. */
  listedCost: number;
  sites: BuildSite[];
  fastest: BuildSite | null;
  /** The Royal Tomb is being worked on (counting this turn's order), so none of your cities builds. */
  tomb: boolean;
}

/** One per empire: a world wonder, or the Yam Relay Station. Another city already building one is the answer, not a city to compare. */
const oncePerEmpire = (item: ProductionItem): boolean => (item.kind === 'Building' || item.kind === 'Wonder') && (isGreatWork(item.building) || item.building === 'YamRelayStation');
const sameBuild = (choice: ProductionItem | null, item: ProductionItem): boolean => !!choice && (sameItem(choice, item)
  || ((item.kind === 'Wonder' || item.kind === 'Building') && oncePerEmpire(item)
    && (choice.kind === 'Wonder' || choice.kind === 'Building') && choice.building === item.building));

export const withArticle = (word: string) => `${vowelSound(word) ? 'an' : 'a'} ${word}`;

/** A city's reason when the building, or its upgrade, stands there. */
export const ALREADY_BUILT = 'Already built';
/** The one line for all of them. */
export const ALL_HAVE_IT = 'Every city already has it';

/** The core's reason, in the words the build list uses ("Needs a Library first"). */
export function plainReason(reason: string): string {
  let m = /^Build in a city with (.+)$/.exec(reason);
  if (m) return `Needs ${withArticle(m[1])} first`;
  m = /^Requires population (\d+) \(currently (\d+)\)$/.exec(reason);
  if (m) return `Needs population ${m[1]} (has ${m[2]})`;
  m = /^Requires (\d+) owned (.+) buildings \(currently (\d+)\)$/.exec(reason);
  if (m) return `Needs ${m[1]} ${m[2]}s (you have ${m[3]})`;
  m = /^Requires (.+)$/.exec(reason);
  if (m) return `Needs ${withArticle(m[1])} first`;
  if (/^The .+ already stands in this city$/.test(reason)) return ALREADY_BUILT;
  if (/already completed its world wonder/.test(reason)) return 'Your empire has already finished its world wonder';
  return reason;
}

function processorInput(blocker: string): Resource | null {
  return /^Needs [12] spare (Niter|Coal|Silicon|Oil)\b/.exec(blocker)?.[1] as Resource | undefined ?? null;
}

/** What a listed build lacks: its own resource, a working Factory / Machines, Munitions, Steel, or an idle lower building. */
export function shortReason(blocker: string, need: ProductionOption['supply_need']): string {
  const input = processorInput(blocker);
  if (input) return blocker.includes('Niter and 1 spare Coal') ? 'Needs Niter and Coal' : `Needs ${input}`;
  const idle = /^This city's (.+?) is idle \(no (.+?)\)/.exec(blocker);
  if (idle) return `Its ${idle[1]} is idle (no ${idle[2]})`;
  if (/^Needs a working Factory\b/.test(blocker)) return 'Needs a working Factory';
  if (/\bMicrochips?\b/.test(blocker)) return 'Needs Microchips';
  if (/\bMachines\b/.test(blocker)) return 'Needs Machines';
  if (/\bMunitions\b/.test(blocker)) return 'Needs Munitions';
  if (/\bSteel\b/.test(blocker)) return 'Needs Steel';
  return need ? `Needs ${need}` : 'Waits for supply';
}

/**
 * Which top-bar supply breakdown explains a production refusal, or `null` when the refusal is local
 * (for example, a city needing its own working Factory) rather than an empire-wide supply shortage.
 */
export function blockerChip(blocker: string, need: ProductionOption['supply_need']): SupplyChipKey | null {
  const input = processorInput(blocker);
  if (input) return input;
  const idle = /^This city's .+? is idle \(no (Iron|Niter|Coal|Oil|Silicon)\)/.exec(blocker);
  if (idle) return idle[1] as Resource;
  if (/^Needs a working Factory\b/.test(blocker)) return null;
  if (/^This Factory[’']s Steel\b/.test(blocker)) return 'Steel';
  if (/\bMicrochips?\b/.test(blocker)) return 'Microchips';
  if (/\bMachines\b/.test(blocker)) return 'Machines';
  if (/\bMunitions\b/.test(blocker)) return 'Munitions';
  if (/\bSteel\b/.test(blocker)) return 'Steel';
  return need ?? null;
}

/** Your own cities that have a city panel (own cities carry detail), as a Royal Tomb order given this turn leaves them. */
const ownCities = (view: PlayerView, orders: Order[]): CityView[] => view.cities.filter((c) => c.owner === view.me && c.detail).map((c) => cityAfterOrders(view, c, orders));

function siteFor(view: PlayerView, city: CityView, item: ProductionItem, orders: Order[], others: CityView[]): BuildSite {
  const d = city.detail!;
  const standing = view.research.unlocks.find((u) => sameItem(u.item, item));
  const unlock = standing && unlockAfterTombOrder(view, orders, standing);
  const quote = unlock?.cities?.find((c) => c.city === city.id);
  const option = d.options.filter((o) => sameBuild(o.item, item)).sort((a, b) => a.turns - b.turns || b.production_stored - a.production_stored)[0];
  const unavailable = d.unavailable?.find((u) => sameItem(u.item, item));
  const queue = productionQueue(orders, city.id, d.producing, d.production_queue);
  const position = queue.findIndex((q) => sameBuild(q, item));
  const pending = orders.some((o) => isProductionOrder(o, city.id));
  const current = pending || d.producing ? queue[0] ?? null : null;
  const faction = view.players.find((p) => p.id === city.owner)?.faction;
  // A build switched away from this turn keeps all it has.
  const banked = !option ? unavailable?.production_banked ?? 0 : sameBuild(d.producing, item) ? option.production_stored : option.production_banked ?? 0;
  const base = {
    banked,
    cityId: city.id,
    name: city.name,
    idle: !queue[0],
    pending: pending && position === 0,
    position: position >= 0 ? position + 1 : null,
    replaces: current && !sameBuild(current, item) ? itemName(current, faction) : null,
  };
  const cost = option?.cost ?? unavailable?.cost ?? unlock?.cost ?? 0;
  const known = !unlock || view.research.known.includes(unlock.tech);
  // The one world wonder per empire: if another of your cities has it, say where.
  const elsewhere = oncePerEmpire(item) && position < 0
    ? others.find((c) => c.id !== city.id && productionQueue(orders, c.id, c.detail!.producing, c.detail!.production_queue).some((q) => sameBuild(q, item)))
    : undefined;
  if (elsewhere) {
    const active = sameBuild(productionQueue(orders, elsewhere.id, elsewhere.detail!.producing, elsewhere.detail!.production_queue)[0] ?? null, item);
    // A choice made this turn keeps the turns the core quoted, so the list holds its order when you click.
    return { ...base, state: 'elsewhere', turns: option && option.turns > 0 ? option.turns : null, stored: option?.production_stored ?? 0, cost, reason: `${active && !tombOnAfterOrders(view, orders) ? 'Already building' : 'Already queued'} in ${elsewhere.name}; one per empire`, replaces: null, pending: false, position: null };
  }
  if (!known) {
    const blocker = quote?.blocker ? plainReason(quote.blocker) : null;
    return { ...base, state: blocker ? 'blocked' : 'later', turns: blocker ? null : quote?.build_turns ?? null, stored: 0, cost, reason: blocker, replaces: null, position: null };
  }
  if (option?.resource_blocker) {
    // The core gives no resource blocker for the item a city is making, so this one can only wait.
    return { ...base, state: position >= 0 ? 'queued' : 'blocked', turns: null, stored: option.production_stored, cost, reason: shortReason(option.resource_blocker, option.supply_need), replaces: null, pending: false, short: true, busy: queue.length > 0 };
  }
  if (option) {
    const active = position === 0 && current !== null && (pending ? true : sameBuild(d.producing, item));
    const turns = active && !pending ? d.turns_to_complete ?? (option.turns > 0 ? option.turns : null) : option.turns > 0 ? option.turns : null;
    return { ...base, state: active ? 'building' : position >= 0 ? 'queued' : 'ready', turns, stored: option.production_stored, cost, reason: null, replaces: active || position >= 0 ? null : base.replaces };
  }
  const why = unavailable?.reason ?? quote?.blocker ?? 'Not available in this city now';
  return { ...base, state: 'blocked', turns: null, stored: unavailable?.production_banked ?? 0, cost, reason: plainReason(why), replaces: null, position: null };
}

const CAN: SiteState[] = ['ready', 'building', 'queued', 'later'];
/** Cities with an answer come first. An "elsewhere" city that has one (the choice was made this turn) keeps its place. */
const rank = (s: BuildSite) => ((CAN.includes(s.state) || s.state === 'elsewhere') && s.turns !== null ? 0 : 1);

/** Fastest first (fewer turns, then more progress already made, then name); cities that can't build it last. */
export function sortSites(sites: BuildSite[]): BuildSite[] {
  return [...sites].sort((x, y) => rank(x) - rank(y)
    || (rank(x) === 0 ? (x.turns as number) - (y.turns as number) || y.stored - x.stored : 0)
    || x.name.localeCompare(y.name));
}

/** The city that finishes it soonest, or null when none can. */
export function fastestSite(sites: BuildSite[]): BuildSite | null {
  const best = sortSites(sites.filter((s) => CAN.includes(s.state)))[0];
  return best && rank(best) === 0 ? best : null;
}

export function whereToBuild(view: PlayerView, item: ProductionItem, orders: Order[]): WhereToBuild {
  const cities = ownCities(view, orders);
  const tomb = tombOnAfterOrders(view, orders);
  const sites = sortSites(cities.map((c) => siteFor(view, c, item, orders, cities))
    // What the city was making is waiting too, so choosing this one pauses nothing.
    .map((s) => (tomb && CAN.includes(s.state) && s.turns === null && !s.short ? { ...s, waits: true, replaces: null } : s)));
  const unlock = view.research.unlocks.find((u) => sameItem(u.item, item));
  return {
    item,
    researched: !unlock || view.research.known.includes(unlock.tech),
    cost: sites[0]?.cost || unlock?.cost || 0,
    listedCost: unlock?.cost_breakdown?.parts.find(([label]) => label === 'Listed cost')?.[1] ?? (sites[0]?.cost || unlock?.cost || 0),
    sites,
    fastest: fastestSite(sites),
    tomb,
  };
}

/**
 * Worth showing: a world wonder or a costly building, with at least two of your cities to compare. A cheap building
 * takes a few turns anywhere, and with one city there is nothing to choose.
 */
export function showsWhereToBuild(w: WhereToBuild): boolean {
  if (w.item.kind !== 'Building' || w.sites.length < 2) return false;
  return isGreatWork(w.item.building) || w.listedCost >= COSTLY_LISTED_COST;
}

/**
 * A city's reason, said for every city, for those without the building when some city has it (`some`), or for the
 * only one without it (`one`). A row's reason has no subject ("Needs a Bank first"); after "No city can build it now:"
 * it gets one.
 */
function sharedReason(reason: string, some: boolean, one: boolean, supply: boolean): string {
  // Supply and the count of a building are the empire's, not a city's.
  if (/\(you have \d+\)$/.test(reason) || (supply && reason.startsWith('Needs '))) return reason.replace(/^Needs /, 'you need ');
  if (one) return reason.replace(/^Needs /, 'it needs ').replace(/^[A-Z]/, (c) => c.toLowerCase());
  // "Its Forge is idle" sits in a city's own row; this line speaks for them all.
  if (reason.startsWith('Its ')) return reason.replace(/^Its /, some ? 'their ' : 'every ');
  if (reason.startsWith('Needs ')) return reason.replace(/^Needs /, 'they need ').replace(/\(has (\d+)\)$/, '(each has $1)');
  return `${reason.charAt(0).toLowerCase()}${reason.slice(1)}`;
}

export const turnsWord = (n: number) => `${n} turn${n === 1 ? '' : 's'}`;

export interface WhereSummary {
  /** "Best city for this: Bern, done in 22 turns", or why this city cannot build it yet. */
  text: string;
  kind: 'fastest' | 'building' | 'none';
  /** The reason the line gives, in a row's words ("Needs a Bank first"), when all that lack it share one; "Already built" when none lacks it. */
  reason?: string;
}

/** The line gives every city's reason, or names the only city without the building and says why: a read-only list under it would only repeat it. */
export const saysEveryRow = (w: WhereToBuild, line: WhereSummary): boolean => !!line.reason
  && (w.sites.every((s) => s.reason === line.reason) || w.sites.filter((s) => s.reason !== ALREADY_BUILT).length === 1);

/**
 * The one line above the list. `here` is the city whose panel it sits in (it reads "here"), if any. `why` false leaves
 * out why it can't be built here, for a line under a card that already says so.
 */
export function whereSummary(w: WhereToBuild, here?: number, why = true): WhereSummary {
  const once = oncePerEmpire(w.item);
  const building = w.sites.find((s) => s.state === 'building' || (once && s.state === 'queued'));
  if (once && building) {
    const verb = building.state === 'building' ? 'Building' : 'Queued';
    const where = building.cityId === here ? 'here' : `in ${building.name}`;
    if (building.waits) return { kind: 'building', text: `Queued ${where}; waits for the Royal Tomb` };
    return { kind: 'building', text: `${verb} ${where}${building.turns ? `; ${turnsWord(building.turns)} left` : ''}` };
  }
  // A tie goes to the city whose panel it is: it is as fast as any.
  const tied = here === undefined ? undefined : w.sites.find((s) => s.cityId === here && CAN.includes(s.state) && s.turns !== null && s.turns === w.fastest?.turns);
  const best = tied ?? w.fastest;
  if (!best) {
    if (w.sites.some((s) => s.waits)) return { kind: 'none', text: 'Your cities build nothing while you work on the Royal Tomb' };
    const without = w.sites.filter((s) => s.reason !== ALREADY_BUILT);
    if (w.sites.length > 0 && without.length === 0) return { kind: 'none', text: ALL_HAVE_IT, reason: ALREADY_BUILT };
    const some = without.length < w.sites.length;
    // When only one city lacks it, the line is about that city.
    const only = some && without.length === 1 ? without[0] : null;
    const none = only ? `${only.cityId === here ? 'This city' : only.name} can't build it now`
      : some ? "The cities without it can't build it now" : 'No city can build it now';
    // One city's reason is the answer only when every city without the building shares it.
    const reasons = [...new Set(without.map((s) => s.reason))];
    const shared = reasons.length === 1 ? reasons[0] : null;
    if (!shared) return { kind: 'none', text: none };
    return { kind: 'none', text: `${none}: ${sharedReason(shared, some, !!only, without.every((s) => s.short))}`, reason: shared };
  }
  const mine = here === undefined ? undefined : w.sites.find((s) => s.cityId === here);
  const when = best.turns === null ? '' : `, done in ${turnsWord(best.turns)}`;
  const hereNote = mine && mine.cityId !== best.cityId
    ? CAN.includes(mine.state) && mine.turns !== null ? ` Here: ${turnsWord(mine.turns)}.`
      : why && mine.reason ? ` Not here yet: ${mine.reason.charAt(0).toLowerCase()}${mine.reason.slice(1)}.` : ''
    : '';
  const later = w.researched ? '' : ' once researched';
  return { kind: 'fastest', text: `Best city for this${later}: ${best.cityId === here ? 'here' : best.name}${when}.${hereNote}` };
}

/** What a row offers: Build here only where it can start now, Queue here where it can start or wait behind another build. */
export function siteOffers(w: WhereToBuild, s: BuildSite): { build: boolean; queue: boolean } {
  if (!w.researched) return { build: false, queue: false };
  if (s.short) return { build: false, queue: s.state === 'blocked' && !!s.busy };
  return { build: !s.waits && (s.state === 'ready' || s.state === 'queued'), queue: s.state === 'ready' };
}

/**
 * Build here (replacing what the city makes, whose progress stays banked) or Queue here (at the end of its queue), for
 * a site in the list: the orders after it. The desktop list (ui/WhereToBuild.tsx) and the phone's (mobile/pages/
 * WherePage.tsx) give the same order.
 */
export function whereOrders(orders: Order[], view: PlayerView, cityId: number, item: ProductionItem, mode: 'build' | 'queue'): Order[] {
  const d = view.cities.find((c) => c.id === cityId)?.detail;
  if (!d) return orders;
  const queue = productionQueue(orders, cityId, d.producing, d.production_queue);
  const next = mode === 'build' ? queueAfterBuild(queue, effectiveProduction(orders, cityId, d.producing), item) : [...queue, item];
  return setProductionQueue(orders, cityId, next);
}

/** A tile-placed build (a world wonder, the Yam Relay Station) is chosen in its city, on the map: no Build here. */
export const whereNeedsTile = (item: ProductionItem): boolean => oncePerEmpire(item);
