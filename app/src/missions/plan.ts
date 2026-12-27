// This turn's orders for a mission. Beginning one is two orders given together: the mission, and its city's production
// with the mission's item first and the old build next, which is what the engine does itself when the mission begins
// (core `missions/auto.rs::take_up`). Given as orders, every screen that reads a city's production agrees from the click.
import { isGreatWork, sameItem } from '../data';
import { effectiveProduction, isProductionOrder, productionQueue, removeOrderAt, setProductionQueue } from '../orders';
import type { CityId, Order, PlayerView, ProductionItem } from '../types';
import { missionText } from './catalog';
import { MAX_UNDER_WAY, missionOrder, sameSlot, underWay, viewOf, type PursueMission, type Slot } from './model';

type Queue = readonly ProductionItem[];
const same = (a: Queue, b: Queue) => a.length === b.length && a.every((x, i) => sameItem(x, b[i]!));
/** The mission's item first, then what the city was making. A project never waits: it would hold up everything after it. */
const withNext = (queue: Queue, next: ProductionItem): ProductionItem[] =>
  [next, ...queue.filter((x, i) => !sameItem(x, next) && !(i === 0 && x.kind === 'Project'))];
/** Without the mission's project or wonder: a project never ends by itself, and a wonder needs its mission. */
const withoutWork = (queue: Queue, next: ProductionItem | undefined, wonder: boolean): ProductionItem[] =>
  queue.filter((x) => !(next?.kind === 'Project' && sameItem(x, next)) && !(wonder && x.kind === 'Wonder' && isGreatWork(x.building)));
/** Whether the mission is the one that lets its city build a world wonder: a people has one such mission. */
const asksWonder = (view: PlayerView, slot: Slot): boolean =>
  missionText(view.players.find((p) => p.id === view.me)?.faction, slot.chapter, slot.route)?.wonder !== undefined;

function production(view: PlayerView, orders: Order[], city: CityId) {
  const d = view.cities.find((c) => c.id === city)?.detail;
  const standing: ProductionItem[] = [...(d?.producing ? [d.producing] : []), ...(d?.production_queue ?? [])];
  return { standing, ordered: orders.some((o) => isProductionOrder(o, city)), now: effectiveProduction(orders, city, d?.producing ?? null),
    queue: productionQueue(orders, city, d?.producing ?? null, d?.production_queue) };
}
const dropProduction = (orders: Order[], city: CityId): Order[] => orders.filter((o) => !isProductionOrder(o, city));

/** Mission orders come before the rest: a build picked by hand afterwards then has the last word, and a wonder finds its mission. */
function give(orders: Order[], order: PursueMission): Order[] {
  const at = orders.findLastIndex((o) => o.type === 'PursueMission') + 1;
  return [...orders.slice(0, at), order, ...orders.slice(at)];
}

/** Take back this turn's order for a mission, with the production it gave its city. */
export function withoutMission(orders: Order[], view: PlayerView, slot: Slot): Order[] {
  const order = missionOrder(orders, slot), v = viewOf(view, view.me, slot);
  if (!order) return orders;
  let out = orders.filter((o) => o !== order);
  // The city it was leaving goes on with its work.
  if (v?.status === 'active' && v.city !== undefined) {
    const p = production(view, out, v.city);
    if (p.ordered && same(p.queue, withoutWork(p.standing, v.next, asksWonder(view, slot)))) out = dropProduction(out, v.city);
  }
  const next = v?.cities?.find((c) => c.city === order.city)?.next;
  if (order.city !== null && next) {
    const p = production(view, out, order.city);
    if (p.ordered) {
      const rest = p.queue.filter((x) => !sameItem(x, next) || p.standing.some((s) => sameItem(s, next)));
      out = same(p.queue, withNext(p.standing, next)) || same(rest, p.standing) ? dropProduction(out, order.city) : setProductionQueue(out, order.city, rest, p.standing);
    }
  }
  // A mission begun in the room this one had made goes too.
  const mine = underWay(view, out).find((m) => sameSlot(m, slot));
  const clash = mine && (underWay(view, out).find((m) => !sameSlot(m, slot) && m.city === mine.city)
    ?? (underWay(view, out).length > MAX_UNDER_WAY ? out.findLast((o): o is PursueMission => o.type === 'PursueMission' && o.city !== null) : undefined));
  return clash ? withoutMission(out, view, clash) : out;
}

/** Begin a mission in a city, or move it there: the city turns to it at once. */
export function beginIn(orders: Order[], view: PlayerView, slot: Slot, city: CityId): Order[] {
  const v = viewOf(view, view.me, slot), clean = missionOrder(orders, slot) ? withoutMission(orders, view, slot) : orders;
  // Back to the city it is already in: taking the order back is all it needs.
  if (v?.status === 'active' && v.city === city) return clean;
  let out = give(clean, { type: 'PursueMission', chapter: slot.chapter, route: slot.route, city });
  if (v?.status === 'active' && v.city !== undefined) out = leave(out, view, v.city, v.next, asksWonder(view, slot));
  const next = v?.cities?.find((c) => c.city === city)?.next, p = production(view, out, city);
  return next && !sameItem(p.now, next) ? setProductionQueue(out, city, withNext(p.queue, next), p.standing) : out;
}

/** Stop a mission under way. Its city keeps an ordinary build, but not a project or wonder it only makes for the mission. */
export function stopIn(orders: Order[], view: PlayerView, slot: Slot): Order[] {
  const v = viewOf(view, view.me, slot);
  if (v?.status !== 'active') return withoutMission(orders, view, slot);
  const out = give(missionOrder(orders, slot) ? withoutMission(orders, view, slot) : orders, { type: 'PursueMission', chapter: slot.chapter, route: slot.route, city: null });
  return v.city === undefined ? out : leave(out, view, v.city, v.next, asksWonder(view, slot));
}

function leave(orders: Order[], view: PlayerView, city: CityId, next: ProductionItem | undefined, wonder: boolean): Order[] {
  const p = production(view, orders, city), rest = withoutWork(p.queue, next, wonder);
  return rest.length === p.queue.length ? orders : setProductionQueue(orders, city, rest, p.standing);
}

/** Take one order out of the list; a mission's takes its city's production with it. */
export function withoutOrderAt(orders: Order[], view: PlayerView | null, index: number): Order[] {
  const o = orders[index];
  return view && o?.type === 'PursueMission' ? withoutMission(orders, view, o) : removeOrderAt(orders, index);
}
