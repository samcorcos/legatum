// Fog-legal capture-on-found and unescorted-move risk warnings for Settlers (#5402).
//
// Core resolves Phase 3-4 Movement before Phase 5 FoundCity (`crates/core/src/rules/mod.rs`), so an
// unescorted Settler whose tile a hostile military unit can reach this turn is captured before it
// founds the city. Reachability delegates to core (`unitsCanReach` -> `melee_threat_at`) on the
// fogged `PlayerView`, so rivers, closed borders, and terrain costs match core (`units_can_reach`
// tests each enemy alone, so neutral units on intermediate tiles are not modelled as blockers).
import { cityFireView } from './cityFire';
import { canCrossMountains } from './data';
import { isThreat } from './diplomacy';
import { distance, hexEq, tileIndex } from './hex';
import { acceptedOrders, pendingUnitOrder } from './orders';
import { planTurns, previewPath } from './path';
import { unitsCanReach } from './settlement';
import type { Hex, Order, OrderError, PlayerView, UnitView } from './types';

export interface SettlerCaptureRisk {
  unit: UnitView;
  action: 'found' | 'move';
  tile: Hex;
  threats: UnitView[];
  /** Inline warning sentence for UnitPanel and This Turn alert card. */
  text: string;
  /** Concise title for the This Turn warning card. */
  title: string;
  /** Short non-duplicating tag for the PendingOrderList row. */
  short: string;
  /** Index of the offending order in `orders`, if this risk is attached to a queued order. */
  orderIndex?: number;
}

/** Turn-1 ending hex and step count for a unit's move order (or persistent `goto`). */
function unitMoveEndStep(
  view: PlayerView,
  unit: UnitView,
  order: Extract<Order, { type: 'MoveUnit' | 'MoveUnitPath' }>,
): { hex: Hex; steps: number } {
  if (hexEq(unit.pos, order.to)) return { hex: unit.pos, steps: 0 };
  const path = order.type === 'MoveUnitPath' && order.path.length > 0
    ? order.path
    : distance(unit.pos, order.to) <= 1
      ? [order.to]
      : previewPath(view, unit.pos, order.to, [], unit.id) ?? [order.to];
  if (!path.length) return { hex: order.to, steps: 1 };
  // `planTurns` adds the road/Coast turn-start bonus itself; pass base `max_moves` so it isn't double-counted.
  const steps = planTurns(view, path, unit.pos, unit.max_moves, undefined, unit);
  const turn1 = steps.filter((s) => s.turn === 1);
  return turn1.length > 0 ? { hex: turn1.at(-1)!.hex, steps: turn1.length } : { hex: path[0]!, steps: 1 };
}

/**
 * Earliest round this turn a friendly escort or city shelters `pos`:
 * - `0`: sheltered by an own or teammate city, or a friendly military unit staying on `pos`;
 * - `k >= 1`: an own military unit ordered onto `pos` arrives in `k` steps this turn;
 * - `null`: no shelter or arriving escort this turn.
 */
export function escortArrivalRound(view: PlayerView, pos: Hex, accepted: Order[]): number | null {
  const teamOf = (owner: number) => view.players.find((p) => p.id === owner)?.team;
  const isFriendly = (owner: number) => owner === view.me || teamOf(owner) === view.team;

  if (view.cities.some((c) => isFriendly(c.owner) && hexEq(c.pos, pos))) return 0;

  let earliest: number | null = null;
  for (const u of view.units) {
    if (!u.military || u.hp <= 0 || !isFriendly(u.owner)) continue;
    const order = u.owner === view.me ? pendingUnitOrder(accepted, u.id) : undefined;
    if (hexEq(u.pos, pos)) {
      if (u.owner === view.me) {
        if ((order?.type === 'MoveUnit' || order?.type === 'MoveUnitPath') && !hexEq(order.to, pos)) continue;
        if (order?.type === 'SetAutomation' && order.automation === 'Explore') continue;
        if (!order && u.automation === 'Explore') continue;
        if (!order && u.goto && !hexEq(u.goto, pos)) continue;
      }
      return 0;
    }
    if (u.owner !== view.me || u.occupation_lock != null || u.max_moves <= 0) continue;
    const moveOrder: Extract<Order, { type: 'MoveUnit' | 'MoveUnitPath' }> | null =
      order?.type === 'MoveUnit' || order?.type === 'MoveUnitPath'
        ? order
        : !order && u.goto && !u.automation
          ? u.path?.length
            ? { type: 'MoveUnitPath', unit: u.id, to: u.goto, path: u.path }
            : { type: 'MoveUnit', unit: u.id, to: u.goto }
          : null;
    if (!moveOrder) continue;
    const end = unitMoveEndStep(view, u, moveOrder);
    if (hexEq(end.hex, pos) && (earliest === null || end.steps < earliest)) {
      earliest = end.steps;
    }
  }
  return earliest;
}

