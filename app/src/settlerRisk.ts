// Fog-legal capture-on-found and unescorted-move risk warnings for Settlers (#5402).
//
// Core resolves Phase 3-4 Movement before Phase 5 FoundCity (`crates/core/src/rules/mod.rs`), so an
// unescorted Settler whose tile a hostile military unit can reach this turn is captured before it
// founds the city. Only visible enemies in `PlayerView` are read (fog is never peeked).
import { cityFireView } from './cityFire';
import {
  COAST_MOVES,
  canCrossMountains,
  canEmbarkCoast,
  isWaterTerrain,
  tileMoveCost,
  unitTileMoveCost,
} from './data';
import { isThreat } from './diplomacy';
import { distance, hexEq, neighbors, tileIndex } from './hex';
import { acceptedOrders, pendingUnitOrder } from './orders';
import { comingTurnMoves, ignoresRoughTerrain, planTurns, previewPath, roadMoves } from './path';
import type { Hex, Order, OrderError, PlayerView, UnitView } from './types';

export interface SettlerCaptureRisk {
  unit: UnitView;
  action: 'found' | 'move';
  tile: Hex;
  threats: UnitView[];
  /** Inline warning sentence for UnitPanel and PendingOrderList. */
  text: string;
  /** Concise title for the This Turn warning card. */
  title: string;
  /** Index of the offending order in `orders`, if this risk is attached to a queued order. */
  orderIndex?: number;
}

/** Whether a friendly military unit stays on `pos` this turn (or an own city shelters `pos`). */
export function isTileEscorted(view: PlayerView, pos: Hex, accepted: Order[]): boolean {
  if (view.cities.some((c) => c.owner === view.me && hexEq(c.pos, pos))) return true;
  const teamOf = (owner: number) => view.players.find((p) => p.id === owner)?.team;
  return view.units.some((u) => {
    if (!u.military || u.hp <= 0 || !hexEq(u.pos, pos)) return false;
    if (u.owner !== view.me && teamOf(u.owner) !== view.team) return false;
    if (u.owner === view.me) {
      const order = pendingUnitOrder(accepted, u.id);
      if (order?.type === 'MoveUnit' || order?.type === 'MoveUnitPath') {
        if (!hexEq(order.to, pos)) return false;
      }
      if (order?.type === 'SetAutomation' && order.automation === 'Explore') return false;
      if (!order && u.automation === 'Explore') return false;
      if (!order && u.goto && !hexEq(u.goto, pos)) return false;
    }
    return true;
  });
}

function enemyStepCost(
  view: PlayerView,
  enemy: UnitView,
  to: Hex,
  canEmbark: boolean,
  canOcean: boolean,
  ignoresRough: boolean,
): number | null {
  const idx = tileIndex(to, view.width, view.height);
  if (idx < 0) return null;
  const tile = view.tiles[idx];
  if (!tile?.explored || !tile.terrain) return null;
  if (tile.terrain === 'Ocean') return canOcean ? 1 : null;
  if (tile.terrain === 'Coast') return canEmbark ? 1 : null;
  if (tile.terrain === 'Mountains') {
    return canCrossMountains(view, enemy.owner) ? tileMoveCost('Hills', tile.road) : null;
  }
  if (ignoresRough && (tile.terrain === 'Hills' || tile.terrain === 'Forest')) return 1;
  return unitTileMoveCost(view, tile.terrain, tile.road, enemy.owner);
}

/**
 * Whether visible enemy military unit `enemy` can step onto `target` this turn, using only explored
 * tiles and public movement rules (never peeking fog or hidden enemy research).
 */
