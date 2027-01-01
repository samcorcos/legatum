// This turn's orders for a mission. Beginning one is two orders given together: the mission, and its city's production
// with the mission's item first and the old build next, which is what the engine does itself when the mission begins
// (core `missions/auto.rs::take_up`). Given as orders, every screen that reads a city's production agrees from the click.
import { isDeedBuild, sameItem } from '../data';
import { effectiveProduction, isProductionOrder, isPurchase, isWorldWonder, pendingUnitOrder, productionQueue, removeOrderAt, sameQueue as same, setProductionQueue, withoutBuildOrders } from '../orders';
import { playerQueue } from '../provinces';
import type { CityId, Order, PlayerView, ProductionItem } from '../types';
import { missionText } from './catalog';
import type { MissionStop } from './stops';
import { greatDeedOpen, MAX_UNDER_WAY, missionOrder, missionsLaid, sameSlot, underWay, viewOf, type PursueMission, type Slot } from './model';

/** Every function here that takes `stops` keeps this turn's notes in step with the orders it returns, in place. */
type Queue = readonly ProductionItem[];
const text = (o: Order | Order[] | null) => JSON.stringify(o);
/**
 * The mission's item first, then what the city was making, then its queue: one queued copy of the item moves up and
 * every other build stays. A project the city was running never waits, for it would hold up everything after it, and the
 * player's own queued project stays queued. The engine does the same (`turns.wasm.test.ts` compares them); this one also
 * reads a queue ordered this turn, which the view cannot know.
 */
const withNext = (queue: Queue, next: ProductionItem): ProductionItem[] => {
  const rest = queue.slice(queue[0]?.kind === 'Project' ? 1 : 0), copy = next.kind === 'Project' ? -1 : rest.findIndex((x) => sameItem(x, next));
  return [next, ...rest.filter((_, i) => i !== copy)];
};
/** Without the project the city runs for the mission, which never ends by itself, or a world wonder, which needs its mission. */
const withoutWork = (queue: Queue, next: ProductionItem | undefined, wonder: boolean): ProductionItem[] =>
  queue.filter((x, i) => !(i === 0 && next?.kind === 'Project' && sameItem(x, next)) && !(wonder && isWorldWonder(x)));
/** Whether the mission is the one that lets its city build a world wonder: a people has one such mission. */
const textOf = (view: PlayerView, slot: Slot) => missionText(view.players.find((p) => p.id === view.me)?.faction, slot.chapter, slot.route);
const asksWonder = (view: PlayerView, slot: Slot): boolean => textOf(view, slot)?.wonder !== undefined;

/** What a city's production stands at, and what these orders make of it. */
function production(view: PlayerView, orders: Order[], city: CityId) {
  const d = view.cities.find((c) => c.id === city)?.detail;
  const standing: ProductionItem[] = [...(d?.producing ? [d.producing] : []), ...(d?.production_queue ?? [])];
  return { standing, now: effectiveProduction(orders, city, d?.producing ?? null), queue: productionQueue(orders, city, d?.producing ?? null, d?.production_queue) };
}

/** A city a mission's order touches: the one it leaves, less its work there, or the one it begins in, with its work first. */
interface Change { city: CityId; next: ProductionItem | undefined; to: (queue: Queue) => ProductionItem[] }
function changesOf(view: PlayerView, order: PursueMission): Change[] {
  const v = viewOf(view, view.me, order), next = v?.cities?.find((c) => c.city === order.city)?.next, out: Change[] = [];
  // In a province the governor's own pick never becomes the player's order: the governor returns to it.
  const own = (id: CityId, before: Queue, after: ProductionItem[]) => { const c = view.cities.find((x) => x.id === id); return c ? playerQueue(c, before, after) : after; };
  if (v?.status === 'active' && v.city !== undefined) out.push({ city: v.city, next: undefined, to: (q) => withoutWork(q, v.next, asksWonder(view, order)) });
  if (order.city !== null && (next || asksWonder(view, order))) out.push({ city: order.city, next, to: (q) => (!next || (q[0] && sameItem(q[0], next)) ? [...q] : own(order.city!, q, withNext(q, next))) });
  return out;
}

/**
 * Give a mission's order. The player's own production orders stay where they are, before it, and the queue the mission
 * makes of them follows it: the engine and every screen go by a city's last order. So the list itself remembers what to
 * go back to, in a saved turn too. A purchase comes after its city's production, as `setProductionQueue` has it.
 */
