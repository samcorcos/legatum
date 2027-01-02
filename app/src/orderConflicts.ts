// Pre-Ready order-conflict warnings (#5402):
// - Buying a city targeted by a mission where BuyCity does not count (same-turn start, non-buyable terms, or unclosed Ring).
// - Placing an infinite Project ahead of other builds in a city queue (stalls subsequent builds).
// - Starting or running a mission in a city currently running an infinite Project.
// - Unescorted Settlers founding or moving into visible enemy capture reach (`settlerRisk.ts`).
import { isGrow, itemName, sameItem } from './data';
import { isOccupied } from './limitedWars';
import { missionText, type MissionText } from './missions/catalog';
import { missionAt, missionWork, missionsLaid, projectHolds, type Slot } from './missions/model';
import { acceptedOrders, effectiveProduction, isProductionOrder, productionQueue } from './orders';
import { movesThisTurn } from './provinces';
import { settlerOrderCaptureRisks } from './settlerRisk';
import type { CityId, CityView, Faction, Order, OrderError, PlayerView, ProductionItem } from './types';

/** A repeating city project (Gold, Science, Food, etc.) that never completes on its own. Egypt's Grow is finite when followed by another build. */
export const isInfiniteProject = (item: ProductionItem | null | undefined): item is Extract<ProductionItem, { kind: 'Project' }> =>
  item?.kind === 'Project' && !isGrow(item);

/**
 * Whether index 0 of `queue` is still the province governor's own project pick.
 * Core keeps `governor_pick` when the player queues behind it or starts a mission, and `provinces::schedule`
 * drops the governor's project that same turn (and `RunByHand` without a player production order also ends
 * the governor's project) — so it never stalls the queue or holds up a mission.
 */
