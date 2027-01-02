// What walking into an empty Barbarian camp gives this player (core `barbarians::clear_camps`), for the cards that say it.
import { CAMP_CLEAR_GOLD } from './barbarians';
import { cityFireIsLethal, cityFireView } from './cityFire';
import { isNoGoldPlayer, itemName } from './data';
import { automaticExit, queuedWarTeams, withQueuedWars } from './diplomacy';
import { compassFrom, distance, hexEq } from './hex';
import { ownedCityCount } from './limitedWars';
import { pendingUnitOrder, setUnitOrder } from './orders';
import { planTurns, previewRoute, standingBonus, type PathStep } from './path';
import { perkMovementBonus } from './promotion';
import { siteBlocker } from './settlement';
import type { Hex, Order, PlayerView, UnitKind, UnitView } from './types';

/**
 * 'city': a Roman soldier's legal site becomes a city instead of paying. A string is the reward ("50 Gold"). Null: none to
 * promise. The view never says who raised a camp, and one your own team's Celts raised pays nothing, so a team with the Celts
 * gets no figure; nor do the Inca with no city to take the Food.
 */
export function campPrize(view: PlayerView, camp: Hex, kind?: UnitKind): 'city' | string | null {
  const me = view.players.find((p) => p.id === view.me);
  if (view.players.some((p) => p.faction === 'Celts' && p.team === me?.team)) return null;
  if (isNoGoldPlayer(view)) return ownedCityCount(view) > 0 ? `${CAMP_CLEAR_GOLD} Food in your nearest city` : null;
  if (me?.faction === 'Rome' && kind !== 'Scout' && !view.rule_experiments?.faction_rules_off?.includes('rome_barbarian_bonus')) {
    const blocker = siteBlocker(view, camp);
    // A site that failed before is still legal: the camp becomes a city if nothing hidden stands in the way.
    if (blocker === null || blocker === 'FailedBefore') return 'city';
  }
  return `${CAMP_CLEAR_GOLD} Gold`;
}

/** Movement rounds needed for `turn1Steps`, counting each atomic hop over stationary friends (`crossed`) as one round. */
function turnOneRounds(turn1Steps: readonly PathStep[], crossed?: readonly Hex[]): number {
  let rounds = 0;
  for (const step of turn1Steps) {
    if (crossed?.some((c) => hexEq(c, step.hex))) continue;
    rounds++;
  }
  return rounds;
}

function unitTurnMaxMoves(unit: UnitView, orders: readonly Order[]): number {
  const promote = orders.find(
    (o): o is Extract<Order, { type: 'PromoteUnit' }> =>
      o.type === 'PromoteUnit' && o.unit === unit.id && !!unit.promotion_choices?.includes(o.perk),
  );
  return unit.max_moves + (promote ? perkMovementBonus(promote.perk) : 0);
}

/**
 * Own military units arriving and ending turn 1 on `camp`, with their movement arrival round
 * (mirroring core `movement::same_owner_entrant`: earliest round, then non-Scout before Scout, then lowest unit ID).
 */
function emptyCampArrivals(
  view: PlayerView,
  camp: Hex,
  mover: UnitView,
  orders: readonly Order[],
  exactPath?: readonly Hex[],
): { unit: UnitView; round: number }[] {
  const wars = queuedWarTeams(view, orders);
  const warView = withQueuedWars(view, wars);
  const fireView = cityFireView(warView, orders, wars);
  const keepQueuedPath = !exactPath?.length
    && orders.some((o) => o.type === 'MoveUnitPath' && o.unit === mover.id && hexEq(o.to, camp));
  const projected = keepQueuedPath
    ? [...orders]
    : setUnitOrder(
        [...orders],
        exactPath?.length
          ? { type: 'MoveUnitPath', unit: mover.id, to: camp, path: [...exactPath] }
          : { type: 'MoveUnit', unit: mover.id, to: camp },
      );

  const arrivals: { unit: UnitView; round: number }[] = [];
  const ownMilitary = (warView.units ?? [])
    .filter((u) => u.owner === warView.me && u.military && u.hp > 0 && u.occupation_lock == null)
    .sort((a, b) => a.id - b.id);

  for (const u of ownMilitary) {
    if (cityFireIsLethal(fireView, u)) continue;
    const order = pendingUnitOrder(projected, u.id);
    let dest: Hex | null = null;
    let uExact: Hex[] | undefined;
    if (order) {
      if (order.type === 'MoveUnit') {
        dest = order.to;
      } else if (order.type === 'MoveUnitPath') {
        dest = order.to;
        uExact = order.path;
      } else if (order.type === 'SetAutomation' && order.path?.length) {
        dest = order.path[order.path.length - 1];
        uExact = order.path;
      } else {
        continue;
      }
    } else if (u.goto) {
      dest = u.goto;
      uExact = u.path?.length ? u.path : undefined;
    } else {
      const exit = automaticExit(warView, u);
      if (!exit?.length) continue;
      dest = exit[exit.length - 1];
      uExact = exit;
    }
    if (!dest || hexEq(u.pos, dest)) continue;
    const maxMoves = unitTurnMaxMoves(u, projected);
    if (maxMoves <= 0) continue;
    if (distance(u.pos, camp) > maxMoves + standingBonus(warView, u.pos, u.owner)) continue;

    const route = previewRoute(warView, u.pos, dest, projected, u.id, uExact ? { exact: uExact } : {});
    if (!route.path?.length) continue;
    const risk = route.risk;
    const campReservation = !!risk?.reserved && hexEq(risk.hex, camp);
    if (risk && !risk.detour && !campReservation && ((risk.reserved && risk.persistent) || (!risk.reserved && risk.stays))) {
      continue;
    }
    const crossable = route.crossed?.length ? (h: Hex) => route.crossed!.some((c) => hexEq(c, h)) : undefined;
    const steps = planTurns(warView, route.path, u.pos, maxMoves, crossable, { ...u, max_moves: maxMoves });
    const turn1 = steps.filter((s) => s.turn === 1);
    const endStep = turn1.at(-1);
    if (!endStep || !hexEq(endStep.hex, camp)) continue;

    const delay = risk && !risk.detour && !campReservation && risk.reserved && !risk.persistent ? 1 : 0;
    arrivals.push({ unit: u, round: turnOneRounds(turn1, route.crossed) + delay });
  }
  return arrivals;
}