function give(orders: Order[], view: PlayerView, order: PursueMission): Order[] {
  const changes = changesOf(view, order), touched = (o: Order) => changes.some((c) => isProductionOrder(o, c.city));
  // Insert before a purchase instead of moving it past other orders. A stop or move that frees the city or a
  // mission slot must still come first, as must the production this mission is taking over.
  const buy = orders.findIndex((o) => changes.some((c) => isPurchase(o, c.city)));
  const at = orders.findLastIndex((o, i) => touched(o) || (o.type === 'PursueMission'
    && (buy < 0 || i < buy || viewOf(view, view.me, o)?.status === 'active'))) + 1;
  const work = changes.flatMap(({ city, to }): Order[] => {
    const { queue } = production(view, orders, city), given = to(queue);
    return same(given, queue) ? [] : [{ type: 'SetProductionQueue', city, queue: given }];
  });
  if (buy < 0 || at <= buy) return [...orders.slice(0, at), order, ...work, ...orders.slice(at)];
  // A move can depend on a source queue edited after the destination bought something. Bring the
  // production and mission orders forward together, leaving all purchases in their original order.
  const between = orders.slice(buy, at);
  const first = (o: Order) => o.type === 'PursueMission' || o.type === 'SetProductionQueue' || o.type === 'SetProduction';
  return [...orders.slice(0, buy), ...between.filter(first), order, ...work, ...between.filter((o) => !first(o)), ...orders.slice(at)];
}

const deedOpen = (orders: Order[], view: PlayerView): boolean => greatDeedOpen(missionsLaid(view, orders));
/** Which copy of `a` each item of `b` is, one for one: `kept` for those in the same order (the longest such run), `any` for one in another place too; -1 for none. */
function match(a: Queue, b: Queue): { kept: number[]; any: number[] } {
  const run = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
  for (let i = a.length - 1; i >= 0; i--) for (let j = b.length - 1; j >= 0; j--) run[i]![j] = sameItem(a[i]!, b[j]!) ? run[i + 1]![j + 1]! + 1 : Math.max(run[i + 1]![j]!, run[i]![j + 1]!);
  const kept = b.map(() => -1);
  for (let i = 0, j = 0; i < a.length && j < b.length;) {
    if (sameItem(a[i]!, b[j]!)) kept[j++] = i++;
    else if (run[i + 1]![j]! >= run[i]![j + 1]!) i += 1; else j += 1;
  }
  const any = [...kept];
  b.forEach((item, j) => { if (any[j]! < 0) any[j] = a.findIndex((x, i) => !any.includes(i) && sameItem(x, item)); });
  return { kept, any };
}
/** A queue the player has edited since an order changed it `from` one `to` another, without that order's change. The player's
 * builds stay in the player's order, each copy its own; what the order put in or moved up goes, unless the player has moved it since, and what it
 * took out is back behind the build it followed. A project would hold up the edit, so it stays out. */
function withoutChange(now: Queue, from: Queue, to: Queue): ProductionItem[] {
  const ours = match(from, to), theirs = match(to, now);
  const out = now.flatMap((item, i) => {
    const j = theirs.any[i]!, was = j < 0 ? -1 : ours.any[j]!;
    return j >= 0 && ours.kept[j]! < 0 && (was < 0 || theirs.kept[i]! >= 0) ? [] : [{ item, was }];
  });
  from.forEach((item, i) => {
    const moved = ours.any.indexOf(i);
    if (ours.kept.includes(i) || item.kind === 'Project' || (moved >= 0 && !theirs.kept.includes(moved))) return;
    // A wonder is one build: queued again by hand, it is there already.
    if (item.kind === 'Wonder' && out.some((x) => x.item.kind === 'Wonder' && x.item.building === item.building)) return;
    let after = -1;
    for (let k = i - 1; k >= 0 && after < 0; k--) after = out.findIndex((x) => x.was === k);
    out.splice(after + 1, 0, { item, was: i });
  });
  // The engine takes 50, or as many as the city began with: the newest edits give way.
  return out.slice(0, Math.max(50, from.length)).map((x) => x.item);
}

/** The great deed's own orders go with its mission: its action, and its landmark in any city, which gives way to what it replaced. */
function dropDeed(orders: Order[], view: PlayerView): Order[] {
  let out = orders.filter((o) => !(o.type === 'Action' && o.action.action !== 'ChooseFreeTechs') && !(o.type === 'BuyItem' && isDeedBuild(o.item)));
  for (const c of view.cities) {
    if (c.owner !== view.me || !c.detail) continue;
    out = withoutBuildOrders(out, c.id, production(view, [], c.id).standing, isDeedBuild);
    // A landmark begun on an earlier turn goes too: an order of its own says so, for every screen that reads the queue.
    const release = out.some((o) => isProductionOrder(o, c.id)) ? null : missionRelease(out, view, c.id);
    if (release) out = out.flatMap((o): Order[] => (o === release.away ? [o, { type: 'SetProductionQueue', city: c.id, queue: release.queue }] : [o]));
  }
  return out;
}

