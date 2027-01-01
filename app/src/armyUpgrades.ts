// Upgrading your army from a list (the Army overview, ui/ArmyOverview.tsx): each unit's and aircraft's upgrade, priced from the view with the same
// reservations as the unit cards, and the guarded order that queues one. No JSX.
import { aircraftStatus, exitStatus, unitStatus } from './armyStatus';
import { isNoGoldPlayer, itemName, unitClass, unitEraTier, unitStatsFor } from './data';
import { pendingAirOrder, pendingUnitOrder, setAirOrder, setUnitOrder } from './orders';
import { closedLandOwner, queuedWarTeams, withQueuedWars } from './diplomacy';
import { isIndustryMode } from './industry';
import { upgradeCosts } from './resources';
import { materialShortage } from './stockpile';
import { useGame } from './store';
import { thousands } from './score';
import type { Cost, Order, OrderError, PlayerView, UnitKind } from './types';
import { goldOnHand, pendingSpend } from './ui/productionPurchases';
import { upgradeCheck, upgradeGain } from './ui/UnitImprovements';

/** One upgrade a unit or aircraft can take now, at its price, or why not. */
/** Why a unit with another order can't upgrade. */
export const OTHER_ORDERS = 'Has other orders';

export type ArmyOffer = { order: Extract<Order, { type: 'UpgradeUnit' | 'UpgradeAircraft' }>; name: string; cost: number | null; needs: readonly Cost[]; blocker: string | null; /** What it gains, before its levels: "+10 Strength". */ gain?: string };
/** One unit or aircraft of yours with what it can upgrade to. */
export type ArmyUnitRow = { id: number; air: boolean; kind: UnitKind; name: string; /** Empty for a Scout or a civilian. */ class: string; era: number; hp: number; status: string; leavingOwner?: number; heldBack?: string; offers: ArmyOffer[] };

/** An aircraft has two strengths: what it strikes with, and what it meets other aircraft with. */
function airGain(faction: Parameters<typeof unitStatsFor>[0], from: UnitKind, to: UnitKind): string {
  const a = unitStatsFor(faction, from), b = unitStatsFor(faction, to), more = (n: number) => `${n < 0 ? '−' : '+'}${Math.abs(n)}`;
  return `${more(b.ranged - a.ranged)} air strike · ${more(b.strength - a.strength)} against aircraft`;
}

/** View-owned prices and the same reservations as the individual unit cards. `of`: only that one. */
export function armyRows(view: PlayerView, orders: Order[], errors: OrderError[], of?: { id: number; air: boolean }): ArmyUnitRow[] {
  const spend = pendingSpend(view, orders, errors);
  const only = (id: number, air: boolean) => !of || (of.air === air && of.id === id);
  const noGold = isNoGoldPlayer(view);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const name = (kind: Parameters<typeof unitClass>[0]) => itemName({ kind: 'Unit', unit: kind }, faction);
  const warView = withQueuedWars(view, queuedWarTeams(view, orders));
  const ground = view.units.filter((u) => u.owner === view.me && only(u.id, false)).map((u): ArmyUnitRow => {
    const pending = pendingUnitOrder(orders, u.id);
    const order = { type: 'UpgradeUnit' as const, unit: u.id };
    const balance = spend.available(order);
    const check = upgradeCheck(u, view, balance.gold, balance.stock);
    const leavingOwner = pending ? undefined : closedLandOwner(warView, u) ?? undefined;
    const status = leavingOwner == null ? unitStatus(u, orders) : exitStatus(u);
    const held = check?.heldBack;
    return { id: u.id, air: false, kind: u.kind, name: name(u.kind), class: unitClass(u.kind) ?? '', era: unitEraTier(u.kind), hp: u.hp, status, leavingOwner, heldBack: held ? `${name(held.to)} needs ${held.amount} ${held.need}` : undefined,
      offers: check ? [{ order, name: name(check.to), cost: check.cost, needs: check.supplies, gain: faction && upgradeGain({ ...u, level: 0 }, faction, check.to),
        blocker: pending ? OTHER_ORDERS : check.blocker ?? (check.cost === null ? 'Upgrade unavailable here.' : null) }] : [] };
  });
  const air = (view.aircraft ?? []).filter((u) => u.owner === view.me && only(u.id, true)).map((u): ArmyUnitRow => {
    const pending = pendingAirOrder(orders, u.id);
    const balance = spend.available({ type: 'UpgradeAircraft', plane: u.id });
    return { id: u.id, air: true, kind: u.kind, name: name(u.kind), class: 'Air', era: unitEraTier(u.kind), hp: u.hp,
      status: aircraftStatus(u, orders),
      offers: (u.upgrade_options ?? []).map((option) => {
        const needs = upgradeCosts(u.kind, option.to, isIndustryMode(view));
        return { order: { type: 'UpgradeAircraft', plane: u.id, to: option.via }, name: name(option.to), cost: noGold ? 0 : option.cost, needs, gain: faction && airGain(faction, u.kind, option.to),
          blocker: pending ? OTHER_ORDERS : !noGold && balance.gold < option.cost ? `Needs ${thousands(option.cost)} Gold (${goldOnHand(balance.gold, view)}).` : materialShortage(balance.stock, needs) };
      }) };
  });
  return [...ground, ...air];
}

/**
 * The orders after queueing `offer`, re-checked against the live reservations so a second tap cannot spend the same
 * Gold or materials twice; unchanged when the seat is not this human's, the game is over, or the offer no longer stands.
 */
export function withUpgrade(list: Order[], current: PlayerView, me: number, offer: ArmyOffer): Order[] {
  const state = useGame.getState();
  if (current.me !== me || current.finished || !state.humans.includes(current.me) || !current.players.find((p) => p.id === current.me)?.is_human) return list;
  const fresh = armyRows(current, list, state.errors[state.seat] ?? []).flatMap((r) => r.offers)
    .find((o) => JSON.stringify(o.order) === JSON.stringify(offer.order));
  if (!fresh || fresh.blocker) return list;
  return offer.order.type === 'UpgradeAircraft' ? setAirOrder(list, offer.order) : setUnitOrder(list, offer.order);
}
