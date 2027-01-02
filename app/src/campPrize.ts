// What walking into an empty Barbarian camp gives this player (core `barbarians::clear_camps`), for the cards that say it.
import { CAMP_CLEAR_GOLD } from './barbarians';
import { cityFireIsLethal, cityFireView } from './cityFire';
import { isNoGoldPlayer, itemName } from './data';
import { automaticExit, queuedWarTeams, withQueuedWars } from './diplomacy';
import { compassFrom, distance, hexEq } from './hex';
import { ownedCityCount } from './limitedWars';
import { pendingUnitOrder, setUnitOrder } from './orders';
import { planTurns, previewRoute, standingBonus, type PathStep } from './path';
import { turnMaxMoves } from './promotion';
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

/**
 * Own military units whose turn-1 route ends on `camp`, plus whether each takes an unambiguous 1-tile adjacent step
 * into the camp (where round-1 simultaneous arrival is certain without simulating multi-round movement in TypeScript).
 */
function emptyCampContenders(
  view: PlayerView,
  camp: Hex,
  mover: UnitView,
  orders: readonly Order[],
  moverSteps?: readonly PathStep[],
): { unit: UnitView; adjacent: boolean }[] {
  const wars = queuedWarTeams(view, orders);
  const warView = withQueuedWars(view, wars);
  const fireView = cityFireView(warView, orders, wars);
  const moverPath = moverSteps?.map((s) => s.hex);
  const keepQueuedPath = !moverPath?.length
    && orders.some((o) => o.type === 'MoveUnitPath' && o.unit === mover.id && hexEq(o.to, camp));
  const projected = keepQueuedPath
    ? [...orders]
    : setUnitOrder(
        [...orders],
        moverPath?.length
          ? { type: 'MoveUnitPath', unit: mover.id, to: camp, path: moverPath }
          : { type: 'MoveUnit', unit: mover.id, to: camp },
      );

  const contenders: { unit: UnitView; adjacent: boolean }[] = [];
  const ownMilitary = (warView.units ?? [])
    .filter((u) => u.owner === warView.me && u.military && u.hp > 0 && u.occupation_lock == null)
    .sort((a, b) => a.id - b.id);

  for (const u of ownMilitary) {
    if (cityFireIsLethal(fireView, u)) continue;
    if (u.id === mover.id && moverSteps?.length) {
      const turn1 = moverSteps.filter((s) => s.turn === 1);
      const endStep = turn1.at(-1);
      if (!endStep || !hexEq(endStep.hex, camp)) continue;
      contenders.push({
        unit: u,
        adjacent: distance(u.pos, camp) === 1 && turn1.length === 1 && hexEq(turn1[0].hex, camp),
      });
      continue;
    }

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
    const maxMoves = turnMaxMoves(u, projected);
    if (maxMoves <= 0) continue;
    if (distance(u.pos, camp) > maxMoves + standingBonus(warView, u.pos, u.owner)) continue;

    const route = previewRoute(warView, u.pos, dest, projected, u.id, uExact ? { exact: uExact } : {});
    if (!route.path?.length) continue;
    const crossable = route.crossed?.length ? (h: Hex) => route.crossed!.some((c) => hexEq(c, h)) : undefined;
    const steps = planTurns(warView, route.path, u.pos, maxMoves, crossable, { ...u, max_moves: maxMoves });
    const turn1 = steps.filter((s) => s.turn === 1);
    const endStep = turn1.at(-1);
    if (!endStep || !hexEq(endStep.hex, camp)) continue;

    contenders.push({
      unit: u,
      adjacent: distance(u.pos, camp) === 1 && turn1.length === 1 && hexEq(turn1[0].hex, camp),
    });
  }
  return contenders;
}

function sameRoundPriorityCmp(a: UnitView, b: UnitView): number {
  return ((a.kind === 'Scout' ? 1 : 0) - (b.kind === 'Scout' ? 1 : 0)) || (a.id - b.id);
}

/**
 * The move preview's line: "Clears the camp for 50 Gold."
 * When other friendly military units also head to the empty camp this turn:
 * - If every turn-1 contender starts adjacent (guaranteed round-1 arrival), names the exact entrant under core's
 *   camp-entry priority (non-Scout before Scout, lowest unit ID) and what clearing it gives.
 * - If any contender starts farther away (where multi-round traffic can change arrival order), states the rule without
 *   guessing a winner in TypeScript.
 */
export function campClearLine(
  view: PlayerView,
  camp: Hex,
  mover: UnitKind | UnitView,
  orders: readonly Order[] = [],
  moverSteps?: readonly PathStep[],
): string {
  const single = (kind: UnitKind) => {
    const prize = campPrize(view, camp, kind);
    return prize === 'city' ? 'Clears the camp and founds a city there.' : `Clears the camp${prize ? ` for ${prize}` : ''}.`;
  };
  if (typeof mover === 'string') return single(mover);

  const contenders = emptyCampContenders(view, camp, mover, orders, moverSteps);
  if (contenders.length === 0 || (contenders.length === 1 && contenders[0].unit.id === mover.id)) {
    return single(mover.kind);
  }

  if (contenders.every((c) => c.adjacent)) {
    const entrant = contenders.map((c) => c.unit).sort(sameRoundPriorityCmp)[0]!;
    const faction = view.players.find((p) => p.id === view.me)?.faction;
    const name = itemName({ kind: 'Unit', unit: entrant.kind }, faction);
    const sameKind = contenders.some((c) => c.unit.id !== entrant.id && c.unit.kind === entrant.kind)
      || (mover.id !== entrant.id && mover.kind === entrant.kind);
    const who = entrant.id === mover.id
      ? `This ${name}`
      : sameKind && !hexEq(entrant.pos, camp)
        ? `Your ${name} from the ${compassFrom(camp, entrant.pos)}`
        : `Your ${name}`;
    return campEntryText(view, camp, entrant.kind, who, true);
  }

  const involved = contenders.some((c) => c.unit.id === mover.id)
    ? contenders.map((c) => c.unit)
    : [...contenders.map((c) => c.unit), mover];
  const hasScout = involved.some((u) => u.kind === 'Scout');
  const hasSoldier = involved.some((u) => u.kind !== 'Scout');
  if (hasScout && hasSoldier) {
    return 'If a Scout and another soldier arrive together, the other soldier moves in first.';
  }
  const prize = campPrize(view, camp, mover.kind);
  return prize === 'city'
    ? 'The first unit to arrive clears the camp and founds a city there.'
    : `The first unit to arrive clears the camp${prize ? ` for ${prize}` : ''}.`;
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
