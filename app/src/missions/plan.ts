// This turn's orders for a mission. Beginning one is two orders given together: the mission, and its city's production
// with the mission's item first and the old build next, which is what the engine does itself when the mission begins
// (core `missions/auto.rs::take_up`). Given as orders, every screen that reads a city's production agrees from the click.
import { isGreatWork, sameItem } from '../data';
import { effectiveProduction, isProductionOrder, isPurchase, productionQueue, removeOrderAt, setProductionQueue } from '../orders';
import { playerQueue } from '../provinces';
import type { CityId, Order, PlayerView, ProductionItem } from '../types';
import { missionText } from './catalog';
import { greatDeedOpen, isDeedBuild, MAX_UNDER_WAY, missionOrder, missionsLaid, sameSlot, underWay, viewOf, type PursueMission, type Slot } from './model';

type Queue = readonly ProductionItem[];
const same = (a: Queue, b: Queue) => a.length === b.length && a.every((x, i) => sameItem(x, b[i]!));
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
const asksWonder = (view: PlayerView, slot: Slot): boolean =>
  missionText(view.players.find((p) => p.id === view.me)?.faction, slot.chapter, slot.route)?.wonder !== undefined;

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

/** The great deed's own orders go with its mission: its landmark in any city's queue, and its action. */
function closeDeed(orders: Order[], view: PlayerView): Order[] {
  if (greatDeedOpen(missionsLaid(view, orders))) return orders;
  return orders.flatMap((o): Order[] => {
    if (o.type === 'Action') return o.action.action === 'ChooseFreeTechs' ? [o] : [];
    if (o.type === 'SetProduction' || o.type === 'BuyItem') return o.item && isDeedBuild(o.item) ? [] : [o];
    if (o.type !== 'SetProductionQueue' || !o.queue.some(isDeedBuild)) return [o];
    const queue = o.queue.filter((x) => !isDeedBuild(x));
    return same(queue, production(view, [], o.city).standing) ? [] : [{ ...o, queue }];
  });
}

/** Take back this turn's order for a mission, with the production it gave its city and the work only it allowed. */
export const withoutMission = (orders: Order[], view: PlayerView, slot: Slot): Order[] =>
  missionOrder(orders, slot) ? closeDeed(takeBack(orders, view, slot), view) : orders;

function takeBack(orders: Order[], view: PlayerView, slot: Slot): Order[] {
  const order = missionOrder(orders, slot);
  if (!order) return orders;
  let out = orders.filter((o) => o !== order);
  // A mission begun in the room this one had made goes too, and first: its queue was made from this one's.
  const left = underWay(view, out), mine = left.find((m) => sameSlot(m, slot));
  const clash = mine && (left.find((m) => !sameSlot(m, slot) && m.city === mine.city)
    ?? (left.length > MAX_UNDER_WAY ? out.findLast((o): o is PursueMission => o.type === 'PursueMission' && o.city !== null) : undefined));
  if (clash) return takeBack(takeBack(orders, view, clash), view, slot);
  const at = orders.indexOf(order);
  for (const { city, next, to } of changesOf(view, order)) {
    const before = production(view, orders.slice(0, at), city), now = production(view, orders, city);
    if (!orders.some((o, i) => i > at && isProductionOrder(o, city))) continue;
    out = out.filter((o) => !isProductionOrder(o, city) || orders.indexOf(o) < at);
    if (same(now.queue, to(before.queue))) continue;
    // Edited since: the player's edit stays, less the item only the mission wanted.
    const extra = next && !before.queue.some((x) => sameItem(x, next)) ? now.queue.findIndex((x) => sameItem(x, next)) : -1;
    const dropWonder = city === order.city && asksWonder(view, order);
    const back = now.queue.filter((x, i) => i !== extra && !(dropWonder && x.kind === 'Wonder' && isGreatWork(x.building)));
    out = same(back, now.standing) ? out.filter((o) => !isProductionOrder(o, city)) : setProductionQueue(out, city, back, now.standing);
  }
  return out;
}

/** Begin a mission in a city, or move it there: the city turns to it at once. */
export function beginIn(orders: Order[], view: PlayerView, slot: Slot, city: CityId): Order[] {
  const v = viewOf(view, view.me, slot), clean = takeBack(orders, view, slot);
  // Back to the city it is already in: taking the order back is all it needs.
  if (v?.status === 'active' && v.city === city) return closeDeed(clean, view);
  return closeDeed(give(clean, view, { type: 'PursueMission', chapter: slot.chapter, route: slot.route, city }), view);
}

/** Stop a mission under way. Its city keeps an ordinary build, but not a project or wonder it only makes for the mission. */
export function stopIn(orders: Order[], view: PlayerView, slot: Slot): Order[] {
  const clean = takeBack(orders, view, slot);
  return closeDeed(viewOf(view, view.me, slot)?.status === 'active' ? give(clean, view, { type: 'PursueMission', chapter: slot.chapter, route: slot.route, city: null }) : clean, view);
}

/** Moving or stopping a wonder mission must release the old city's build even when
 * the player cancels every manual change to that queue. */
function wonderRelease(orders: Order[], view: PlayerView, city: CityId) {
  const mission = view.missions?.find((m) => m.player === view.me && m.status === 'active' && m.city === city);
  if (!mission || !asksWonder(view, mission)) return null;
  const away = missionOrder(orders, mission);
  if (!away || away.city === city) return null;
  const { standing } = production(view, [], city);
  if (!standing.some((x) => x.kind === 'Wonder' && isGreatWork(x.building))) return null;
  return { away, queue: withoutWork(standing, mission.next, true) };
}

/** The automatic release belongs to the mission row. Only later edits can be cancelled separately. */
export function isWonderRelease(orders: Order[], view: PlayerView, order: Order): boolean {
  if (order.type !== 'SetProductionQueue') return false;
  const release = wonderRelease(orders, view, order.city);
  return !!release && same(order.queue, release.queue) && !orders.some((o) => o !== order && isProductionOrder(o, order.city));
}

/** Take one order out of the list; a mission's takes its city's production with it. */
export function withoutOrderAt(orders: Order[], view: PlayerView | null, index: number): Order[] {
  const o = orders[index];
  // The player's order and the queue a mission made of it are one row in the turn's list.
  if (o?.type === 'SetProduction' || o?.type === 'SetProductionQueue') {
    const rest = orders.filter((x) => !isProductionOrder(x, o.city));
    const release = view && wonderRelease(orders, view, o.city);
    if (release) rest.splice(rest.indexOf(release.away) + 1, 0, { type: 'SetProductionQueue', city: o.city, queue: release.queue });
    return rest;
  }
  return view && o?.type === 'PursueMission' ? withoutMission(orders, view, o) : removeOrderAt(orders, index);
}
