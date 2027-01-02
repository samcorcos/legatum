import { thousands } from './score';
// Pure helpers for building and editing a seat's pending orders. Orders stay pending until the
// seat is Ready; every edit goes through here so the rules (one unit action per unit, one
// production/buy per city, one research choice) hold before validate() is even called.
import type {
  AircraftView,
  CityDetail,
  CityId,
  Hex,
  Order,
  OrderError,
  PlayerView,
  ProductionItem,
  ResearchView,
  TeamId,
  TechId,
  UnitId,
  UnitView,
  VeteranPerk,
} from './types';
import { sentOfferGold } from './deals';
import { isDeedBuild, isGreatWork, isWaterTerrain, RULES, UNIT_NAME, itemName, sameItem, techName } from './data';
import { isIndustryMode } from './industry';
import { purchaseCost } from './market';
import { hexEq, tileIndex, toOffset } from './hex';
import { atWar, diplomaticCost, joinLapse, offerLabel, queuedWarTeams, teamName, treatyLabel, withQueuedWars } from './diplomacy';
import { defenderAt } from './combat';
import { ownerName } from './barbarians';
import { empireOfPlayer, headNameIfMet, nameIfMet, placeName } from './empires';
import { possessiveName } from './plural';
import { withThe } from './resources';
import { aircraftNeedingOrders, type Hold } from './airWing';
import { cityFireView, cityFireIsLethal, upgradeSaves } from './cityFire';
import { eligibleUpgradeTarget, pendingSpend } from './ui/productionPurchases';
import { hasRangedShot } from './rangedTargets';
import { isKnownOrderKind } from './orderDecoding';
import { peaceScope, peaceScopeForAction } from './peaceScope';
import { actTitle, demandName, ourAct, paidText, settledCount, weDemand } from './limitedWars';
import { perkName } from './promotion';
import { hireGold } from './hire';
import { sweepNext } from './sweep';
import { missionText } from './missions/catalog';
import { standingView } from './missions/model';

export const UNIT_ACTIONS = new Set<Order['type']>([
  'SetAutomation',
  'SetAutoFire',
  'MoveUnit',
  'MoveUnitPath',
  'SleepUnit',
  'SkipUnit',
  'FoundCity',
  'DisbandUnit',
  'RangedAttack',
  'UpgradeUnit',
  'UpgradeSiege',
  'RemoveSiege',
  'Pillage',
]);

/** One action per aircraft. DisbandUnit uses the shared unit ID rather than the `plane` field. */
export function airOrderPlane(order: Order): UnitId | null {
  if ('plane' in order) return order.plane;
  return order.type === 'DisbandUnit' ? order.unit : null;
}

export function setAirOrder(orders: Order[], order: Order): Order[] {
  const plane = airOrderPlane(order);
  if (plane === null) throw new Error(`${order.type} is not an air order`);
  return [...clearAirOrder(orders, plane), order];
}

export function clearAirOrder(orders: Order[], plane: UnitId): Order[] {
  return orders.filter((o) => airOrderPlane(o) !== plane);
}

export function pendingAirOrder(orders: Order[], plane: UnitId): Order | undefined {
  return orders.find((o) => airOrderPlane(o) === plane);
}

/** Owned aircraft due to leave before city purchases and rebases. Even a refused first action uses its slot. */
export function queuedAircraftDisbands(view: PlayerView, orders: readonly Order[], errors: readonly Pick<OrderError, 'index'>[]): AircraftView[] {
  if (!view.players.find((p) => p.id === view.me)?.alive) return [];
  return (view.aircraft ?? []).filter((plane) => {
    if (plane.owner !== view.me) return false;
    const index = orders.findIndex((order) => airOrderPlane(order) === plane.id);
    return orders[index]?.type === 'DisbandUnit' && !errors.some((error) => error.index === index);
  });
}

export function orderUnit(o: Order): UnitId | null {
  return 'unit' in o ? o.unit : null;
}

export function orderCity(o: Order): CityId | null {
  return 'city' in o ? o.city : null;
}

/** Replace any unit action for the same unit (a unit gets one action per turn). */
export function setUnitOrder(orders: Order[], order: Order): Order[] {
  const unit = orderUnit(order);
  if (unit === null || !UNIT_ACTIONS.has(order.type)) throw new Error(`${order.type} is not a unit action`);
  return [...orders.filter((o) => !(UNIT_ACTIONS.has(o.type) && orderUnit(o) === unit)), order];
}

export function clearUnitOrder(orders: Order[], unit: UnitId): Order[] {
  return orders.filter((o) => !(UNIT_ACTIONS.has(o.type) && orderUnit(o) === unit));
}

export function pendingUnitOrder(orders: Order[], unit: UnitId): Order | undefined {
  return orders.find((o) => UNIT_ACTIONS.has(o.type) && orderUnit(o) === unit);
}

export type PromoteOrder = Extract<Order, { type: 'PromoteUnit' }>;

/** Set or replace a unit's free-action veteran promotion without touching its normal turn action. */
export function setPromoteOrder(orders: Order[], unit: UnitId, perk: VeteranPerk): Order[] {
  return [...orders.filter((o) => !(o.type === 'PromoteUnit' && o.unit === unit)), { type: 'PromoteUnit', unit, perk }];
}

export function pendingPromoteOrder(orders: Order[], unit: UnitId): PromoteOrder | undefined {
  return orders.find((o): o is PromoteOrder => o.type === 'PromoteUnit' && o.unit === unit);
}

export type RenameOrder = Extract<Order, { type: 'RenameUnit' }>;

