// This turn's orders for a mission. Beginning one is two orders given together: the mission, and its city's production
// with the mission's item first and the old build next, which is what the engine does itself when the mission begins
// (core `missions/auto.rs::take_up`). Given as orders, every screen that reads a city's production agrees from the click.
import { isDeedBuild, isGreatWork, sameItem } from '../data';
import { effectiveProduction, isProductionOrder, isPurchase, pendingUnitOrder, productionQueue, removeOrderAt, sameQueue as same, setProductionQueue, withoutLandmarkOrders } from '../orders';
import { playerQueue } from '../provinces';
import type { CityId, Order, PlayerView, ProductionItem } from '../types';
import { missionText } from './catalog';
import { greatDeedOpen, MAX_UNDER_WAY, missionOrder, missionsLaid, sameSlot, underWay, viewOf, type PursueMission, type Slot } from './model';

type Queue = readonly ProductionItem[];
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
  queue.filter((x, i) => !(i === 0 && next?.kind === 'Project' && sameItem(x, next)) && !(wonder && x.kind === 'Wonder' && isGreatWork(x.building)));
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
  const at = orders.findLastIndex((o) => o.type === 'PursueMission' || touched(o)) + 1;
  const buys = orders.slice(0, at).filter((o) => changes.some((c) => isPurchase(o, c.city)));
  const work = changes.flatMap(({ city, to }): Order[] => {
    const { queue } = production(view, orders, city), given = to(queue);
    return same(given, queue) ? [] : [{ type: 'SetProductionQueue', city, queue: given }];
  });
  return [...orders.slice(0, at).filter((o) => !buys.includes(o)), order, ...work, ...buys, ...orders.slice(at)];
}

const deedOpen = (orders: Order[], view: PlayerView): boolean => greatDeedOpen(missionsLaid(view, orders));
/** What is in `a` and not in `b`, with its place in `a`. Each copy counts. */
function less(a: Queue, b: Queue): { item: ProductionItem; at: number }[] {
  const rest = [...b];
  return a.flatMap((item, at) => { const i = rest.findIndex((x) => sameItem(x, item)); if (i < 0) return [{ item, at }]; rest.splice(i, 1); return []; });
}
/** A queue the player has edited since an order changed it `from` one `to` another, without that order's change: what it
 * took out and moved is back in its place, and the edit stays. A project would hold up the edit, so it stays out. */
function withoutChange(now: Queue, from: Queue, to: Queue): ProductionItem[] {
  const without = (queue: Queue, gone: Queue) => { const rest = [...gone]; return queue.filter((x) => { const i = rest.findIndex((y) => sameItem(x, y)); if (i >= 0) rest.splice(i, 1); return i < 0; }); };
  const added = less(now, to), dropped = less(to, now).map((x) => x.item), lost = less(from, to);
  const projects = lost.flatMap(({ item }) => (item.kind === 'Project' ? [item] : []));
  let out: ProductionItem[];
  if (same(without(now, added.map((x) => x.item)), without(to, dropped))) {
    // Builds added or taken out: the same edit on the queue as it was. One put first stands behind what comes back first.
    out = without(without(from, projects), dropped);
    const first = lost.filter((x, i) => x.at === i && x.item.kind !== 'Project').length;
    for (const { item, at } of added) {
      const atEnd = added.filter((x) => x.at >= at).length === now.length - at, before = now.slice(0, at).findLast((x) => out.some((y) => sameItem(x, y)));
      out.splice(atEnd && at > 0 ? out.length : before ? out.findLastIndex((x) => sameItem(x, before)) + 1 : first, 0, item);
    }
  } else {
    // Put in another order by hand: that order stands.
    out = without(now, less(to, from).map((x) => x.item));
    for (const { item, at } of lost) if (item.kind !== 'Project') out.splice(at, 0, item);
  }
  // The engine takes 50, or as many as the city began with: the newest edits give way.
  return out.slice(0, Math.max(50, from.length));
}