function canEnemyReachThisTurn(
  view: PlayerView,
  enemy: UnitView,
  target: Hex,
  visiblyEmbarked: ReadonlySet<number>,
  visiblyOceanGoing: ReadonlySet<number>,
): boolean {
  if (hexEq(enemy.pos, target)) return true;
  const startIdx = tileIndex(enemy.pos, view.width, view.height);
  const targetIdx = tileIndex(target, view.width, view.height);
  if (startIdx < 0 || targetIdx < 0) return false;
  const targetTile = view.tiles[targetIdx];
  if (!targetTile?.explored || !targetTile.terrain) return false;
  // A lone Settler in Mountains can only be captured by a unit that can enter Mountains (Swiss).
  if (targetTile.terrain === 'Mountains' && !canCrossMountains(view, enemy.owner)) return false;

  const startTile = view.tiles[startIdx];
  const onWater = isWaterTerrain(startTile?.terrain);
  const bonus = onWater ? COAST_MOVES : (startTile?.road ?? 0) > 0 ? roadMoves(view, enemy.owner) : 0;
  const maxMoves = enemy.max_moves + bonus;
  if (maxMoves <= 0 || distance(enemy.pos, target) > maxMoves) return false;

  const canEmbark = canEmbarkCoast(view, enemy.owner) || visiblyEmbarked.has(enemy.owner);
  const canOcean = visiblyOceanGoing.has(enemy.owner);
  const ignoresRough = ignoresRoughTerrain(view, enemy);

  // Dijkstra over `movesSpent` respecting core's `can_step` rule:
  // at full moves (movesSpent === 0), any passable 1-step succeeds (spending up to maxMoves);
  // otherwise remaining moves must be >= step cost.
  const best = new Map<number, number>([[startIdx, 0]]);
  const queue: { hex: Hex; spent: number }[] = [{ hex: enemy.pos, spent: 0 }];
  while (queue.length > 0) {
    let minIdx = 0;
    for (let i = 1; i < queue.length; i++) {
      if (queue[i]!.spent < queue[minIdx]!.spent) minIdx = i;
    }
    const cur = queue.splice(minIdx, 1)[0]!;
    const curIdx = tileIndex(cur.hex, view.width, view.height);
    if (cur.spent > (best.get(curIdx) ?? Infinity)) continue;
    const remaining = maxMoves - cur.spent;
    if (remaining <= 0) continue;

    for (const next of neighbors(cur.hex)) {
      const nextIdx = tileIndex(next, view.width, view.height);
      if (nextIdx < 0) continue;
      // Enemy cannot march straight through our own city as an intermediate tile.
      if (nextIdx !== targetIdx && view.cities.some((c) => c.owner === view.me && hexEq(c.pos, next))) continue;
      const cost = enemyStepCost(view, enemy, next, canEmbark, canOcean, ignoresRough);
      if (cost === null) continue;
      if (cur.spent > 0 && remaining < cost) continue;
      const nextSpent = cur.spent === 0 ? Math.min(maxMoves, cost) : cur.spent + cost;
      if (nextIdx === targetIdx) return true;
      if (nextSpent < maxMoves && nextSpent < (best.get(nextIdx) ?? Infinity)) {
        best.set(nextIdx, nextSpent);
        queue.push({ hex: next, spent: nextSpent });
      }
    }
  }
  return false;
}

/** Visible hostile military units that can reach `target` this turn (empty if `target` is escorted). */
export function hostilesReachingUnescorted(
  view: PlayerView,
  target: Hex,
  orders: readonly Order[] = [],
  errors: readonly OrderError[] = [],
): UnitView[] {
  const accepted = acceptedOrders(orders, errors);
  const warView = cityFireView(view, accepted);
  if (isTileEscorted(warView, target, accepted)) return [];
  const hostiles = warView.units.filter(
    (u) => u.military && u.hp > 0 && u.max_moves > 0 && u.occupation_lock == null && isThreat(warView, u.owner),
  );
  if (!hostiles.length) return [];
  const visiblyEmbarked = new Set(
    warView.units
      .filter((u) => isWaterTerrain(warView.tiles[tileIndex(u.pos, warView.width, warView.height)]?.terrain))
      .map((u) => u.owner),
  );
  const visiblyOceanGoing = new Set(
    warView.units
      .filter((u) => warView.tiles[tileIndex(u.pos, warView.width, warView.height)]?.terrain === 'Ocean')
      .map((u) => u.owner),
  );
  return hostiles.filter((e) => canEnemyReachThisTurn(warView, e, target, visiblyEmbarked, visiblyOceanGoing));
}

