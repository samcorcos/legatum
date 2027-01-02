// The battle forecast for the selected unit at a target tile, with its cards: the forecast, a city assault's pooled fight, a combined field-unit forecast, and a mounted archer's shot beside its charge.
import { coarsePointer } from '../ui/useCoarsePointer';
import { useMemo, useRef } from 'react';
import type {
  AlongsideAttack,
  AssaultMovement,
  BattleForecast,
  CityAssaultForecast,
  PendingPromotion,
  CombinedAttackInput,
  CombinedUnitForecast,
  Hex,
  Order,
  PlayerView,
  UnitView,
} from '../types';
import type { GameClient } from '../client';
import { afterOrderedHits } from '../bombard';
import { distance, hexEq } from '../hex';
import { attacksInMelee } from '../data';
import { enemyAt, rangedEnemyAt } from '../commands';
import { shotBlockReason } from '../los';
import { blockedAttackCrossing, planTurns, previewPath, previewRoute, type RouteRisk } from '../path';
import { atWar, automaticExit, borderSteps, queuedWarTeams, withQueuedWars } from '../diplomacy';
import { setUnitOrder, UNIT_ACTIONS } from '../orders';
import { turnMaxMoves } from '../movePreview';

export interface BattlePreview {
  /** Why a ranged shot at the target is blocked (line of sight), in ranged mode. */
  blockedShot: string | null;
  forecast: BattleForecast | null;
  assault: CityAssaultForecast | null;
  /** Field combat with multiple sources or city fire on the selected melee attacker. */
  combined: CombinedUnitForecast | null;
  /** A mounted archer out of ranged mode: why the shot is not on offer beside its charge. */
  shotWhy: string | null;
  shotForecast: BattleForecast | null;
  /** Other arriving melee units while the city forecast is pending. */
  partners: number;
  /** The view with this turn's queued surprise wars in force (#2099): the cards read hostility from it. */
  attackView: PlayerView | null;
}

/** Accepted orders, plus the viewer's standing military routes that still run this turn. */
export function forecastOrders(view: PlayerView, orders: readonly Order[], errors: readonly { index: number }[] = []): Order[] {
  const refused = new Set(errors.map((e) => e.index));
  const replaced = new Set<number>();
  const plan = orders.filter((o, i) => {
    // Core clears the route before resolving a shot, even if the shot fails (rules/units.rs).
    if ('unit' in o && UNIT_ACTIONS.has(o.type) && (!refused.has(i) || o.type === 'RangedAttack')) replaced.add(o.unit);
    return !refused.has(i);
  });
  for (const u of view.units) {
    if (u.owner !== view.me || !u.military || !u.goto || replaced.has(u.id)) continue;
    plan.push(u.path?.length
      ? { type: 'MoveUnitPath', unit: u.id, to: u.goto, path: u.path, stop_on_block: u.path_stop_on_block }
      : { type: 'MoveUnit', unit: u.id, to: u.goto });
  }
  return plan;
}

/** A charge counts in the whole fight only if it reaches the target on the coming turn:
 * next to it with movement, or on its route (the stored waypoints of a confirmed path, else the
 * planned way there) with every step inside the coming turn's full moves (plus road/Coast bonus
 * and any queued movement-perk promotion). `unit.moves_left` in `PlayerView` is what remained
 * after last turn's resolution (`reset_turn` refreshes it at the start of the coming turn). */
export function reachesThisTurn(view: PlayerView, unitId: number, target: Hex, orders: readonly Order[]): boolean {
  return chargeRoute(view, unitId, target, orders)?.arrives ?? false;
}

