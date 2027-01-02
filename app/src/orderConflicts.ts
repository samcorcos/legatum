// Pre-Ready order-conflict warnings (#5402):
// - Buying a city targeted by an active or queued Take mission (drops target / cancels mission).
// - Placing an infinite Project ahead of other builds in a city queue (stalls subsequent builds).
// - Starting or running a mission in a city currently running an infinite Project.
// - Unescorted Settlers founding or moving into visible enemy capture reach (`settlerRisk.ts`).
import { isGrow, itemName } from './data';
import { isOccupied } from './limitedWars';
import { missionText } from './missions/catalog';
import { missionAt, missionWork, missionsLaid, projectHolds, type Slot } from './missions/model';
import { acceptedOrders, effectiveProduction, isProductionOrder, productionQueue } from './orders';
import { settlerOrderCaptureRisks } from './settlerRisk';
import type { CityId, CityView, Faction, Order, OrderError, PlayerView, ProductionItem } from './types';

/** A repeating city project (Gold, Science, Food, etc.) that never completes on its own. Egypt's Grow is finite when followed by another build. */
export const isInfiniteProject = (item: ProductionItem | null | undefined): item is Extract<ProductionItem, { kind: 'Project' }> =>
  item?.kind === 'Project' && !isGrow(item);

export interface BuyCityMissionConflict {
  cityId: CityId;
  cityName: string;
  missionName: string;
  slot: Slot;
  text: string;
}

/**
 * Warn when `BuyCity` targets a city named by one of your active or queued-this-turn `Take` missions:
 * core counts a purchase as `CityBought`, never as a capture, so the mission drops the target or cancels.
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
  const mission = (laid.missions ?? []).find(
    (m) => m.player === view.me && m.status === 'active' && m.targets?.some((t) => t.city === cityId && !t.done),
  );
  if (!mission) return null;
  const missionName = missionText(faction, mission.chapter, mission.route)?.name ?? 'your mission';
  const cityName = view.cities.find((c) => c.id === cityId)?.name ?? 'this city';
  return {
    cityId,
    cityName,
    missionName,
    slot: { chapter: mission.chapter, route: mission.route },
    text: `Buying ${cityName} does not count as taking it: “${missionName}” will drop this target or cancel.`,
  };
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
 */
export function infiniteProjectStall(
  queue: readonly ProductionItem[],
  faction?: Faction,
): InfiniteProjectStall | null {
  const idx = queue.findIndex((item, i) => isInfiniteProject(item) && i < queue.length - 1);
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

export interface MissionProjectNotice {
  projectName: string;
  replaces: boolean;
  text: string;
}

/**
 * Notice shown in `MissionPicker` when choosing a city currently running an infinite Project.
 * If the mission has an automatic next build, starting it replaces the project; otherwise the
 * infinite Project keeps running until the player pauses it.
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
    text: `Running ${projectName}: pause it so ${city.name} can build for this mission.`,
  };
}

/**
 * Compute the production queue after pausing a leading infinite Project in `city`.
 * Removes the infinite Project at index 0 so the next queued item or mission build takes over.
 */
export function queueAfterPausingProject(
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
  text: string;
  /** Index of the related order in `orders`, if any (used to annotate the row in PendingOrderList). */
  orderIndex?: number;
  unitId?: number;
  cityId?: CityId;
}

/**
 * All active pre-Ready order warnings for `This Turn` and `PendingOrderList`.
 * Never warns on refused orders (those already show their own refusal error).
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
      orderIndex: risk.orderIndex,
      unitId: risk.unit.id,
    });
  }

  // 2. BuyCity on a city targeted by an active or queued Take mission.
  orders.forEach((o, i) => {
    if (errIndices.has(i) || o.type !== 'BuyCity') return;
    const conflict = buyCityMissionConflict(view, o.city, orders, errors);
    if (!conflict) return;
    warnings.push({
      key: `buy-city-mission-${o.city}`,
      kind: 'buy_city_mission',
      title: `Buying ${conflict.cityName} conflicts with “${conflict.missionName}”`,
      text: conflict.text,
      orderIndex: i,
      cityId: o.city,
    });
  });

  // 3. Cities with an infinite Project ahead of queued builds (when touched by a production order or active).
  for (const city of view.cities) {
    if (city.owner !== view.me || !city.detail || city.detail.colony || city.occupation_lock != null || isOccupied(city)) continue;
    const d = city.detail;
    const queue = productionQueue(accepted, city.id, d.producing, d.production_queue);
    const lastProdIdx = orders.findLastIndex((o, i) => !errIndices.has(i) && isProductionOrder(o, city.id));
    const stall = infiniteProjectStall(queue, faction);
    if (stall) {
      warnings.push({
        key: `project-stall-${city.id}`,
        kind: 'infinite_project_queue',
        title: `${city.name}: project stalls queue`,
        text: stall.text,
        orderIndex: lastProdIdx >= 0 ? lastProdIdx : undefined,
        cityId: city.id,
      });
    }

    // 4. Infinite Project holding up an active/queued mission in this city (when ordered this turn).
    const now = queue[0] ?? null;
    if (isInfiniteProject(now) && projectHolds(view, city.id, accepted, now)) {
      const work = missionWork(view, city.id, accepted);
      const activeMission = missionAt(view, city.id, accepted);
      const missionOrderIdx = orders.findLastIndex(
        (o, i) => !errIndices.has(i) && o.type === 'PursueMission' && o.city === city.id,
      );
      if (work && (lastProdIdx >= 0 || missionOrderIdx >= 0)) {
        warnings.push({
          key: `mission-project-${city.id}`,
          kind: 'mission_infinite_project',
          title: `${city.name}: project holds up “${work.name}”`,
          text: `${itemName(now, faction)} never finishes, so “${work.name}” waits until you pause or change it.`,
          orderIndex: lastProdIdx >= 0 ? lastProdIdx : missionOrderIdx,
          cityId: city.id,
        });
      } else if (!work && activeMission?.view?.player === view.me && missionOrderIdx >= 0) {
        const wonderWaitsHere = activeMission.text.wonder !== undefined && !activeMission.view.deeds?.[activeMission.text.wonder]?.done;
        if (wonderWaitsHere) {
          warnings.push({
            key: `mission-project-${city.id}`,
            kind: 'mission_infinite_project',
            title: `${city.name}: running ${itemName(now, faction)}`,
            text: `${city.name} is running ${itemName(now, faction)} while starting “${activeMission.text.name}”. Pause the project to build its wonder.`,
            orderIndex: missionOrderIdx,
            cityId: city.id,
          });
        }
      }
    }
  }

  return warnings;
}