/** Set or replace a unit's free-action veteran rename without touching its normal turn action. */
export function setRenameOrder(orders: Order[], unit: UnitId, name: string): Order[] {
  return [...orders.filter((o) => !(o.type === 'RenameUnit' && o.unit === unit)), { type: 'RenameUnit', unit, name }];
}

export function pendingRenameOrder(orders: Order[], unit: UnitId): RenameOrder | undefined {
  return orders.find((o): o is RenameOrder => o.type === 'RenameUnit' && o.unit === unit);
}

/**
 * What the player ordered for a city before a mission's order (`missions/plan.ts`) laid its own work ahead of it. It
 * stays in the list, so taking the mission back brings it back, also after a reload; the city's last order stands.
 */
function keptUnderMission(orders: readonly Order[], city: CityId): Set<Order> {
  const last = orders.findLastIndex((o) => isProductionOrder(o, city));
  return new Set(orders.filter((o, i) => isProductionOrder(o, city)
    && orders.some((m, j) => j > i && m.type === 'PursueMission' && (m.city === city || j < last))));
}
/** Whether a later order for the same city replaces this one, so a list of the turn's orders leaves it out. */
export const isReplacedOrder = (orders: readonly Order[], index: number): boolean => {
  const o = orders[index];
  return !!o && 'city' in o && o.city !== null && isProductionOrder(o, o.city) && orders.some((x, i) => i > index && isProductionOrder(x, o.city!));
};

/** How many orders a list of the turn shows. */
export const shownOrders = (orders: readonly Order[]): number => orders.filter((_, i) => !isReplacedOrder(orders, i)).length;

const queueOf = (o: Extract<Order, { type: 'SetProduction' | 'SetProductionQueue' }>): ProductionItem[] => (o.type === 'SetProduction' ? [o.item] : o.queue);

type BuildTest = (item: ProductionItem) => boolean;
export const isWorldWonder: BuildTest = (item) => item.kind === 'Wonder' && isGreatWork(item.building);

/** What a mission build took the place of when it was ordered this turn: `item` is absent when it only joined the
 * queue. Null when the turn began with the mission build in the queue, or no order has one. */
function buildReplaced(orders: readonly Order[], city: CityId, standing: readonly ProductionItem[], matches: BuildTest): { item?: ProductionItem } | null {
  const queues = [standing, ...orders.flatMap((o) => (isProductionOrder(o, city) ? [queueOf(o)] : []))];
  let at = queues.findLastIndex((q) => q.some(matches));
  while (at > 0 && queues[at - 1]!.some(matches)) at -= 1;
  if (at <= 0) return null;
  const before = queues[at - 1]!, queue = queues[at]!;
  return { item: before.length === queue.length ? before[queue.findIndex(matches)] : undefined };
}

/** A queue without the mission build: what it replaced is back in its place, unless the player has queued that again. */
function withoutBuild(queue: readonly ProductionItem[], replaced: ProductionItem | undefined, matches: BuildTest): ProductionItem[] {
  const many = replaced?.kind === 'Unit' || (replaced?.kind === 'Building' && replaced.building === 'UpgradeWalls');
  const back = replaced && (many || !queue.some((x) => sameItem(x, replaced))) ? [replaced] : [];
  return queue.flatMap((x) => (matches(x) ? back : [x]));
}

/** A city's production orders without the mission build, every other edit kept. */
export function withoutBuildOrders(orders: Order[], city: CityId, standing: readonly ProductionItem[], matches: BuildTest): Order[] {
  const replaced = buildReplaced(orders, city, standing, matches)?.item;
  let before = standing;
  return orders.flatMap((o): Order[] => {
    if (!isProductionOrder(o, city)) return [o];
    const had = queueOf(o).some(matches), queue = had ? withoutBuild(queueOf(o), replaced, matches) : queueOf(o);
    if (had && sameQueue(queue, before)) return [];
    before = queue;
    return [had ? { type: 'SetProductionQueue', city, queue } : o];
  });
}

export const sameQueue = (a: readonly ProductionItem[], b: readonly ProductionItem[]): boolean => a.length === b.length && a.every((x, i) => sameItem(x, b[i]!));

/** The queue of a city that goes on without the mission build its new `queue` has. It stays in the list just before that
 * queue's order, so that cancelling the mission brings back what the mission build replaced, also after a reload. */
function underBuild(orders: readonly Order[], city: CityId, queue: readonly ProductionItem[], standing: readonly ProductionItem[], matches: BuildTest): ProductionItem[] | null {
  if (!queue.some(matches)) return null;
  const before = productionQueue(orders, city, null, [...standing]);
  if (!before.some(matches)) return before;
  const replaced = buildReplaced(orders, city, standing, matches);
  return replaced && withoutBuild(queue, replaced.item, matches);
}

export function setProductionQueue(
  orders: Order[],
  city: CityId,
  queue: ProductionItem[],
  standing?: readonly ProductionItem[],
): Order[] {
  const kept = keptUnderMission(orders, city), rest = orders.filter((o) => !isProductionOrder(o, city) || kept.has(o));
  // Reverting an initially empty queue drops the redundant empty-queue order; non-empty queues always emit
  // an explicit SetProductionQueue so the waiting head starts.
  if (standing?.length === 0 && queue.length === 0 && !kept.size) {
    return rest;
  }
  const buy = rest.findIndex((o) => isPurchase(o, city));
  // A move releases the old city's wonder before the destination starts it. Editing
  // that release must not move it behind the destination's queue.
  const replaced = orders.findLastIndex((o) => isProductionOrder(o, city) && !kept.has(o));
  // Everything after the last replacement survives in rest.
  const position = replaced < 0 ? rest.length : rest.length - (orders.length - replaced - 1);
  const index = buy < 0 ? position : Math.min(position, buy);
  const under = underBuild(orders, city, queue, standing ?? [], isDeedBuild) ?? underBuild(orders, city, queue, standing ?? [], isWorldWonder);
  const keep: Order[] = under && !sameQueue(under, productionQueue(rest, city, null, [...standing ?? []])) ? [{ type: 'SetProductionQueue', city, queue: under }] : [];
  return [...rest.slice(0, index), ...keep, { type: 'SetProductionQueue', city, queue }, ...rest.slice(index)];
}