const closeDeed = (orders: Order[], view: PlayerView): Order[] => (deedOpen(orders, view) ? orders : dropDeed(orders, view));

/** Take back this turn's order for a mission, with the production it gave its city and the work only it allowed. */
export function withoutMission(orders: Order[], view: PlayerView, slot: Slot, stops: MissionStop[] = []): Order[] {
  if (!missionOrder(orders, slot)) return orders;
  const noted = [...stops], out = takeBack(orders, view, slot, stops);
  if (deedOpen(out, view)) return out;
  // The landmark goes first, so the city's queue is the one the mission left.
  stops.splice(0, stops.length, ...noted);
  return takeBack(dropDeed(orders, view), view, slot, stops);
}

function takeBack(orders: Order[], view: PlayerView, slot: Slot, stops: MissionStop[]): Order[] {
  const order = missionOrder(orders, slot);
  if (!order) return orders;
  let out = orders.filter((o) => o !== order);
  // A mission begun in the room this one had made goes too, and first: its queue was made from this one's.
  const moved = order.city === null ? missionOrder((stops.find((s) => sameSlot(s, slot))?.gone ?? []).map((x) => x.order), slot) : undefined, left = underWay(view, moved ? [...out, moved] : out), mine = left.find((m) => sameSlot(m, slot));
  const clash = mine && (left.find((m) => !sameSlot(m, slot) && m.city === mine.city)
    ?? (left.length > MAX_UNDER_WAY ? out.findLast((o): o is PursueMission => o.type === 'PursueMission' && o.city !== null) : undefined));
  if (clash && missionOrder(orders, clash)) return takeBack(takeBack(orders, view, clash, stops), view, slot, stops);
  // The city it had been moved to has its own mission again: back to where the turn found it.
  if (order.city === null) return clash ? takeBack(resume(orders, view, slot, stops), view, slot, stops) : stopsFirst(resume(orders, view, slot, stops), view);
  // Restore what the wonder replaced before separating the mission's work from the player's edits.
  if (asksWonder(view, order)) {
    orders = withoutBuildOrders(orders, order.city, production(view, [], order.city).standing, isWorldWonder);
    out = orders.filter((o) => o !== order);
  }
  const at = orders.indexOf(order);
  for (const { city, to } of changesOf(view, order)) {
    const before = production(view, orders.slice(0, at), city), now = production(view, orders, city);
    if (!orders.some((o, i) => i > at && isProductionOrder(o, city))) continue;
    out = out.filter((o) => !isProductionOrder(o, city) || orders.indexOf(o) < at);
    if (same(now.queue, to(before.queue))) continue;
    // Edited since: the player's edit stays, less the item only the mission wanted, and a wonder a move took out is back.
    const back = withoutChange(now.queue, before.queue, to(before.queue));
    if (same(back, now.standing)) { out = out.filter((o) => !isProductionOrder(o, city)); continue; }
    // A landmark that stays brings along what it replaced.
    const under = back.some(isDeedBuild) && !now.standing.some(isDeedBuild) && withoutBuildOrders(setProductionQueue(orders, city, back, now.standing), city, now.standing, isDeedBuild).findLast((o) => isProductionOrder(o, city));
    if (under) out = setProductionQueue(out, city, productionQueue([under], city, null), now.standing);
    out = setProductionQueue(out, city, back, now.standing);
  }
  return out;
}

/** The engine reads the list from the top: a stop that makes room for a mission begun before it in the list goes ahead of it. */
function stopsFirst(orders: Order[], view: PlayerView): Order[] {
  const full = orders.findIndex((o, i) => o.type === 'PursueMission' && o.city !== null && underWay(view, orders.slice(0, i + 1)).length > MAX_UNDER_WAY);
  const stop = orders.find((o, i) => full >= 0 && i > full && o.type === 'PursueMission' && o.city === null);
  return stop ? stopsFirst(orders.flatMap((o, i) => (o === stop ? [] : i === full ? [stop, o] : [o])), view) : orders;
}

const inCity = (o: Order, city: CityId) => isProductionOrder(o, city) || isPurchase(o, city);
const builds = (orders: Order[], city: CityId) => orders.filter((o) => isProductionOrder(o, city));

