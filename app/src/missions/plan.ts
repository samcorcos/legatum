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

/** What giving a mission's order did to a city's production, to take it back exactly. `before` is null when the turn had no order there. */
interface Change { city: CityId; before: Queue | null; given: Queue; added?: ProductionItem }
const changes = new WeakMap<PursueMission, Change[]>();

/** The same from the standing production alone, for an order that came back from a saved turn. */
function changesOf(view: PlayerView, order: PursueMission, slot: Slot): Change[] {
  const known = changes.get(order), v = viewOf(view, view.me, slot), out: Change[] = [];
  if (known) return known;
  if (v?.status === 'active' && v.city !== undefined) out.push({ city: v.city, before: null, given: withoutWork(production(view, [], v.city).standing, v.next, asksWonder(view, slot)) });
  const next = v?.cities?.find((c) => c.city === order.city)?.next;
  if (order.city !== null && next) {
    const { standing } = production(view, [], order.city);
    out.push({ city: order.city, before: null, given: withNext(standing, next), added: standing.some((x) => sameItem(x, next)) ? undefined : next });
  }
  return out;
}

/** Take back this turn's order for a mission, with the production it gave its city. */
export function withoutMission(orders: Order[], view: PlayerView, slot: Slot): Order[] {
  const order = missionOrder(orders, slot);
  if (!order) return orders;
  let out = orders.filter((o) => o !== order);
  for (const { city, before, given, added } of changesOf(view, order, slot)) {
    const p = production(view, out, city);
    if (!p.ordered) continue;
    // Edited since: the player's edit stays, less the item only the mission wanted.
    const at = added ? p.queue.findIndex((x) => sameItem(x, added)) : -1;
    const back = same(p.queue, given) ? before : at < 0 ? p.queue : p.queue.filter((_, i) => i !== at);
    out = !back || same(back, p.standing) ? dropProduction(out, city) : setProductionQueue(out, city, [...back], p.standing);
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
  const order: PursueMission = { type: 'PursueMission', chapter: slot.chapter, route: slot.route, city }, made: Change[] = [];
  changes.set(order, made);
  let out = give(clean, order);
  if (v?.status === 'active' && v.city !== undefined) out = leave(out, view, v.city, v.next, asksWonder(view, slot), made);
  const next = v?.cities?.find((c) => c.city === city)?.next, p = production(view, out, city);
  if (!next || sameItem(p.now, next)) return out;
  const given = withNext(p.queue, next);
  made.push({ city, before: p.ordered ? p.queue : null, given, added: p.queue.some((x) => sameItem(x, next)) ? undefined : next });
  return setProductionQueue(out, city, given, p.standing);
}

/** Stop a mission under way. Its city keeps an ordinary build, but not a project or wonder it only makes for the mission. */
export function stopIn(orders: Order[], view: PlayerView, slot: Slot): Order[] {
  const v = viewOf(view, view.me, slot);
  if (v?.status !== 'active') return withoutMission(orders, view, slot);
  const order: PursueMission = { type: 'PursueMission', chapter: slot.chapter, route: slot.route, city: null }, made: Change[] = [];
  changes.set(order, made);
  const out = give(missionOrder(orders, slot) ? withoutMission(orders, view, slot) : orders, order);
  return v.city === undefined ? out : leave(out, view, v.city, v.next, asksWonder(view, slot), made);
}

function leave(orders: Order[], view: PlayerView, city: CityId, next: ProductionItem | undefined, wonder: boolean, made: Change[]): Order[] {
  const p = production(view, orders, city), rest = withoutWork(p.queue, next, wonder);
  if (rest.length === p.queue.length) return orders;
  made.push({ city, before: p.ordered ? p.queue : null, given: rest });
  return setProductionQueue(orders, city, rest, p.standing);
}

/** Take one order out of the list; a mission's takes its city's production with it. */
export function withoutOrderAt(orders: Order[], view: PlayerView | null, index: number): Order[] {
  const o = orders[index];
  return view && o?.type === 'PursueMission' ? withoutMission(orders, view, o) : removeOrderAt(orders, index);
}