/** The great deed's own orders go with its mission: its action, and its landmark in any city, which gives way to what it replaced. */
function dropDeed(orders: Order[], view: PlayerView): Order[] {
  let out = orders.filter((o) => !(o.type === 'Action' && o.action.action !== 'ChooseFreeTechs') && !(o.type === 'BuyItem' && isDeedBuild(o.item)));
  for (const c of view.cities) {
    if (c.owner !== view.me || !c.detail) continue;
    out = withoutLandmarkOrders(out, c.id, production(view, [], c.id).standing);
    // A landmark begun on an earlier turn goes too: an order of its own says so, for every screen that reads the queue.
    const release = out.some((o) => isProductionOrder(o, c.id)) ? null : missionRelease(out, view, c.id);
    if (release) out = out.flatMap((o): Order[] => (o === release.away ? [o, { type: 'SetProductionQueue', city: c.id, queue: release.queue }] : [o]));
  }
  return out;
}

const closeDeed = (orders: Order[], view: PlayerView): Order[] => (deedOpen(orders, view) ? orders : dropDeed(orders, view));

/** Take back this turn's order for a mission, with the production it gave its city and the work only it allowed. */
export function withoutMission(orders: Order[], view: PlayerView, slot: Slot): Order[] {
  if (!missionOrder(orders, slot)) return orders;
  const out = takeBack(orders, view, slot);
  // The landmark goes first, so the city's queue is the one the mission left.
  return deedOpen(out, view) ? out : takeBack(dropDeed(orders, view), view, slot);
}

function takeBack(orders: Order[], view: PlayerView, slot: Slot): Order[] {
  const order = missionOrder(orders, slot);
  if (!order) return orders;
  let out = orders.filter((o) => o !== order);
  // A mission begun in the room this one had made goes too, and first: its queue was made from this one's.
  const moved = order.undo && missionOrder(order.undo, slot), left = underWay(view, moved ? [...out, moved] : out), mine = left.find((m) => sameSlot(m, slot));
  const clash = mine && (left.find((m) => !sameSlot(m, slot) && m.city === mine.city)
    ?? (left.length > MAX_UNDER_WAY ? out.findLast((o): o is PursueMission => o.type === 'PursueMission' && o.city !== null) : undefined));
  if (clash && missionOrder(orders, clash)) return takeBack(takeBack(orders, view, clash), view, slot);
  // The city it had been moved to has its own mission again: back to where the turn found it.
  if (order.city === null) return clash ? takeBack(resume(orders, view, order), view, slot) : resume(orders, view, order);
  const at = orders.indexOf(order);
  for (const { city, to } of changesOf(view, order)) {
    const before = production(view, orders.slice(0, at), city), now = production(view, orders, city);
    if (!orders.some((o, i) => i > at && isProductionOrder(o, city))) continue;
    out = out.filter((o) => !isProductionOrder(o, city) || orders.indexOf(o) < at);
    if (same(now.queue, to(before.queue))) continue;
    // Edited since: the player's edit stays, less the item only the mission wanted, and a wonder a move took out is back.
    const dropWonder = city === order.city && asksWonder(view, order);
    const back = withoutChange(now.queue, before.queue, to(before.queue)).filter((x) => !(dropWonder && x.kind === 'Wonder' && isGreatWork(x.building)));
    if (same(back, now.standing)) { out = out.filter((o) => !isProductionOrder(o, city)); continue; }
    // A landmark that stays brings along what it replaced.
    const under = back.some(isDeedBuild) && !now.standing.some(isDeedBuild) && withoutLandmarkOrders(setProductionQueue(orders, city, back, now.standing), city, now.standing).findLast((o) => isProductionOrder(o, city));
    if (under) out = setProductionQueue(out, city, productionQueue([under], city, null), now.standing);
    out = setProductionQueue(out, city, back, now.standing);
  }
  return out;
}

const text = (o: Order | Order[]) => JSON.stringify(o);
const ordersOf = (orders: Order[], city: CityId) => orders.filter((o) => isProductionOrder(o, city) || isPurchase(o, city));
/**
 * "Keep going": the orders the stop was given over, with every edit made since. Stopping them again says what the stop
 * changed, so only that is undone: a city left alone since has its own orders back, and an edited one gets back what the
 * stop took out of its queue. A stop that came back from an online host has lost `undo`, and only what the turn began with returns.
 */