/** What a stop given over `before` changed, which left `after`. */
function noteOf(view: PlayerView, before: Order[], after: Order[], slot: Slot): MissionStop {
  const ordersOf = (orders: Order[], id: CityId) => text(orders.filter((o) => inCity(o, id)));
  const changed = new Set(view.cities.flatMap(({ id }) => (ordersOf(before, id) === ordersOf(after, id) ? [] : [id])));
  // A city whose orders only moved in the list counts too, so that the list can be put back as it was.
  for (;;) {
    const others = (orders: Order[], beside: Order[]) => orders.flatMap((order) => {
      const city = view.cities.find((c) => inCity(order, c.id))?.id;
      return (city === undefined ? beside.some((x) => text(x) === text(order)) : !changed.has(city)) ? [{ order, city }] : [];
    });
    const now = others(after, before), was = others(before, after), i = was.findIndex((x, k) => text(x.order) !== text(now[k]?.order ?? null));
    const moved = was[i]?.city ?? now[i]?.city;
    if (moved === undefined) break;
    changed.add(moved);
  }
  const cities = [...changed].map((city) => ({ city, had: before.flatMap((order, at) => (inCity(order, city) ? [{ at, order }] : [])), left: after.filter((o) => inCity(o, city)) }));
  const rest = after.map(text);
  const gone = before.flatMap((order, at) => {
    const i = rest.indexOf(text(order));
    if (i >= 0) rest.splice(i, 1);
    return i >= 0 || cities.some((c) => inCity(order, c.city)) ? [] : [{ at, order }];
  });
  return { chapter: slot.chapter, route: slot.route, cities, gone };
}

/** The orders without one stop. A city left alone since has its own orders back; an edited one gets back what the stop
 * took out of its queue, and the edit stays. */
function withoutStop(orders: Order[], view: PlayerView, stop: MissionStop): Order[] {
  let out = orders.filter((o) => !(o.type === 'PursueMission' && o.city === null && sameSlot(o, stop)) && !stop.cities.some((c) => inCity(o, c.city)));
  const standing = out;
  // A veteran ordered elsewhere since does not retire, and a mission ordered again since keeps its newer order.
  const back = stop.gone.filter(({ order: o }) => !(o.type === 'Action' && 'unit' in o.action && pendingUnitOrder(standing, o.action.unit))
    && !(o.type === 'PursueMission' && missionOrder(standing, o)) && !standing.some((x) => text(x) === text(o)));
  const bought: Order[] = [];
  for (const { city, had, left } of stop.cities) {
    const now = orders.find((o) => isPurchase(o, city)), then = left.find((o) => isPurchase(o, city));
    // A purchase the stop took out is back, unless the player has bought something else there; a later change to one stands.
    const keeps = text(now ?? null) === text(then ?? null);
    back.push(...had.filter(({ order }) => !isPurchase(order, city) || keeps));
    if (now && !keeps) bought.push(now);
  }
  for (const { at, order } of back.sort((a, b) => a.at - b.at)) out = [...out.slice(0, at), order, ...out.slice(at)];
  out = [...out, ...bought];
  for (const { city, had, left } of stop.cities) {
    if (text(builds(orders, city)) === text(builds(left, city))) continue;
    const { standing: began, queue } = production(view, orders, city);
    const merged = withoutChange(queue, production(view, had.map((x) => x.order), city).queue, production(view, left, city).queue);
    if (!same(merged, production(view, out, city).queue)) out = setProductionQueue(out, city, merged, began);
  }
  return out;
}

/** Whether two lists come to the same turn: every city's queue, and every other order. */
const sameTurn = (view: PlayerView, a: Order[], b: Order[]): boolean => {
  const others = (orders: Order[]) => orders.filter((o) => o.type !== 'SetProduction' && o.type !== 'SetProductionQueue').map(text).sort().join();
  return others(a) === others(b) && view.cities.every((c) => same(production(view, a, c.id).queue, production(view, b, c.id).queue));
};

/**
 * "Keep going": the orders the stop was given over, with every edit made since. A stop without its note (the orders came
 * from an online host in another browser) gives back what the turn began with. With other missions stopped since, those
 * stops are undone first and given again after, so each note still fits the list it was made over.
 */