export function isGovernorProjectHead(
  city: Pick<CityView, 'id' | 'detail'>,
  orders: readonly Order[],
  queue: readonly ProductionItem[],
): boolean {
  const d = city.detail;
  if (!d?.governed || !isInfiniteProject(d.producing)) return false;
  const handOrdered = orders.some(
    (o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city.id,
  );
  if (movesThisTurn(orders, 'RunByHand', city.id) && handOrdered) return false;
  return !!queue[0] && sameItem(queue[0], d.producing);
}

/**
 * Whether `now` is a hand-picked infinite Project that holds up `city`'s active mission
 * (excluding a province governor's pick and the mission's own project step).
 */
export function infiniteProjectHoldsMission(
  view: PlayerView,
  city: Pick<CityView, 'id' | 'detail'>,
  orders: readonly Order[],
  now: ProductionItem | null,
): boolean {
  if (!isInfiniteProject(now)) return false;
  const queue = city.detail ? productionQueue(orders, city.id, city.detail.producing, city.detail.production_queue) : [now];
  if (isGovernorProjectHead(city, orders, queue)) return false;
  if (!projectHolds(view, city.id, orders, now)) return false;
  const work = missionWork(view, city.id, orders);
  return !(work && sameItem(now, work.next));
}

export interface BuyCityMissionConflict {
  cityId: CityId;
  cityName: string;
  missionName: string;
  slot: Slot;
  text: string;
}

/** Whether core credits `BuyCity` for this mission's `Take` deed when started on an earlier turn (`Terms::buyable`). */
function missionTermsBuyable(text: MissionText | null): boolean {
  const kind = text?.terms?.kind;
  return text?.take !== undefined && (kind === 'taken' || kind === 'keep' || kind === 'hold');
}

/**
 * Warn when `BuyCity` targets a city named by one of your active or queued-this-turn missions in a
 * case where core drops the target instead of crediting the purchase (#5379 / #5420):
 * - Buying on the same turn the mission starts or moves (`since === view.turn`, core `begun_now`).
 * - Buying for non-buyable terms/deeds (`Terms::Return`, `Terms::Triumph`, etc.).
 * - Buying before an unclosed `Deed::Ring` is completed (`!target.ringed`).
 * Active `Take` missions with `Taken`, `Hold`, or `Keep` terms started on an earlier turn credit the
 * purchase, so they do not warn.
 */
export function buyCityMissionConflict(
  view: PlayerView,
  cityId: CityId,
  orders: readonly Order[] = [],
  errors: readonly OrderError[] = [],
): BuyCityMissionConflict | null {
  const accepted = acceptedOrders(orders, errors);
  const laid = missionsLaid(view, accepted);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  for (const mission of laid.missions ?? []) {
    if (mission.player !== view.me || mission.status !== 'active') continue;
    const target = mission.targets?.find((t) => t.city === cityId && !t.done);
    if (!target) continue;
    const text = missionText(faction, mission.chapter, mission.route);
    const missionName = text?.name ?? 'your mission';
    const cityName = view.cities.find((c) => c.id === cityId)?.name ?? 'this city';
    const begunNow = mission.since === view.turn;
    const buyable = missionTermsBuyable(text);
    const unclosedRing = !!text?.deeds.some((d) => d.startsWith('Before the rival city falls')) && !target.ringed;
    if (begunNow) {
      return {
        cityId,
        cityName,
        missionName,
        slot: { chapter: mission.chapter, route: mission.route },
        text: buyable
          ? `Buying ${cityName} on the turn “${missionName}” starts does not count — wait a turn, or “${missionName}” will drop this target or cancel.`
          : `Buying ${cityName} does not count as taking it: “${missionName}” will drop this target or cancel.`,
      };
    }
    if (!text) continue;
    if (!buyable) {
      return {
        cityId,
        cityName,
        missionName,
        slot: { chapter: mission.chapter, route: mission.route },
        text: `Buying ${cityName} does not count as taking it: “${missionName}” will drop this target or cancel.`,
      };
    }
    if (unclosedRing) {
      return {
        cityId,
        cityName,
        missionName,
        slot: { chapter: mission.chapter, route: mission.route },
        text: `Buying ${cityName} before closing the ring around it does not count: “${missionName}” will drop this target or cancel.`,
      };
    }
  }
  return null;
}

export interface InfiniteProjectStall {
  projectIndex: number;
  project: Extract<ProductionItem, { kind: 'Project' }>;
  blockedCount: number;
  nextItem: ProductionItem;
  text: string;
}

/**
 * Warn when an infinite Project sits ahead of other builds in a city's production queue:
 * infinite Projects never finish, so every build queued behind them will never start.
 * Pass `skipHead: true` when index 0 ends automatically (a mission's own project or a governor's pick).
 */
export function infiniteProjectStall(
  queue: readonly ProductionItem[],
  faction?: Faction,
  opts?: { skipHead?: boolean },
): InfiniteProjectStall | null {
  const start = opts?.skipHead ? 1 : 0;
  const idx = queue.findIndex((item, i) => i >= start && isInfiniteProject(item) && i < queue.length - 1);
  if (idx < 0) return null;
  const project = queue[idx] as Extract<ProductionItem, { kind: 'Project' }>;
  const blockedCount = queue.length - 1 - idx;
  const nextItem = queue[idx + 1]!;
  const projectName = itemName(project, faction);
  const what = blockedCount === 1 ? itemName(nextItem, faction) : `${blockedCount} queued builds`;
  return {
    projectIndex: idx,
    project,
    blockedCount,
    nextItem,
    text: `${projectName} never finishes, so ${what} behind it will not start until you stop or move the project.`,
  };
}

/**
 * City-aware stall check shared by `CityPanel` and `preReadyOrderWarnings`:
 * skips index 0 when it is the city's mission's own project (core ends it after N turns) or a governor's pick.
 */
export function cityInfiniteProjectStall(
  view: PlayerView,
  city: CityView,
  orders: readonly Order[],
  faction?: Faction,
): InfiniteProjectStall | null {
  const d = city.detail;
  if (!d) return null;
  const queue = productionQueue(orders, city.id, d.producing, d.production_queue);
  const work = missionWork(view, city.id, orders);
  const skipHead =
    isGovernorProjectHead(city, orders, queue)
    || (!!work && !!queue[0] && sameItem(queue[0], work.next));
  return infiniteProjectStall(queue, faction, { skipHead });
}

export interface MissionProjectNotice {
  projectName: string;
  replaces: boolean;
  text: string;
}

/**
 * Notice shown in `MissionPicker` when choosing a city currently running an infinite Project.
 * Skips projects that already match `nextItem` or are a governor's automatic pick (core drops those).
 */
export function missionCityProjectNotice(
  view: PlayerView,
  cityId: CityId,
  orders: readonly Order[],
  nextItem: ProductionItem | undefined,
  done: boolean,
): MissionProjectNotice | null {
  if (done) return null;
  const city = view.cities.find((c) => c.id === cityId && c.owner === view.me);
  if (!city?.detail) return null;
  const now = effectiveProduction(orders, cityId, city.detail.producing);
  if (!isInfiniteProject(now)) return null;
  if (isGovernorProjectHead(city, orders, [now])) return null;
  if (nextItem && sameItem(now, nextItem)) return null;
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const projectName = itemName(now, faction);
  if (nextItem) {
    return {
      projectName,
      replaces: true,
      text: `Running ${projectName}: starting here replaces it with ${itemName(nextItem, faction)}.`,
    };
  }
  return {
    projectName,
    replaces: false,
    text: `Running ${projectName}: stop it so ${city.name} can build for this mission.`,
  };
}

/**
 * Compute the production queue after stopping a leading infinite Project in `city`.
 * Removes the infinite Project at index 0 so the next queued item or mission build takes over.
 */
export function queueAfterStoppingProject(
  city: CityView,
  orders: readonly Order[],
): { queue: ProductionItem[]; standing: ProductionItem[] } | null {
  const d = city.detail;
  if (!d) return null;
  const queue = productionQueue(orders, city.id, d.producing, d.production_queue);
  if (!isInfiniteProject(queue[0])) return null;
  const standing: ProductionItem[] = [...(d.producing ? [d.producing] : []), ...(d.production_queue ?? [])];
  return { queue: queue.slice(1), standing };
}

/** Move a blocking infinite Project at `projectIndex` to the end of `queue` so queued builds run first. */
export function queueAfterMovingProjectToEnd(queue: readonly ProductionItem[], projectIndex: number): ProductionItem[] {
  const item = queue[projectIndex];
  if (!item) return [...queue];
  return [...queue.slice(0, projectIndex), ...queue.slice(projectIndex + 1), item];
}

export interface PreReadyWarning {
  key: string;
  kind: 'settler' | 'buy_city_mission' | 'infinite_project_queue' | 'mission_infinite_project';
  title: string;
  /** Full explanation shown on the This Turn alert card. */
  text: string;
  /** Concise non-duplicating tag shown under the matching order in PendingOrderList. */
  short: string;
  /** Index of the related order in `orders`, if any (used to annotate the row in PendingOrderList). */
  orderIndex?: number;
  unitId?: number;
  cityId?: CityId;
}

/**
 * All active pre-Ready order warnings for `This Turn` and `PendingOrderList`.
 * Never warns on refused orders (those already show their own refusal error), and deduplicates
 * per city when an infinite Project both holds up a mission and stalls queued builds.
 */
export function preReadyOrderWarnings(
  view: PlayerView,
  orders: readonly Order[] = [],
  errors: readonly OrderError[] = [],
): PreReadyWarning[] {
  if (view.finished) return [];
  const errIndices = new Set(errors.map((e) => e.index));
  const accepted = acceptedOrders(orders, errors);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const warnings: PreReadyWarning[] = [];

  // 1. Unescorted Settler capture-on-found / exposed move warnings.
  for (const risk of settlerOrderCaptureRisks(view, orders, errors)) {
    warnings.push({
      key: `settler-${risk.unit.id}`,
      kind: 'settler',
      title: risk.title,
      text: risk.text,
      short: risk.short,
      orderIndex: risk.orderIndex,
      unitId: risk.unit.id,
    });
  }

  // 2. BuyCity on a city targeted by a mission where BuyCity would miss/cancel it (#5379 / #5420).
  orders.forEach((o, i) => {
    if (errIndices.has(i) || o.type !== 'BuyCity') return;
    const conflict = buyCityMissionConflict(view, o.city, orders, errors);
    if (!conflict) return;
    warnings.push({
      key: `buy-city-mission-${o.city}`,
      kind: 'buy_city_mission',
      title: `Buying ${conflict.cityName} conflicts with “${conflict.missionName}”`,
      text: conflict.text,
      short: `Conflicts with “${conflict.missionName}”`,
      orderIndex: i,
      cityId: o.city,
    });
  });

  // 3 & 4. Infinite Project holding up a mission or stalling queued builds (deduplicated per city:
  // when a city triggers the mission warning, omit the redundant queue-stall warning).
  for (const city of view.cities) {
    if (city.owner !== view.me || !city.detail || city.detail.colony || city.occupation_lock != null || isOccupied(city)) continue;
    const d = city.detail;
    const queue = productionQueue(accepted, city.id, d.producing, d.production_queue);
    const lastProdIdx = orders.findLastIndex((o, i) => !errIndices.has(i) && isProductionOrder(o, city.id));
    const missionOrderIdx = orders.findLastIndex(
      (o, i) => !errIndices.has(i) && o.type === 'PursueMission' && o.city === city.id,
    );

    const now = queue[0] ?? null;
    let emittedMissionHold = false;
    if (infiniteProjectHoldsMission(view, city, accepted, now)) {
      const work = missionWork(view, city.id, accepted);
      const activeMission = missionAt(view, city.id, accepted);
      if (work && (lastProdIdx >= 0 || missionOrderIdx >= 0)) {
        emittedMissionHold = true;
        warnings.push({
          key: `mission-project-${city.id}`,
          kind: 'mission_infinite_project',
          title: `${city.name}: project holds up “${work.name}”`,
          text: `${itemName(now, faction)} never finishes, so “${work.name}” waits until you stop or change it.`,
          short: `Holds up “${work.name}”`,
          orderIndex: lastProdIdx >= 0 ? lastProdIdx : missionOrderIdx,
          cityId: city.id,
        });
      } else if (!work && activeMission?.view?.player === view.me && missionOrderIdx >= 0) {
        const wonderWaitsHere = activeMission.text.wonder !== undefined && !activeMission.view.deeds?.[activeMission.text.wonder]?.done;
        if (wonderWaitsHere) {
          emittedMissionHold = true;
          warnings.push({
            key: `mission-project-${city.id}`,
            kind: 'mission_infinite_project',
            title: `${city.name}: running ${itemName(now, faction)}`,
            text: `${city.name} is running ${itemName(now, faction)} while starting “${activeMission.text.name}”. Stop the project to build its wonder.`,
            short: `Running ${itemName(now, faction)}`,
            orderIndex: missionOrderIdx,
            cityId: city.id,
          });
        }
      }
    }

    if (!emittedMissionHold) {
      const stall = cityInfiniteProjectStall(view, city, accepted, faction);
      if (stall) {
        warnings.push({
          key: `project-stall-${city.id}`,
          kind: 'infinite_project_queue',
          title: `${city.name}: project stalls queue`,
          text: stall.text,
          short: 'Project stalls queued builds',
          orderIndex: lastProdIdx >= 0 ? lastProdIdx : undefined,
          cityId: city.id,
        });
      }
    }
  }

  return warnings;
}