/** Whether `pos` is sheltered by a friendly city or military unit staying on or arriving at `pos` this turn. */
export function isTileEscorted(view: PlayerView, pos: Hex, accepted: Order[]): boolean {
  return escortArrivalRound(view, pos, accepted) !== null;
}

/** Visible hostile military units that core says can reach `target` this turn to capture a civilian. */
function hostilesReaching(warView: PlayerView, target: Hex): UnitView[] {
  const targetIdx = tileIndex(target, warView.width, warView.height);
  if (targetIdx < 0) return [];
  const targetTile = warView.tiles[targetIdx];
  if (!targetTile?.explored || !targetTile.terrain) return [];
  // Core `melee_threat_at` counts attacking a military defender on Mountains from below, but a lone
  // Settler in Mountains can only be captured by a unit that can enter Mountains (Swiss).
  const shelteredMountains = targetTile.terrain === 'Mountains';
  const candidates = warView.units.filter(
    (u) =>
      u.military
      && u.hp > 0
      && u.max_moves > 0
      && u.occupation_lock == null
      && isThreat(warView, u.owner)
      && (!shelteredMountains || canCrossMountains(warView, u.owner)),
  );
  if (!candidates.length) return [];
  const reaching = unitsCanReach(warView, candidates, target);
  return candidates.filter((u) => reaching.has(u.id));
}

function captureMessage(action: 'found' | 'move', count: number): string {
  const subject = count === 1 ? 'A visible enemy unit' : `${count} visible enemy units`;
  return action === 'found'
    ? `${subject} can capture this Settler before it founds the city — escort it or move back.`
    : `${subject} can capture this Settler at its destination this turn — escort it or move back.`;
}

function settlerRiskAt(
  view: PlayerView,
  settler: UnitView,
  action: 'found' | 'move',
  target: Hex,
  settlerArrivalSteps: number,
  orders: readonly Order[],
  errors: readonly OrderError[],
): SettlerCaptureRisk | null {
  const accepted = acceptedOrders(orders, errors);
  const warView = cityFireView(view, accepted);
  const escortRound = escortArrivalRound(warView, target, accepted);
  if (escortRound === 0) return null;
  const threats = hostilesReaching(warView, target);
  if (!threats.length) return null;

  if (escortRound !== null) {
    // Escort arrives this turn: safe if it arrives with/before the Settler (or in round 1 for a stationary Settler),
    // or if no reaching enemy is strictly closer than the escort.
    const safeRound = action === 'found' ? 1 : settlerArrivalSteps;
    if (escortRound <= safeRound) return null;
    const fasterThreats = threats.filter((e) => distance(e.pos, target) < escortRound);
    if (!fasterThreats.length) return null;
    return {
      unit: settler,
      action,
      tile: target,
      threats: fasterThreats,
      title: 'Enemy may reach Settler before escort',
      short: 'Enemy closer than arriving escort',
      text: 'A closer enemy unit can capture this Settler before your escort arrives — move back or escort from beside it.',
    };
  }

  return {
    unit: settler,
    action,
    tile: target,
    threats,
    title: action === 'found' ? 'Settler can be captured before founding' : 'Settler moves into enemy reach',
    short: action === 'found' ? 'Enemy in capture reach' : 'Moves into enemy capture reach',
    text: captureMessage(action, threats.length),
  };
}

/** Risk warning if `settler` tries to found a city where it stands this turn. */
export function settlerFoundCaptureRisk(
  view: PlayerView,
  settler: UnitView,
  orders: readonly Order[] = [],
  errors: readonly OrderError[] = [],
): SettlerCaptureRisk | null {
  if (settler.owner !== view.me || settler.kind !== 'Settler' || settler.hp <= 0) return null;
  return settlerRiskAt(view, settler, 'found', settler.pos, 0, orders, errors);
}

/** Where `settler` ends this turn (turn 1) along a queued move order. */
export function settlerMoveEndHex(
  view: PlayerView,
  settler: UnitView,
  order: Extract<Order, { type: 'MoveUnit' | 'MoveUnitPath' }>,
): Hex {
  return unitMoveEndStep(view, settler, order).hex;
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
  const { hex, steps } = unitMoveEndStep(view, settler, order);
  return settlerRiskAt(view, settler, 'move', hex, steps, orders, errors);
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