function resume(orders: Order[], view: PlayerView, slot: Slot, stops: MissionStop[]): Order[] {
  const i = stops.findIndex((s) => sameSlot(s, slot));
  if (i < 0) return withoutStop(orders, view, noteOf(view, [], stopOver([], view, slot, []), slot));
  const [stop] = stops.splice(i, 1), plain = withoutStop(orders, view, stop!), later = stops.slice(i).filter((s) => missionOrder(orders, s)?.city === null);
  if (!later.length) return plain;
  let out = withoutStop(later.reduceRight((o, s) => withoutStop(o, view, s), orders), view, stop!);
  const again = later.map((s) => { const before = out; out = stopOver(before, view, s, []); return noteOf(view, before, out, s); });
  // An edit can stand in the way of giving a later stop again: then that stop stays as it is.
  if (!sameTurn(view, out, plain)) return plain;
  stops.splice(i, stops.length - i, ...again);
  return out;
}

/** Begin a mission in a city, or move it there: the city turns to it at once. */
export function beginIn(orders: Order[], view: PlayerView, slot: Slot, city: CityId, stops: MissionStop[] = [], target?: CityId): Order[] {
  const v = viewOf(view, view.me, slot);
  let clean = orders;
  // A stop given over a move goes back to the move, which goes too.
  while (missionOrder(clean, slot)) clean = takeBack(clean, view, slot, stops);
  // Back to the city it is already in: taking the order back is all it needs.
  if (v?.status === 'active' && v.city === city) return closeDeed(clean, view);
  return closeDeed(give(clean, view, { type: 'PursueMission', chapter: slot.chapter, route: slot.route, city, ...(target === undefined ? {} : { target }) }), view);
}

/** Stop a mission under way. Its city keeps an ordinary build, but not a project or wonder it only makes for the mission. */
export function stopIn(orders: Order[], view: PlayerView, slot: Slot, stops: MissionStop[] = []): Order[] {
  if (viewOf(view, view.me, slot)?.status !== 'active') return withoutMission(orders, view, slot, stops);
  if (missionOrder(orders, slot)?.city === null) return orders;
  const out = stopOver(orders, view, slot, stops), old = stops.findIndex((s) => sameSlot(s, slot));
  if (old >= 0) stops.splice(old, 1);
  stops.push(noteOf(view, orders, out, slot));
  return out;
}
const stopOver = (orders: Order[], view: PlayerView, slot: Slot, stops: MissionStop[]): Order[] =>
  closeDeed(give(takeBack(orders, view, slot, stops), view, { type: 'PursueMission', chapter: slot.chapter, route: slot.route, city: null }), view);

/** Whether this order stops the great deed's mission, which ends its landmark in every city. */
const stopsDeed = (view: PlayerView, o: PursueMission): boolean => o.city === null && textOf(view, o)?.great_deed !== undefined && viewOf(view, view.me, o)?.status === 'active';
/** Moving or stopping a wonder mission, or stopping the great deed's, must release the city's build even when
 * the player cancels every manual change to that queue. */
function missionRelease(orders: Order[], view: PlayerView, city: CityId) {
  const { standing } = production(view, [], city);
  const mission = view.missions?.find((m) => m.player === view.me && m.status === 'active' && m.city === city && asksWonder(view, m));
  const moved = mission && standing.some(isWorldWonder) ? missionOrder(orders, mission) : undefined;
  const left = moved && moved.city !== city ? moved : undefined;
  const stopped = standing.some(isDeedBuild) ? orders.find((o): o is PursueMission => o.type === 'PursueMission' && stopsDeed(view, o)) : undefined;
  const away = left ?? stopped;
  if (!away) return null;
  const queue = left ? withoutWork(standing, mission!.next, true) : standing;
  return { away, queue: stopped ? queue.filter((x) => !isDeedBuild(x)) : queue };
}

/** The automatic release belongs to the mission row. Only later edits can be cancelled separately. */
export function isMissionRelease(orders: Order[], view: PlayerView, order: Order): boolean {
  if (order.type !== 'SetProductionQueue') return false;
  const release = missionRelease(orders, view, order.city);
  return !!release && same(order.queue, release.queue) && !orders.some((o) => o !== order && isProductionOrder(o, order.city));
}

/** Take one order out of the list; a mission's takes its city's production with it. */
export function withoutOrderAt(orders: Order[], view: PlayerView | null, index: number, stops: MissionStop[] = []): Order[] {
  const o = orders[index];
  // The player's order and the queue a mission made of it are one row in the turn's list.
  if (o?.type === 'SetProduction' || o?.type === 'SetProductionQueue') {
    const rest: Order[] = orders.filter((x) => !isProductionOrder(x, o.city));
    const release = view && missionRelease(orders, view, o.city);
    if (release) rest.splice(rest.indexOf(release.away) + 1, 0, { type: 'SetProductionQueue', city: o.city, queue: release.queue });
    return rest;
  }
  return view && o?.type === 'PursueMission' ? withoutMission(orders, view, o, stops) : removeOrderAt(orders, index);
}