/** Whether `after` is the same city's queue as `before` with only builds added at the end. */
export const extendsQueue = (before: Order | undefined, after: Order | undefined): boolean =>
  before?.type === 'SetProductionQueue' && after?.type === 'SetProductionQueue' && before.city === after.city
  && after.queue.length > before.queue.length && before.queue.every((item, i) => sameItem(item, after.queue[i]));

export function productionQueue(orders: readonly Order[], city: CityId, current: ProductionItem | null, tail: ProductionItem[] = []): ProductionItem[] {
  const pending = orders.findLast((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city);
  if (pending?.type === 'SetProductionQueue') return pending.queue;
  if (pending?.type === 'SetProduction') return [pending.item];
  return [...(current ? [current] : []), ...tail];
}

/** `item` is in the city's `queue`, or an accepted order buys it this turn. */
export const onTheWay = (accepted: readonly Order[], city: CityId, queue: readonly ProductionItem[], item: ProductionItem): boolean =>
  queue.some((q) => sameItem(q, item)) || accepted.some((o) => o.type === 'BuyItem' && o.city === city && sameItem(o.item, item));

/**
 * The queue after "Build": the item goes first and replaces the current build (whose progress stays banked with it). A
 * waiting queue behind an idle city keeps its other items. A building is never queued twice.
 */
export function queueAfterBuild(queue: ProductionItem[], producing: ProductionItem | null, item: ProductionItem): ProductionItem[] {
  const rest = queue.slice(producing || sameItem(item, queue[0]) ? 1 : 0);
  // Upgrade Walls can be queued once per stack left: Build moves its first queued copy to the
  // front and keeps the others (the head itself, when it is already that copy).
  if (item.kind === 'Building' && item.building === 'UpgradeWalls') {
    const first = sameItem(item, queue[0]) ? -1 : rest.findIndex((queued) => sameItem(item, queued));
    return [item, ...rest.filter((_, i) => i !== first)];
  }
  // A wonder is one build on any of its tiles.
  const copy = (queued: ProductionItem) => item.kind === 'Wonder' ? queued.kind === 'Wonder' && queued.building === item.building
    : (item.kind === 'Building' || item.kind === 'Improvement') && sameItem(item, queued);
  return [item, ...rest.filter((queued) => !copy(queued))];
}

/** Retained, blocked queue entries are not the active build. Pending choices override it. */
export function effectiveProduction(orders: readonly Order[], city: CityId, current: ProductionItem | null): ProductionItem | null {
  return productionQueue(orders, city, current)[0] ?? null;
}

/** The engine quotes each active build separately, including the idle city when a queue is cleared. */
export function productionYields(detail: CityDetail, producing: ProductionItem | null) {
  const changed = producing !== detail.producing && !sameItem(producing, detail.producing);
  const option = producing ? detail.options.find((o) => sameItem(o.item, producing)) : undefined;
  const planned = changed ? (producing ? option?.yields ?? detail.yields : detail.idle_yields ?? detail.yields) : detail.yields;
  return { changed, option, planned };
}

export function pendingProduction(orders: Order[], city: CityId): ProductionItem | null {
  const o = orders.findLast((x) => (x.type === 'SetProduction' || x.type === 'SetProductionQueue') && x.city === city);
  return o?.type === 'SetProduction' ? o.item : o?.type === 'SetProductionQueue' ? o.queue[0] ?? null : null;
}

/** A city has one purchase a turn: a Buy or a tile. */
export const isPurchase = (o: Order, city: CityId) => (o.type === 'BuyItem' || o.type === 'BuyTile') && o.city === city;

export function toggleBuy(orders: Order[], city: CityId, item: ProductionItem): Order[] {
  const buy = orders.find((o) => isPurchase(o, city));
  const rest = orders.filter((o) => !isPurchase(o, city));
  return buy?.type === 'BuyItem' && sameItem(buy.item, item) ? rest : [...rest, { type: 'BuyItem', city, item }];
}

export type TileOrder = Extract<Order, { type: 'BuyTile' }>;

/** The tile `city` is queued to buy, if any. */
export const pendingTile = (orders: Order[], city: CityId) => orders.find((o): o is TileOrder => o.type === 'BuyTile' && o.city === city);

/** Buy (or, clicked again, cancel) one tile for `city`: it replaces any other purchase there, as a second Buy does. */
export function toggleBuyTile(orders: Order[], city: CityId, tile: Hex): Order[] {
  const same = pendingTile(orders, city);
  const rest = orders.filter((o) => !isPurchase(o, city));
  return same && hexEq(same.tile, tile) ? rest : [...rest, { type: 'BuyTile', city, tile }];
}

/** null means no edit; [] is an explicit clear, never a fallback to current. */
export function pendingResearchQueue(orders: Order[]): TechId[] | null {
  const o = orders.findLast((x) => x.type === 'SetResearch' || x.type === 'SetResearchQueue');
  return o?.type === 'SetResearchQueue' ? o.techs : o?.type === 'SetResearch' ? [o.tech] : null;
}

export function effectiveResearchQueue(orders: Order[], research: ResearchView): TechId[] {
  return pendingResearchQueue(orders) ?? (research.queue?.length ? research.queue : research.current ? [research.current] : []);
}

// A refused order stays in the list, so the list answers two questions. Ask each in its own way (#4798):
// - What will happen, so what is spent, promised or planned: `acceptedOrders`.
// - What holds this place, so what a new order replaces and Cancel takes back: `heldOrder`. It says with the order whether it was refused.

/** What will happen: the orders the core accepted. `errors` names the refused ones by their place in the list. */
export const acceptedOrders = (orders: readonly Order[], errors: readonly OrderError[] = []): Order[] => orders.filter((_, i) => !errors.some((e) => e.index === i));
/** Why `order`, one of `orders`, is refused; undefined when it is not. */
export const refusalOf = (orders: readonly Order[] | undefined, errors: readonly OrderError[] | undefined, order: Order | undefined): string | undefined =>
  (order && orders ? errors?.find((e) => orders[e.index] === order)?.message : undefined);
/**
 * A refused mission order carries its reason itself, under a key that no save, server or engine ever sees. The store marks it with every
 * list of errors it takes (`markRefusedMissions`), so the missions laid over the view leave it out on every screen, and the list is a new
 * one whenever that changes.
 */
const REFUSED = Symbol('refused');
type Marked = Order & { [REFUSED]?: string };
/** Why the game refused this mission order; undefined when it did not. */
export const missionRefusal = (order: Order | undefined): string | undefined => (order as Marked | undefined)?.[REFUSED];
/** The same list unless a mission's order became refused or accepted. With no errors, nothing in it is refused. */
export function markRefusedMissions(orders: Order[], errors: readonly OrderError[] = []): Order[] {
  let changed = false;
  const marked = orders.map((o, i): Order => {
    if (o?.type !== 'PursueMission') return o;
    const why = errors.find((e) => e.index === i)?.message;
    if (why === missionRefusal(o)) return o;
    changed = true;
    const { [REFUSED]: _, ...plain } = o as Marked;
    return why === undefined ? plain as Order : Object.assign(plain as Order, { [REFUSED]: why });
  });
  return changed ? marked : orders;
}
/** What holds a place: the first queued order that `is` the one meant, accepted or not, with the reason if it is refused. */
export function heldOrder<T extends Order>(orders: readonly Order[] | undefined, errors: readonly OrderError[] | undefined, is: (o: Order) => o is T): { order: T; refused?: string } | undefined;
export function heldOrder(orders: readonly Order[] | undefined, errors: readonly OrderError[] | undefined, is: (o: Order) => boolean): { order: Order; refused?: string } | undefined;
export function heldOrder(orders: readonly Order[] | undefined, errors: readonly OrderError[] | undefined, is: (o: Order) => boolean): { order: Order; refused?: string } | undefined {
  const order = orders?.find(is);
  return order && { order, refused: refusalOf(orders, errors, order) };
}

/** Recursive AI is chosen again this turn (core `recursive_ai`). */
export const pendingRecursiveAi = (orders: readonly Order[]): boolean => orders.some((o) => o.type === 'SetResearch' && o.tech === 'RecursiveAi');

/** This turn's order to research Recursive AI again: why it was refused, or null once accepted. Undefined without one. */
export function recursiveAiRefusal(orders: readonly Order[], errors: readonly OrderError[]): string | null | undefined {
  const index = orders.findIndex((o) => o.type === 'SetResearch' && o.tech === 'RecursiveAi');
  return index < 0 ? undefined : errors.find((e) => e.index === index)?.message ?? null;
}

export const toggleRecursiveAi = (orders: Order[]): Order[] => pendingRecursiveAi(orders)
  ? orders.filter((o) => !(o.type === 'SetResearch' && o.tech === 'RecursiveAi'))
  : [...orders.filter((o) => o.type !== 'SetResearch' && o.type !== 'SetResearchQueue'), { type: 'SetResearch', tech: 'RecursiveAi' }];

/** The research goal after this turn's edits, or null once it is known. */
export function researchGoal(orders: Order[], research: ResearchView): TechId | null {
  const o = orders.findLast((x) => x.type === 'SetResearchGoal');
  const goal = o?.type === 'SetResearchGoal' ? o.tech : research.goal ?? null;
  return goal && !research.known.includes(goal) ? goal : null;
}

/** Set the research goal, or clear it with null; back to the saved goal, no order is left. */
export function setResearchGoal(orders: Order[], tech: TechId | null, research: ResearchView): Order[] {
  const rest = orders.filter((o) => o.type !== 'SetResearchGoal');
  return tech === (research.goal ?? null) ? rest : [...rest, { type: 'SetResearchGoal', tech }];
}

/** Nothing left to choose: a technology is queued, or a goal will fill the empty queue (core `follow_research_goal`). */
export function researchChosen(orders: Order[], research: ResearchView): boolean {
  return effectiveResearchQueue(orders, research).length > 0 || researchGoal(orders, research) !== null;
}

export function setResearchQueue(orders: Order[], techs: TechId[], research: ResearchView): Order[] {
  const rest = orders.filter((o) => o.type !== 'SetResearch' && o.type !== 'SetResearchQueue');
  const current = effectiveResearchQueue([], research);
  return current.length === techs.length && current.every((t, i) => t === techs[i]) ? rest : [...rest, { type: 'SetResearchQueue', techs }];
}

export function removeOrderAt(orders: Order[], index: number): Order[] {
  return orders.filter((_, i) => i !== index);
}

/** Resting defence never suspends the cycle; only explicit standing orders do. A unit that city fire is sure to destroy this turn is never asked, unless it can still shoot. */
export function unitsNeedingOrders(view: PlayerView, orders: Order[], failedActions?: ReadonlyMap<UnitId, OrderError>): UnitView[] {
  const fire = cityFireView(view, orders);
  let spend: ReturnType<typeof pendingSpend> | null = null;
  return fire.units
    .filter((u) => {
      if (u.owner !== view.me) return false;
      const pending = pendingUnitOrder(orders, u.id);
      if (pending) return pending.type === 'SetAutomation' && !pending.automation && !pending.path?.length;
      // Walled-city fire destroys it before anyone moves: no order can save it, so it never asks (#1632).
      // A ranged unit with a target still asks: its shot lands together with the city's (core `resolve_ranged`).
      // So does one an upgrade saves (the upgrade lands before the shot, `cityFire.ts::upgradeSaves`).
      if (cityFireIsLethal(fire, u) && !hasRangedShot(fire, u)) {
        if (orders.length > 0) {
          spend ??= pendingSpend(view, orders, []);
          const bal = spend.available({ type: 'UpgradeUnit', unit: u.id }, orders.length);
          const liveTarget = eligibleUpgradeTarget(u, view, bal.gold, bal.stock);
          if (!upgradeSaves(fire, u, liveTarget)) return false;
        } else if (!upgradeSaves(fire, u)) {
          return false;
        }
      }
      // A standing order can keep running after its replacement fails. Give the player a chance to fix it.
      if (failedActions?.has(u.id)) return true;
      if (u.exit_path) return !u.goto && u.exit_path.length > 0;
      return u.standing_order === 'AutoFire' ? false : u.needs_orders || (!u.automation && !u.goto && !u.standing_order);
    })
    .sort((a, b) => a.id - b.id);
}

/** Where a unit stands, or for an aircraft its base city; null if it is gone. Unit and aircraft ids share one space. */
export function unitOrPlaneHex(view: PlayerView, id: UnitId): Hex | null {
  const unit = view.units.find((u) => u.id === id);
  if (unit) return unit.pos;
  const plane = view.aircraft?.find((a) => a.id === id);
  return (plane && view.cities.find((c) => c.id === plane.city)?.pos) ?? null;
}

/**
 * The next unit or aircraft needing orders after `current`, or null when none remain. It sweeps the map
 * (`sweep.ts`): the one nearest to `current` once that is answered (same tile or city first), or the next
 * on the tour when `current` still waits; with no `current`, the tour's start.
 */
export function nextUnitNeedingOrders(
  view: PlayerView,
  orders: Order[],
  current: UnitId | null,
  held?: Hold,
): { kind: 'unit' | 'air'; id: number } | null {
  const list = [
    ...unitsNeedingOrders(view, orders).map((u) => ({ kind: 'unit' as const, id: u.id, at: u.pos as Hex | null })),
    ...aircraftNeedingOrders(view, orders, held).map(({ plane, city }) => ({ kind: 'air' as const, id: plane.id, at: city.pos as Hex | null })),
  ];
  const kind = current === null ? undefined : view.units.some((u) => u.id === current) ? 'unit' : 'air';
  const next = sweepNext(list, list.find((u) => u.id === current), current === null ? null : unitOrPlaneHex(view, current), kind);
  return next ? { kind: next.kind, id: next.id } : null;
}

/** A city's own production order (Build or a queue edit). */
export const isProductionOrder = (o: Order, city: CityId): o is Extract<Order, { type: 'SetProduction' | 'SetProductionQueue' }> => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city;

/**
 * Why this turn's production order for `city` was refused, if it was. Orders are checked in list order, so a
 * build can be refused by an earlier one this turn (the last 10 Niter went to another city's Musketman).
 */
export function productionRefusal(orders: Order[], errors: OrderError[], city: CityId): string | null {
  return errorsWhere(orders, errors, (o) => isProductionOrder(o, city))[0] ?? null;
}

/** A refusal as the city panel shows it: no "Queue item 1:" prefix, and a closing full stop before what follows. */
export function refusalLine(message: string): string {
  const line = message.replace(/^Queue item \d+: /, '').trim();
  return /[.!?]$/.test(line) ? line : `${line}.`;
}

/** "Hamburg cannot start Musketman: Needs 10 Niter: you have 4 …" → "Musketman can't start: Needs 10 Niter". */
export function shortRefusal(message: string): string | null {
  const m = /cannot (?:start|produce) ([^:]+): ([^:.]+)/.exec(message);
  return m ? `${m[1]} can't start: ${m[2].trim()}` : null;
}

/** An order's name without its terms and dates: "Offer Trade to Rome". It promises nothing, so a refused order is called by it. */
export const orderTitle = (o: Order, view: PlayerView, orders: readonly Order[] = []): string => [orderWords(o, view, orders)].flat()[0]!;

/** Errors that belong to orders matching `pred`, with the order they refer to. */
export function errorsWhere(orders: Order[], errors: OrderError[], pred: (o: Order) => boolean): string[] {
  return errors.filter((e) => orders[e.index] && pred(orders[e.index])).map((e) => e.message);
}

export function coord(h: { q: number; r: number }): string {
  const [c, r] = toOffset(h);
  return `${c},${r}`;
}

/** Scouts, civilians and units embarked on Coast can sleep but do not fortify. */
export function canUnitFortify(view: PlayerView, unit: UnitView): boolean {
  return unit.military && unit.kind !== 'Scout'
    && !isWaterTerrain(view.tiles[tileIndex(unit.pos, view.width, view.height)]?.terrain);
}

/** One sentence for a Fortify, Sleep or Heal order, pending or standing: the unit card, the order list and the tile card all use it. */
export function sleepOrderText(unit: { military?: boolean; kind: string } | undefined, untilHealed: boolean): string {
  if (untilHealed) return 'Healing until full health, then asks for orders';
  return unit?.military && unit.kind !== 'Scout' ? 'Fortified until woken' : 'Sleeping until woken';
}

/**
 * What a move order attacks, named as the forecast card names it: the defender of a visible hostile unit or city on the
 * destination (the forecast card's choice: a city with HP defends before its garrison). Null for a
 * civilian mover, or a destination that is empty, friendly, at Peace or unseen.
 */
export function attackTargetName(view: PlayerView, mover: UnitId, to: Hex): string | null {
  const u = view.units.find((x) => x.id === mover);
  if (!u?.military) return null;
  const d = defenderAt(view, to);
  if (!d.unit && !d.city) return null;
  // A remembered city seen through fog is not a known target: the order may only move there.
  if (!d.unit && d.city?.visible === false) return null;
  if (d.owner === u.owner || !atWar(view, d.owner)) return null;
  return d.name;
}

/** Whether `o` is a Join that the team's plans in `view` settle first: its row carries the alert mark. */
export function joinWontHappen(o: Order, view: PlayerView): boolean {
  const call = o?.type === 'RespondToProposal' && o.accept && view.diplomacy.calls?.find((c) => c.id === o.proposal);
  return !!call && !!joinLapse(view, call);
}

/** A short human description of an order, for the pending orders list. `orders`: this turn's, so an attack on a War they declare reads as one (#2813). A Join is weighed against `view.diplomacy.queued`, so pass a view with the team's plans in it (`withLocalDiplomacy`). */
export const describeOrder = (o: Order, view: PlayerView, orders: readonly Order[] = []): string => [orderWords(o, view, orders)].flat().join('');

/** An order's name, and apart from it its terms and dates where it has some. Names hold " · " themselves ("Sparta · AI 5"), so the two can't be told apart afterwards. */
function orderWords(o: Order, view: PlayerView, orders: readonly Order[] = []): string | [name: string, terms: string] {
  // A corrupted or newer server order may reach a row before the next decoded snapshot.
  if (!o || !isKnownOrderKind(o.type)) return `Unknown order (${String(o?.type ?? 'missing kind')})`;
  const faction = (owner: number | undefined) => view.players.find((p) => p.id === owner)?.faction;
  const cityFaction = (id: CityId) => faction(view.cities.find((c) => c.id === id)?.owner);
  const unit = (id: UnitId) => {
    const u = view.units.find((u) => u.id === id);
    return u ? itemName({ kind: 'Unit', unit: u.kind }, faction(u.owner)) : `Unit ${id}`;
  };
  const city = (id: CityId) => view.cities.find((c) => c.id === id)?.name ?? `City ${id}`;
  const plane = (id: UnitId) => {
    const a = view.aircraft?.find((a) => a.id === id);
    return a ? itemName({ kind: 'Unit', unit: a.kind }, faction(a.owner)) : `Aircraft ${id}`;
  };
  // A target is named (its city, or whose unit), never a raw coordinate unless nothing is known there.
  const target = (at: Hex) => {
    const c = view.cities.find((c) => hexEq(c.pos, at));
    if (c) return c.name;
    const u = defenderAt(view, at).unit;
    if (u && u.owner !== view.me) return `${ownerName(view, u.owner)} ${itemName({ kind: 'Unit', unit: u.kind }, faction(u.owner))}`;
    return placeName(view, at) ?? coord(at);
  };
  const price = diplomaticCost(view, o);
  const cost = !price ? '' : ` · ${price} Gold`;
  const call = o.type === 'RespondToProposal' ? view.diplomacy?.calls?.find((c) => c.id === o.proposal) : undefined;
  const proposal = 'proposal' in o ? view.diplomacy?.proposals.find((p) => p.id === o.proposal) : undefined;
  const kind = 'proposal' in o ? (proposal ? offerLabel(proposal) : treatyLabel(undefined)) : '';
  // An offer is named by the other empire, not by its internal id.
  const them = (team: TeamId) => withThe(teamName(view, team));
  const offer = (dir: 'from' | 'to') => (proposal ? `offer ${dir} ${them(dir === 'from' ? proposal.from : proposal.to)}` : 'offer');
  switch (o.type) {
    case 'BreakTreaty': if (o.agreement === 'OpenBorders') return [`Close borders with ${them(o.with)}`, ` · ends turn ${view.turn + 1}`];
      return [`Leave the Alliance with ${them(o.with)}`, `${cost} · ends turn ${view.turn + 1}`];
    case 'DeclareWar': {
      const allied = view.diplomacy?.relations.some((r) => r.state === 'Alliance' && [r.a, r.b].includes(view.team) && [r.a, r.b].includes(o.against));
      // A surprise war on a team at plain Peace starts the same turn; only breaking an Alliance waits a turn (core `diplomacy`).
      return [`Declare War on ${allied ? 'your ally ' : ''}${withThe(nameIfMet(view, o.against))}`, allied ? `${cost} · betrayal · begins turn ${view.turn + 1}` : ' · begins this turn'];
    }
    case 'ProposeTreaty': {
      const action = view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.to === o.to && a.order.kind === o.kind);
      const scope = action && peaceScopeForAction(view, action);
      const terms = sentOfferGold(o);
      return [scope ? `Offer ${scope.title}` : `Offer ${treatyLabel(o.kind)} to ${them(o.to)}`,
        `${scope ? `.${scope.reason ? ` ${scope.reason}` : ''}` : ''}${cost ? `${cost} on activation` : ''}${terms ? ` · ${terms}` : ''} · arrives turn ${view.turn + 1}`];
    }
    case 'ProposeSettlement': return [actTitle(view, o.to, ourAct(view, o), weDemand(view, o)), `: ${settledCount(o.cities.length)}${o.concession ? ` · ${paidText(view, o.concession, o.impose)}` : ''} · ${o.impose ? 'from' : 'arrives'} turn ${view.turn + 1}`];
    case 'RespondToProposal':
      if (call) {
        const lapse = o.accept && joinLapse(view, call);
        return o.accept ? [`Join ${possessiveName(them(call.ally))} war on ${them(call.target)}`, ` · ${lapse ? `won’t happen, ${lapse}` : `at War from turn ${view.turn + 1}`}`]
          : [`Decline ${possessiveName(them(call.ally))} call to arms against ${them(call.target)}`, ' · the Alliance stands'];
      }
      if (proposal && (proposal.kind ?? 'Peace') === 'Peace') {
        const scope = peaceScope(view, proposal);
        const subject = demandName(view, proposal) ?? scope.subject;
        return [`${o.accept ? 'Accept' : 'Decline'} ${subject}`,
          `; ${o.accept ? `when both teams agree, it ${scope.ending}` : 'your wars continue'}.${scope.reason ? ` ${scope.reason}` : ''}${cost} · takes effect turn ${view.turn + 1}`];
      }
      return [`${o.accept ? 'Accept' : 'Decline'} ${kind} ${offer('from')}`, `${cost} · takes effect turn ${view.turn + 1}`];
    case 'WithdrawProposal': return [`Withdraw ${(proposal && demandName(view, proposal)) ?? `${kind} ${offer('to')}`}`, ` · takes effect turn ${view.turn + 1}`];
    case 'SetAutomation':
      return `${unit(o.unit)}: ${o.automation ? 'exploring by itself' : 'stop auto-explore'}${o.path?.length ? ` → ${coord(o.path[o.path.length - 1])}` : ''}`;
    case 'SetAutoFire': return `${unit(o.unit)}: ${o.enabled ? 'auto-fire from city' : 'stop auto-fire'}`;
    case 'MoveUnitPath': case 'MoveUnit': {
      const place = view.cities.find((c) => hexEq(c.pos, o.to))?.name ?? placeName(view, o.to, Infinity) ?? 'its destination';
      const foe = attackTargetName(withQueuedWars(view, queuedWarTeams(view, orders)), o.unit, o.to);
      // An attack names its target and keeps the place, so it never reads like a reposition (#1597).
      return foe ? `${unit(o.unit)}: attack ${foe}${foe === place ? '' : ` (${place})`}` : `${unit(o.unit)}: move to ${place}`;
    }
    case 'SleepUnit': {
      const subject = view.units.find((u) => u.id === o.unit);
      const text = sleepOrderText(subject, !!o.until_healed);
      return `${unit(o.unit)}: ${text.charAt(0).toLowerCase()}${text.slice(1)}`;
    }
    case 'SkipUnit':
      return `${unit(o.unit)}: skip this turn`;
    case 'FoundCity':
      return `${unit(o.unit)}: found a city`;
    case 'DisbandUnit':
      return `${view.aircraft?.some((a) => a.id === o.unit) ? plane(o.unit) : unit(o.unit)}: disband`;
    case 'RangedAttack':
      return `${unit(o.unit)}: ranged attack on ${target(o.target)}`;
    case 'UpgradeUnit':
      return `${unit(o.unit)}: upgrade`;
    case 'UpgradeSiege':
      return `${unit(o.unit)}: equip Siege`;
    case 'RemoveSiege':
      return `${unit(o.unit)}: remove Siege`;
    case 'PromoteUnit':
      return `${unit(o.unit)}: promote (${perkName(o.perk)})`;
    case 'RenameUnit':
      return `${unit(o.unit)}: rename to ${o.name}`;
    case 'Raze':
      return o.razing === false ? `Stop razing ${city(o.city)}` : `Raze ${city(o.city)}`;
    case 'Pillage': {
      const subject = view.units.find((u) => u.id === o.unit);
      const p = subject?.pillage;
      const gain = p?.heal ? ` (+${Math.min(p.heal, Math.max(0, 100 - (subject?.hp ?? 100)))} health)` : p?.gold ? ` (+${p.gold} Gold)` : '';
      return `${unit(o.unit)}: pillage${gain}`;
    }
    case 'AirStrike': return `${plane(o.plane)}: air strike on ${target(o.target)}`;
    case 'AirHeal': return `${plane(o.plane)}: healing in the hangar`;
    case 'AirRecon': return `${plane(o.plane)}: recon of ${target(o.target)}`;
    case 'Rebase': return `${plane(o.plane)}: rebase to ${city(o.to)}`;
    case 'UpgradeAircraft': {
      const a = view.aircraft?.find((p) => p.id === o.plane);
      const to = a?.upgrade_options?.find((u) => (o.to ? u.via === o.to : true))?.to;
      return `${plane(o.plane)}: upgrade${to ? ` to ${UNIT_NAME[to]}` : ''}`;
    }
    case 'SetProduction':
      return `${city(o.city)}: build ${itemName(o.item, cityFaction(o.city))}`;
    case 'PursueMission': {
      const text = missionText(view.players.find((p) => p.id === view.me)?.faction, o.chapter, o.route), name = text ? `the mission “${text.name}”` : 'a mission';
      // Read from the turn's start: a view with the order laid over it already has the mission under way.
      const now = standingView(view).missions?.find((m) => m.player === view.me && m.chapter === o.chapter && m.route === o.route && m.status === 'active');
      if (o.city === null) return `${now?.city !== undefined ? `${city(now.city)}: ` : ''}stop ${name}`;
      return `${city(o.city)}: ${now ? 'move' : 'begin'} ${name}${now ? ' here' : ''}`;
    }
    case 'SetProvinceFocus':
      return `${view.provinces?.provinces.find((p) => p.id === o.province)?.name ?? 'Province'}: focus on ${o.focus === 'Balanced' ? 'everything' : o.focus}`;
    case 'JoinProvince':
      return `${city(o.city)}: join a province`;
    case 'RunByHand':
      return o.city === null ? 'Leave every province city to its governor' : `${city(o.city)}: run by hand`;
    case 'DeclineForge':
      return `${city(o.city)}: no Forge`;
    case 'SetProductionQueue':
      return `${city(o.city)}: ${o.queue.length ? o.queue.map((item, i) => `${i + 1}. ${itemName(item, cityFaction(o.city))}`).join(' → ') : 'clear production queue'}`;
    case 'BuyItem':
      return `${city(o.city)}: buy ${itemName(o.item, cityFaction(o.city))}`;
    case 'BuyTile': {
      const tilePrice = view.cities.find((c) => c.id === o.city)?.detail?.buyable_tiles.find((b) => hexEq(b.tile, o.tile))?.price;
      return `${city(o.city)}: buy the tile at ${coord(o.tile)}${tilePrice === undefined ? '' : ` for ${tilePrice} Gold`}`;
    }
    case 'SetResearch':
      return `Research ${techName(o.tech, isIndustryMode(view))}${o.tech === 'RecursiveAi' && view.research?.again ? ' again' : ''}`;
    case 'SetResearchQueue':
      return o.techs.length ? `Research ${o.techs.map((t) => techName(t, isIndustryMode(view))).join(' → ')}` : 'Clear research queue';
    case 'SetResearchGoal': return o.tech ? `Research goal: ${techName(o.tech, isIndustryMode(view))}` : 'Clear the research goal';
    case 'SetScienceConversion': return `Convert Science to ${o.to}`;
    case 'MarketBuy': {
      const gold = purchaseCost(view, o.kind, o.amount);
      return [`Buy ${o.amount} ${o.kind}${gold === null ? '' : ` for ${thousands(gold)} Gold`}`, ' · arrives next turn'];
    }
    case 'MarketSell': return `Sell ${thousands(o.amount)} ${o.kind} at the world market`;
    case 'SetSellAbove': return o.above === null ? `Stop selling ${o.kind} every turn` : `Sell all ${o.kind} above ${thousands(o.above)} every turn`;
    case 'SetStandingBuy': return o.rule === null ? `Stop buying ${o.kind} every turn` : `Keep at least ${thousands(o.rule.keep)} ${o.kind}, for up to ${thousands(o.rule.price)} Gold each`;
    case 'Coalition': return `${o.join ? 'Join' : 'Leave'} the coalition against ${headNameIfMet(view, o.against)}`;
    case 'GiveGold': return `Give ${o.amount} Gold to ${withThe(empireOfPlayer(view, o.to))}`;
    case 'BuyCity': {
      const gold = view.city_buys?.find((b) => b.city === o.city && b.buyer === view.me)?.price;
      return [`Buy ${city(o.city)}`, `${gold === undefined ? '' : ` · ${gold} Gold`} · when the turn ends`];
    }
    case 'HireUnit': {
      const gold = hireGold(view, o);
      return [`Hire ${itemName({ kind: 'Unit', unit: o.kind }, 'Celts')}`, `${gold ? ` · ${gold} Gold` : ''} · when the turn ends`];
    }
    case 'Action':
      switch (o.action.action) {
        case 'Tomb': return o.action.build
          ? `Build the Royal Tomb: no city builds or grows while the work is on · ${view.actions?.tomb?.turns ?? 0} of ${view.actions?.tomb?.target ?? RULES.tombTurns} turns done`
          : `Pause the Royal Tomb: cities build and grow again · ${view.actions?.tomb?.turns ?? 0} of ${view.actions?.tomb?.target ?? RULES.tombTurns} turns kept`;
        case 'Broadcast': return `Share the Learning: every rival gains ${view.actions?.broadcast?.techs_each ?? 3} free technologies of its choice`;
        case 'RetireVeteran': return `${unit(o.action.unit)}: retire with honour · ${(view.actions?.retire?.retired ?? 0) + 1} of ${view.actions?.retire?.target ?? 3} toward Honour the Veterans`;
        case 'CallTheWild': return `Raise the Warbands: a warband camp in the territory of ${view.actions?.wild?.sites.length ?? 'every'} ${view.actions?.wild?.sites.length === 1 ? 'city' : 'cities'}`;
        case 'ChooseFreeTechs': return `Take free ${o.action.techs.length === 1 ? 'technology' : 'technologies'}: ${o.action.techs.map((t) => techName(t, isIndustryMode(view))).join(', ')}`;
      }
  }
  return `Unknown order (${String((o as { type?: unknown }).type ?? 'missing kind')})`;
}