// Movement holds the tile of a friend fighting a field unit, even if the rear
// could go around. An idle friend can force a detour instead.
function chargingFriend(view: PlayerView, orders: readonly Order[], unit: number): boolean {
  return orders.some((o) => (o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && o.unit === unit
    && view.units.some((u) => u.military && hexEq(u.pos, o.to) && atWar(view, u.owner))
    && !view.cities.some((c) => c.hp > 0 && hexEq(c.pos, o.to) && atWar(view, c.owner)));
}

function chargeRoute(view: PlayerView, unitId: number, target: Hex, orders: readonly Order[]) {
  const raw = view.units.find((v) => v.id === unitId);
  if (!raw) return null;
  const maxMoves = turnMaxMoves(raw, orders);
  if (maxMoves <= 0) return null;
  const order = orders.find((o) => (o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && o.unit === unitId && hexEq(o.to, target));
  if (distance(raw.pos, target) === 1 && order?.type !== 'MoveUnitPath') return { path: [target], arrives: true };
  let path = order?.type === 'MoveUnitPath' ? order.path : previewPath(view, raw.pos, target, [...orders], raw.id);
  if (!path || path.length === 0) return null;
  const mover = { ...raw, max_moves: maxMoves };
  let crossable: ((h: Hex) => boolean) | undefined;
  if (order?.type === 'MoveUnitPath') {
    const departing = departingFriendlyUnits(view, orders);
    const stationaryFriend = (h: Hex) => view.units.find((u) => u.id !== unitId && u.military && u.hp > 0 && hexEq(u.pos, h)
      && !departing.includes(u.id) && (u.owner === view.me || view.players.some((p) => p.id === u.owner && p.team === view.team)));
    crossable = (h) => !!stationaryFriend(h);
    // A lower-id unit can claim the first step after this route was queued. Only a
    // persistent reservation blocks it. A friend passing through can clear the tile.
    const claimed = (risk: RouteRisk | null, first: Hex) => risk?.persistent && !risk.detour && hexEq(risk.hex, first);
    const risk = path.length > 1 ? previewRoute(view, raw.pos, target, [...orders], unitId, { exact: path }).risk : null;
    const crossing = blockedAttackCrossing(view, path, mover, crossable);
    const reserved = claimed(risk, path[0]);
    // Keep confirmed steps until the first blocked crossing or closed border.
    const allowed = borderSteps(view, raw.kind, raw.pos);
    const blocked = reserved ? 0 : path.findIndex((h, i, steps) =>
      hexEq(h, crossing) || !allowed(i ? steps[i - 1] : raw.pos, h));
    // A charge holds the first tile even if the mover could hop over an idle friend.
    const friend = stationaryFriend(path[0]);
    if (friend && !reserved && allowed(raw.pos, path[0]) && chargingFriend(view, orders, friend.id)) return null;
    if (blocked >= 0) {
      if (order.stop_on_block) return null;
      const prefix = path.slice(0, blocked);
      const replan = setUnitOrder([...orders], { type: 'MoveUnit', unit: unitId, to: target });
      const alternate = previewRoute(view, prefix.at(-1) ?? raw.pos, target, replan, unitId);
      if (!alternate.path?.length || (!prefix.length && claimed(alternate.risk, alternate.path[0]))) return null;
      path = [...prefix, ...alternate.path];
      if (blockedAttackCrossing(view, path, mover, crossable)) return null;
    }
  }
  const arrives = planTurns(view, path, raw.pos, maxMoves, crossable, mover).every((step) => step.turn === 1);
  return { path, arrives };
}

function arrivingCharges(view: PlayerView, target: Hex, projected: readonly Order[]) {
  // Movement declares first steps in unit order. A later charge must reserve around
  // the earlier unit's actual detour, even when both orders only name a destination.
  const routes = new Map<number, Hex[]>();
  const plan = [...projected];
  const charges = plan.filter((o): o is Extract<Order, { type: 'MoveUnit' | 'MoveUnitPath' }> =>
    (o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && hexEq(o.to, target));
  for (const o of charges.sort((a, b) => a.unit - b.unit)) {
    const route = chargeRoute(view, o.unit, target, plan);
    if (!route) continue;
    const { path, arrives } = route;
    if (arrives) routes.set(o.unit, path);
    // Even a late unit reserves its first step.
    if (path.length > 1) plan[plan.indexOf(o)] = { ...o, type: 'MoveUnitPath', path };
  }
  return routes;
}

/** Collect all of the viewer's queued legal attacks targeting `target` this turn, plus an optional hovered candidate. */
export function combinedAttacksAt(
  view: PlayerView,
  target: Hex,
  orders: readonly Order[],
  hovered?: CombinedAttackInput | null,
): CombinedAttackInput[] {
  const out: CombinedAttackInput[] = [];
  const { queued, projected } = hovered ? attackPlan(orders, hovered.unit, target, hovered.kind !== 'Melee')
    : { queued: false, projected: orders };
  const queuedOrder = hovered?.kind === 'Melee'
    ? orders.find((o): o is Extract<Order, { type: 'MoveUnitPath' }> => o.type === 'MoveUnitPath' && o.unit === hovered.unit && hexEq(o.to, target))
    : undefined;
  const routes = arrivingCharges(view, target, projected);
  for (const o of orders) {
    if (o.type === 'AirStrike' && hexEq(o.target, target)) {
      out.push({ unit: o.plane, kind: 'Air' });
    } else if (o.type === 'RangedAttack' && hexEq(o.target, target)) {
      out.push({ unit: o.unit, kind: 'Ranged' });
    } else if ((o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && hexEq(o.to, target) && o.unit !== hovered?.unit) {
      const path = routes.get(o.unit);
      if (path) out.push({ unit: o.unit, kind: 'Melee', path, ...(o.type === 'MoveUnitPath' && o.stop_on_block ? { stop_on_block: true } : {}) });
    }
  }
  if (hovered?.kind === 'Melee' && !hovered.path?.length) {
    // Preview the same approach the click will queue, including a detour around a friend.
    const path = routes.get(hovered.unit);
    if (path) {
      const stop = queuedOrder?.stop_on_block ? { stop_on_block: true } : {};
      out.push(queued || path.length > 1 ? { ...hovered, path, ...stop } : hovered);
    }
  } else if (hovered) {
    out.push(hovered);
  }
  return out;
}

/** Attacks on a city this turn, pooled with `unitId`'s in core's city assault: shots, air strikes (#2106) and charges that arrive this turn. */
export function assaultAlongside(view: PlayerView, unitId: number, target: Hex, orders: readonly Order[], failed: readonly { index: number }[] = [], ranged = false): AlongsideAttack[] {
  return cityPlan(view, unitId, target, forecastOrders(view, orders, failed), ranged).alongside;
}

/** The same beside an aircraft's strike, with the routes that tell core which charges reach the city, and when (#5091). */
export function strikePlan(view: PlayerView, plane: number, target: Hex, orders: readonly Order[], failed: readonly { index: number }[] = []) {
  return cityPlan(view, plane, target, forecastOrders(view, orders, failed), true);
}

// Preserve a confirmed approach to this target. A new attack replaces a march elsewhere.
function attackPlan(plan: readonly Order[], unit: number, target: Hex, ranged: boolean) {
  const queued = !ranged && plan.some((o) => o.type === 'MoveUnitPath' && o.unit === unit && hexEq(o.to, target));
  const projected = queued ? plan : setUnitOrder([...plan], ranged
    ? { type: 'RangedAttack', unit, target } : { type: 'MoveUnit', unit, to: target });
  return { queued, projected };
}

function cityPlan(view: PlayerView, unitId: number, target: Hex, plan: readonly Order[], ranged = false) {
  const { projected } = attackPlan(plan, unitId, target, ranged);
  const arrivals = arrivingCharges(view, target, projected);
  const routes: AssaultMovement['routes'] = [];
  // Core assumes immediate contact if the selected charge has no route entry.
  // An empty path tells it to count only the other attackers this turn.
  if (!ranged) routes.push({ unit: unitId, path: arrivals.get(unitId) ?? [] });
  const alongside = plan.flatMap((o): AlongsideAttack[] => {
    // A Bomber's strike on the city lands in the same ranged stage as a shot.
    if (o.type === 'AirStrike') return hexEq(o.target, target) ? [{ unit: o.plane, mode: 'Ranged' }] : [];
    // Keep the selected shot's queue position. Core counts it only once.
    if (o.type === 'RangedAttack') return hexEq(o.target, target) ? [{ unit: o.unit, mode: 'Ranged' }] : [];
    if ((o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && o.unit !== unitId && hexEq(o.to, target)) {
      const path = arrivals.get(o.unit);
      if (path) {
        routes.push({ unit: o.unit, path });
        return [{ unit: o.unit, mode: 'Melee' }];
      }
    }
    return [];
  });
  const movement = { routes, departing: departingFriendlyUnits(view, projected) };
  return { alongside, movement };
}

/** Friendly military units leaving their tile before contact, optionally including automatic withdrawals. */
export function departingFriendlyUnits(view: PlayerView, orders: readonly Order[], includeAutoExits = true): number[] {
  const isHostileAt = (h: Hex) =>
    view.units.some((v) => hexEq(v.pos, h) && v.military && v.hp > 0 && atWar(view, v.owner))
    || view.cities.some((c) => hexEq(c.pos, h) && atWar(view, c.owner));
  const out: number[] = [];
  for (const o of orders) {
    if (o.type !== 'MoveUnit' && o.type !== 'MoveUnitPath') continue;
    const u = view.units.find((v) => v.id === o.unit && v.owner === view.me && v.military && v.max_moves > 0);
    if (!u || hexEq(o.to, u.pos)) continue;
    if (o.type === 'MoveUnitPath' && o.path.length === 0) continue;
    const firstStep = o.type === 'MoveUnitPath' ? o.path[0] : (distance(u.pos, o.to) === 1 ? o.to : null);
    // An adjacent attack on a visible hostile military unit or city fights in place rather than
    // vacating `u.pos` before round-1 movement.
    if (firstStep && isHostileAt(firstStep)) continue;
    if (distance(u.pos, o.to) === 1 && view.cities.some((c) => hexEq(c.pos, o.to) && atWar(view, c.owner))) continue;
    out.push(u.id);
  }
  if (!includeAutoExits) return out;
  // An automatic exit clears the starting tile just like an ordered march.
  // It has no attack target. A queued order or a continuing route takes priority.
  for (const u of view.units) {
    if (!u.military || !automaticExit(view, u)) continue;
    if (!orders.some((o) => 'unit' in o && o.unit === u.id && UNIT_ACTIONS.has(o.type))) out.push(u.id);
  }
  return out;
}

/** Friendly military units ordered to stay put through movement without automatic closed-land exits (queued DisbandUnit). */
export function stayingFriendlyUnits(view: PlayerView, orders: readonly Order[]): number[] {
  const out: number[] = [];
  for (const o of orders) {
    if (o.type !== 'DisbandUnit') continue;
    const u = view.units.find((v) => v.id === o.unit && v.owner === view.me && v.military);
    if (u) out.push(u.id);
  }
  return out;
}

/** A confirmed path can still warn about a blocked tile after the combat forecast reroutes the attack. */
export function battleRouteRisk(
  risk: RouteRisk | null, unit: number, combined: CombinedUnitForecast | null, assault: CityAssaultForecast | null,
) {
  if (!risk || risk.detour || (!risk.stays && !risk.persistent)) return risk;
  const hits = (id: number) => combined?.attacks.some((a) => a.unit === id && a.attack_kind === 'Melee' && a.damage_to_defender > 0)
    || assault?.shares?.some((s) => s.unit === id && !s.air && !s.ranged && (s.walls > 0 || s.city_hp > 0 || (s.defenders ?? 0) > 0));
  if (!hits(unit) || !hits(risk.unit.id)) return risk;
  // A reserved tile stays occupied. A friend who stepped aside no longer blocks the route.
  return risk.persistent ? { ...risk, detour: true } : null;
}

/** Enemy fire on an attacker affects its duel but never counts as an attack on the defender. */
export function multipleSources(result: CombinedUnitForecast): boolean {
  return result.attacks.length + (result.city_fire?.length ?? 0) >= 2;
}

export function useBattlePreview(
  client: Pick<GameClient, 'forecast' | 'assault' | 'combinedForecast'> | null | undefined,
  view: PlayerView | null,
  ownSel: UnitView | null,
  target: Hex | null | undefined,
  mode: string,
  orders: readonly Order[] | undefined,
  forecastTick: number,
  /** The engine's refusals for this queue (`errors[seat]`, by order index): a refused order is not pooled. */
  orderErrors?: readonly { index: number }[],
): BattlePreview {
  // A War declared this turn opens before the attacks resolve (a surprise war), so its target is an enemy now (#2099).
  const plan = useMemo(() => view ? forecastOrders(view, orders ?? [], orderErrors) : [], [view, orders, orderErrors]);
  const wars = useMemo(() => (view ? queuedWarTeams(view, plan) : []), [view, plan]);
  const warKey = wars.join(',');
  const rawView = view;
  view = useMemo(() => (rawView ? withQueuedWars(rawView, wars) : null), [rawView, warKey]); // eslint-disable-line react-hooks/exhaustive-deps
  // Monotonic queue revision for online guest combined-forecast staleness checks.
  const queueRevRef = useRef(0);
  const lastOrdersRef = useRef<readonly Order[] | undefined>(orders);
  if (lastOrdersRef.current !== orders) {
    lastOrdersRef.current = orders;
    queueRevRef.current += 1;
  }
  const queueRev = queueRevRef.current;

  const pendingPromotions = useMemo(
    () => plan.flatMap((o) => (o.type === 'PromoteUnit' ? [{ unit: o.unit, perk: o.perk }] : [])),
    [plan],
  );
  // The engine's projections, passed only when there is something to project.
  const extra = (): [PendingPromotion[]?, number[]?] => wars.length > 0
    ? [pendingPromotions.length > 0 ? pendingPromotions : undefined, wars]
    : pendingPromotions.length > 0 ? [pendingPromotions] : [];

  const blockedShot = mode === 'ranged' && ownSel && view && target
    && distance(ownSel.pos, target) <= ownSel.range
    ? shotBlockReason(view, ownSel.pos, target, ownSel.kind) : null;
  // Your other shots and strikes on an empty fallen city come off what this hit can kill (#4380).
  const planned = (f: BattleForecast | null) => (f?.bombard && view && ownSel && target
    ? afterOrderedHits(f, view, plan, ownSel.id, target) : f);
  const forecastAlone: BattleForecast | null = useMemo(() => {
    if (!client || !view || !ownSel || !ownSel.military || !target) return null;
    if (!enemyAt(view, target) && !(mode === 'ranged' && rangedEnemyAt(view, target))) return null;
    if (mode === 'ranged' && (distance(ownSel.pos, target) > ownSel.range || blockedShot)) return null;
    try {
      const m = mode === 'ranged' ? 'Ranged' : 'Melee';
      return client.forecast(view.me, ownSel.id, target, m, ...extra());
    } catch {
      return null;
    }
  }, [client, view, ownSel, target, mode, pendingPromotions, forecastTick, blockedShot, warKey]); // eslint-disable-line react-hooks/exhaustive-deps

  const forecast = useMemo(() => planned(forecastAlone), [forecastAlone, plan]); // eslint-disable-line react-hooks/exhaustive-deps

  const city = useMemo(() => view && ownSel && forecast && target
    && view.cities.some((c) => hexEq(c.pos, target) && atWar(view, c.owner))
    ? cityPlan(view, ownSel.id, target, plan, forecast.ranged) : null, [view, ownSel, forecast, target, plan]);
  const assault: CityAssaultForecast | null = useMemo(() => {
    if (!client?.assault || !view || !ownSel || !forecast || !target || !city) return null;
    try {
      const m = forecast.ranged ? 'Ranged' : 'Melee';
      return client.assault(view.me, ownSel.id, target, m, city.alongside, pendingPromotions, wars, city.movement);
    } catch {
      return null;
    }
  }, [client, view, ownSel, forecast, target, city, pendingPromotions, forecastTick, warKey]); // eslint-disable-line react-hooks/exhaustive-deps

  // Wave-based combined forecast against a visible hostile field unit (works both with and without a selected unit).
  const combined: CombinedUnitForecast | null = useMemo(() => {
    if (!client?.combinedForecast || !view || !target) return null;
    // Cities keep `assault`.
    if (view.cities.some((c) => hexEq(c.pos, target) && atWar(view, c.owner))) return null;
    const def = view.units.find((u) => hexEq(u.pos, target) && u.military && u.hp > 0 && atWar(view, u.owner));
    if (!def) return null;
    const hovered: CombinedAttackInput | null = ownSel && forecast
      ? { unit: ownSel.id, kind: forecast.ranged ? 'Ranged' : 'Melee' }
      : null;
    const attacks = combinedAttacksAt(view, target, plan, hovered);
    if (attacks.length === 0) return null;
    // The hovered attack replaces this unit's march. Core models idle automatic exits itself,
    // so only pass units with an accepted move order in `departing` and queued disbands in `staying`.
    const departing = departingFriendlyUnits(view, plan, false).filter((id) => id !== hovered?.unit);
    const staying = stayingFriendlyUnits(view, plan).filter((id) => id !== hovered?.unit);
    try {
      const res = staying.length > 0
        ? client.combinedForecast(
          view.me, target, attacks, queueRev, departing,
          pendingPromotions.length > 0 ? pendingPromotions : undefined,
          wars.length > 0 ? wars : undefined,
          staying,
        )
        : client.combinedForecast(view.me, target, attacks, queueRev, departing, ...extra());
      if (!res) return null;
      if (multipleSources(res)) return res;
      const row = res.attacks[0];
      return hovered?.kind === 'Melee' && row?.unit === hovered.unit && row.attack_kind === 'Melee'
        && (row.damage_before_contact ?? 0) > 0 ? res : null;
    } catch {
      return null;
    }
  }, [client, view, ownSel, forecast, target, plan, pendingPromotions, forecastTick, queueRev, warKey]); // eslint-disable-line react-hooks/exhaustive-deps

  // A Keshig (a mounted archer) shoots or charges. Out of ranged mode, a target it could do both to shows both
  // forecasts on one card; when the shot is not on offer the card says why, next to the charge.
  const bow = !!ownSel && ownSel.military && ownSel.ranged > 0 && attacksInMelee(ownSel.kind);
  const shotWhy: string | null = (() => {
    if (!bow || mode === 'ranged' || !ownSel || !view || !target || !forecast || forecast.ranged) return null;
    if (distance(ownSel.pos, target) > ownSel.range) {
      return `No shot from here: this unit shoots ${ownSel.range === 1 ? 'only at a target next to it' : `up to ${ownSel.range} tiles`}, and the target is ${distance(ownSel.pos, target)} tiles away. Right-click to charge it.`;
    }
    if (!rangedEnemyAt(view, target)) return coarsePointer() ? 'A shot hits only military units and cities. Cancel the shot and tap it to ride onto it.' : 'A shot hits only military units and cities. Right-click to ride onto it.';
    return shotBlockReason(view, ownSel.pos, target, ownSel.kind);
  })();
  const shotForecast: BattleForecast | null = useMemo(() => {
    if (!bow || mode === 'ranged' || shotWhy || !forecast || forecast.ranged || !client || !view || !ownSel || !target) return null;
    try {
      return planned(client.forecast(view.me, ownSel.id, target, 'Ranged', ...extra()));
    } catch {
      return null;
    }
  }, [client, view, ownSel, target, mode, plan, pendingPromotions, forecastTick, bow, shotWhy, forecast, warKey]); // eslint-disable-line react-hooks/exhaustive-deps

  // Until core reports the exact contact round, never pair a direct attack with a later one.
  const routes = city?.movement.routes ?? [];
  const selected = routes.find((r) => r.unit === ownSel?.id);
  const partners = selected?.path.length
    ? routes.filter((r) => r !== selected && (r.path.length === 1) === (selected.path.length === 1)).length : 0;
  return { blockedShot, forecast, assault, combined, shotWhy, shotForecast, partners, attackView: view };
}