function captureMessage(action: 'found' | 'move', count: number): string {
  const subject = count === 1 ? 'A visible enemy unit' : `${count} visible enemy units`;
  return action === 'found'
    ? `${subject} can capture this Settler before it founds the city — escort it or move back.`
    : `${subject} can capture this Settler at its destination this turn — escort it or move back.`;
}

/** Risk warning if `settler` tries to found a city where it stands this turn. */
export function settlerFoundCaptureRisk(
  view: PlayerView,
  settler: UnitView,
  orders: readonly Order[] = [],
  errors: readonly OrderError[] = [],
): SettlerCaptureRisk | null {
  if (settler.owner !== view.me || settler.kind !== 'Settler' || settler.hp <= 0) return null;
  const threats = hostilesReachingUnescorted(view, settler.pos, orders, errors);
  if (!threats.length) return null;
  return {
    unit: settler,
    action: 'found',
    tile: settler.pos,
    threats,
    title: 'Settler can be captured before founding',
    text: captureMessage('found', threats.length),
  };
}

/** Where `settler` ends this turn (turn 1) along a queued move order. */
export function settlerMoveEndHex(
  view: PlayerView,
  settler: UnitView,
  order: Extract<Order, { type: 'MoveUnit' | 'MoveUnitPath' }>,
): Hex {
  if (hexEq(settler.pos, order.to)) return settler.pos;
  const moves = comingTurnMoves(view, settler);
  const path = order.type === 'MoveUnitPath' && order.path.length > 0
    ? order.path
    : distance(settler.pos, order.to) <= 1
      ? [order.to]
      : previewPath(view, settler.pos, order.to, [], settler.id) ?? [order.to];
  if (!path.length) return order.to;
  const steps = planTurns(view, path, settler.pos, moves, undefined, settler);
  const turn1 = steps.filter((s) => s.turn === 1);
  return turn1.at(-1)?.hex ?? path[0]!;
}

/** Risk warning if `settler`'s queued move order ends this turn on an exposed, unescorted tile. */
export function settlerMoveCaptureRisk(
  view: PlayerView,
  settler: UnitView,
  order: Extract<Order, { type: 'MoveUnit' | 'MoveUnitPath' }>,
  orders: readonly Order[] = [],
  errors: readonly OrderError[] = [],
): SettlerCaptureRisk | null {
  if (settler.owner !== view.me || settler.kind !== 'Settler' || settler.hp <= 0) return null;
  const endHex = settlerMoveEndHex(view, settler, order);
  const threats = hostilesReachingUnescorted(view, endHex, orders, errors);
  if (!threats.length) return null;
  return {
    unit: settler,
    action: 'move',
    tile: endHex,
    threats,
    title: 'Settler moves into enemy reach',
    text: captureMessage('move', threats.length),
  };
}

/** All active Settler capture warnings on queued FoundCity / Move orders this turn. */
export function settlerOrderCaptureRisks(
  view: PlayerView,
  orders: readonly Order[] = [],
  errors: readonly OrderError[] = [],
): SettlerCaptureRisk[] {
  const errIndices = new Set(errors.map((e) => e.index));
  const results: SettlerCaptureRisk[] = [];
  // Keep only the latest accepted unit action per Settler.
  const latestByUnit = new Map<number, { index: number; order: Order }>();
  orders.forEach((order, index) => {
    if (errIndices.has(index)) return;
    if (order.type === 'FoundCity' || order.type === 'MoveUnit' || order.type === 'MoveUnitPath') {
      latestByUnit.set(order.unit, { index, order });
    }
  });
  for (const [unitId, { index, order }] of latestByUnit) {
    const unit = view.units.find((u) => u.id === unitId && u.owner === view.me && u.kind === 'Settler' && u.hp > 0);
    if (!unit) continue;
    const risk = order.type === 'FoundCity'
      ? settlerFoundCaptureRisk(view, unit, orders, errors)
      : order.type === 'MoveUnit' || order.type === 'MoveUnitPath'
        ? settlerMoveCaptureRisk(view, unit, order, orders, errors)
        : null;
    if (risk) results.push({ ...risk, orderIndex: index });
  }
  return results;
}