function campPriorityCmp(a: { unit: UnitView; round: number }, b: { unit: UnitView; round: number }): number {
  return (a.round - b.round)
    || ((a.unit.kind === 'Scout' ? 1 : 0) - (b.unit.kind === 'Scout' ? 1 : 0))
    || (a.unit.id - b.unit.id);
}

/** The move preview's line: "Clears the camp for 50 Gold." When other friendly military units also arrive at the
 * camp this turn, names whoever enters first under core's camp-entry priority (earliest round, non-Scout before Scout,
 * lowest unit ID) and what clearing it gives. */
export function campClearLine(
  view: PlayerView,
  camp: Hex,
  mover: UnitKind | UnitView,
  orders: readonly Order[] = [],
  exactPath?: readonly Hex[],
): string {
  const single = (kind: UnitKind) => {
    const prize = campPrize(view, camp, kind);
    return prize === 'city' ? 'Clears the camp and founds a city there.' : `Clears the camp${prize ? ` for ${prize}` : ''}.`;
  };
  if (typeof mover === 'string') return single(mover);

  const arrivals = emptyCampArrivals(view, camp, mover, orders, exactPath).sort(campPriorityCmp);
  const entrant = arrivals[0]?.unit;
  if (!entrant || (arrivals.length === 1 && entrant.id === mover.id)) return single(mover.kind);

  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const name = itemName({ kind: 'Unit', unit: entrant.kind }, faction);
  const sameKind = arrivals.some((a) => a.unit.id !== entrant.id && a.unit.kind === entrant.kind)
    || (mover.id !== entrant.id && mover.kind === entrant.kind);
  const who = entrant.id === mover.id
    ? `This ${name}`
    : sameKind && !hexEq(entrant.pos, camp)
      ? `Your ${name} from the ${compassFrom(camp, entrant.pos)}`
      : `Your ${name}`;
  return campEntryText(view, camp, entrant.kind, who, true);
}

/** The hover card's line for a camp in sight with nobody on it: "Nobody guards it. Move a military unit in for 50 Gold." */
export function emptyCampLine(view: PlayerView, camp: Hex): string {
  const prize = campPrize(view, camp);
  if (prize === 'city') return 'Nobody guards it. Move in any military unit except a Scout to found a city there.';
  return `Nobody guards it. Move a military unit in ${prize ? `for ${prize}` : 'to clear it'}.`;
}

/** The same card's line for a camp with a guard, or out of sight. */
export function guardedCampLine(view: PlayerView, camp: Hex): string {
  const prize = campPrize(view, camp);
  if (prize === 'city') return `Once the guard falls, a soldier who moves in founds a city here if the site is legal. A Scout takes ${CAMP_CLEAR_GOLD} Gold instead.`;
  return `Clear it with a military unit ${prize ? `for ${prize} ` : ''}once its guard is gone.`;
}

/** Who moves into a cleared camp and what clearing it gives, for combined attack previews. */
export function campEntryText(view: PlayerView, camp: Hex, kind: UnitKind, who: string, first: boolean): string {
  const prize = campPrize(view, camp, kind);
  const move = first ? 'moves in first' : 'moves in';
  return prize === 'city'
    ? `${who} ${move} and founds a city there.`
    : `${who} ${move} and clears the camp${prize ? ` for ${prize}` : ''}.`;
}