function resume(orders: Order[], view: PlayerView, stop: PursueMission): Order[] {
  const before = stop.undo ?? [], stopped = stopOver(before, view, stop);
  if (text(orders) === text(stopped)) return before;
  const changed = view.cities.flatMap((c) => (text(ordersOf(before, c.id)) !== text(ordersOf(stopped, c.id)) ? [c.id] : []));
  const edited = changed.filter((c) => text(ordersOf(orders, c)) !== text(ordersOf(stopped, c)));
  const inOneOf = (cities: CityId[], o: Order) => cities.some((c) => isProductionOrder(o, c) || isPurchase(o, c));
  const alone = changed.filter((c) => !edited.includes(c)), kept = new Set(stopped.map(text));
  let out = orders.filter((o) => o !== stop && !inOneOf(alone, o));
  before.forEach((o, i) => {
    if (inOneOf(edited, o) || (!inOneOf(alone, o) && kept.has(text(o)))) return;
    // A veteran ordered elsewhere since does not retire.
    if (o.type === 'Action' && 'unit' in o.action && pendingUnitOrder(out, o.action.unit)) return;
    const after = before.slice(0, i).findLast((x) => out.some((y) => text(x) === text(y)));
    out.splice(after ? out.findLastIndex((y) => text(y) === text(after)) + 1 : 0, 0, o);
  });
  for (const city of edited) {
    const { standing, queue } = production(view, orders, city);
    const back = withoutChange(queue, production(view, before, city).queue, production(view, stopped, city).queue);
    if (!same(back, queue)) out = setProductionQueue(out, city, back, standing);
    const buy = before.find((o) => o.type === 'BuyItem' && o.city === city && isDeedBuild(o.item));
    if (buy && !out.some((o) => isPurchase(o, city))) out = [...out, buy];
  }
  return out;
}

/** Begin a mission in a city, or move it there: the city turns to it at once. */
export function beginIn(orders: Order[], view: PlayerView, slot: Slot, city: CityId): Order[] {
  const v = viewOf(view, view.me, slot);
  let clean = orders;
  // A stop given over a move goes back to the move, which goes too.
  while (missionOrder(clean, slot)) clean = takeBack(clean, view, slot);
  // Back to the city it is already in: taking the order back is all it needs.
  if (v?.status === 'active' && v.city === city) return closeDeed(clean, view);
  return closeDeed(give(clean, view, { type: 'PursueMission', chapter: slot.chapter, route: slot.route, city }), view);
}

/** Stop a mission under way. Its city keeps an ordinary build, but not a project or wonder it only makes for the mission. */
export function stopIn(orders: Order[], view: PlayerView, slot: Slot): Order[] {
  if (viewOf(view, view.me, slot)?.status !== 'active') return withoutMission(orders, view, slot);
  return missionOrder(orders, slot)?.city === null ? orders : stopOver(orders, view, slot);
}
const stopOver = (orders: Order[], view: PlayerView, slot: Slot): Order[] =>
  closeDeed(give(takeBack(orders, view, slot), view, { type: 'PursueMission', chapter: slot.chapter, route: slot.route, city: null, ...(orders.length > 0 && { undo: orders }) }), view);

/** Whether this order stops the great deed's mission, which ends its landmark in every city. */
const stopsDeed = (view: PlayerView, o: PursueMission): boolean => o.city === null && textOf(view, o)?.great_deed !== undefined && viewOf(view, view.me, o)?.status === 'active';
/** Moving or stopping a wonder mission, or stopping the great deed's, must release the city's build even when
 * the player cancels every manual change to that queue. */
function missionRelease(orders: Order[], view: PlayerView, city: CityId) {
  const { standing } = production(view, [], city);
  const mission = view.missions?.find((m) => m.player === view.me && m.status === 'active' && m.city === city && asksWonder(view, m));
  const moved = mission && standing.some((x) => x.kind === 'Wonder' && isGreatWork(x.building)) ? missionOrder(orders, mission) : undefined;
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
export function withoutOrderAt(orders: Order[], view: PlayerView | null, index: number): Order[] {
  const o = orders[index];
  // The player's order and the queue a mission made of it are one row in the turn's list.
  if (o?.type === 'SetProduction' || o?.type === 'SetProductionQueue') {
    const rest: Order[] = orders.filter((x) => !isProductionOrder(x, o.city));
    const release = view && missionRelease(orders, view, o.city);
    if (release) rest.splice(rest.indexOf(release.away) + 1, 0, { type: 'SetProductionQueue', city: o.city, queue: release.queue });
    return rest;
  }
  return view && o?.type === 'PursueMission' ? withoutMission(orders, view, o) : removeOrderAt(orders, index);
}
