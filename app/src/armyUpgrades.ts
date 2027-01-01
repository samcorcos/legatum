// Upgrading your army from a list (the Army overview, ui/ArmyOverview.tsx): each unit's and aircraft's upgrade, priced from the view with the same
// reservations as the unit cards, and the guarded order that queues one. No JSX.
import { aircraftStatus, exitStatus, unitStatus } from './armyStatus';
import { isNoGoldPlayer, itemName, unitClass, unitEraTier, unitStatsFor } from './data';
import { acceptedOrders, refusalOf, clearAirOrder, clearUnitOrder, pendingAirOrder, pendingUnitOrder, setAirOrder, setUnitOrder } from './orders';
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

/** A seat's orders with what the core refused of them, by place in this very list. A changed list keeps both together. */
export interface OrderList { orders: Order[]; errors: readonly OrderError[] }
/** Who gave an order in the Army section: the button that rests a type, the one that upgrades a type, or a unit's own Upgrade. */
export type GivenBy = 'rest' | 'type' | 'unit';
/** The orders given in the Army section, each with the order it replaced, which its Undo gives back. */
const given = new WeakMap<Order, { by: GivenBy; was?: Order }>();
export const givenBy = (o: Order | undefined): GivenBy | undefined => (o ? given.get(o)?.by : undefined);
type Who = Pick<ArmyUnitRow, 'id' | 'air'>;
/** What holds a unit's or an aircraft's turn, refused or not. */
export const orderOf = (orders: Order[], u: Who): Order | undefined => (u.air ? pendingAirOrder(orders, u.id) : pendingUnitOrder(orders, u.id));
/** `next` with the refusals of the orders it still holds, wherever they moved. An order that is new to the list has none yet. */
const carry = ({ orders, errors }: OrderList, next: Order[]): OrderList => ({ orders: next, errors: errors.flatMap((e) => {
  const order = orders[e.index], index = order ? next.indexOf(order) : -1;
  return index < 0 ? [] : [{ ...e, index }];
}) });
const put = (orders: Order[], order: Order) => ('plane' in order ? setAirOrder(orders, order) : setUnitOrder(orders, order));
/** The list with `order` in place of what its unit was told before. */
export function giveOrder(list: OrderList, order: Order, by: GivenBy): OrderList {
  // A copy: the same offer can be taken, taken back and taken again.
  const own = { ...order }, was = 'plane' in order ? pendingAirOrder(list.orders, order.plane) : 'unit' in order ? pendingUnitOrder(list.orders, order.unit) : undefined;
  given.set(own, { by, was });
  return carry(list, put(list.orders, own));
}
/** The list without the order of `u`, and with the one it replaced. */
export function takeBack(list: OrderList, u: Who): OrderList {
  const order = orderOf(list.orders, u), was = order && given.get(order)?.was;
  return carry(list, was ? put(list.orders, was) : u.air ? clearAirOrder(list.orders, u.id) : clearUnitOrder(list.orders, u.id));
}

/** View-owned prices and the same reservations as the individual unit cards. `of`: only that one. */
export function armyRows(view: PlayerView, orders: Order[], errors: readonly OrderError[], of?: { id: number; air: boolean }): ArmyUnitRow[] {
  const spend = pendingSpend(view, orders, errors);
  const only = (id: number, air: boolean) => !of || (of.air === air && of.id === id);
  const noGold = isNoGoldPlayer(view);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const name = (kind: Parameters<typeof unitClass>[0]) => itemName({ kind: 'Unit', unit: kind }, faction);
  const warView = withQueuedWars(view, queuedWarTeams(view, acceptedOrders(orders, errors)));
  const ground = view.units.filter((u) => u.owner === view.me && only(u.id, false)).map((u): ArmyUnitRow => {
    // An order from the button that rests a type is no choice made for this unit, so it never blocks an upgrade.
    const own = pendingUnitOrder(orders, u.id), pending = givenBy(own) === 'rest' ? undefined : own;
    const order = { type: 'UpgradeUnit' as const, unit: u.id };
    const balance = spend.available(order);
    const check = upgradeCheck(u, view, balance.gold, balance.stock);
    const refused = refusalOf(orders, errors, own);
    const leavingOwner = pending && !refused ? undefined : closedLandOwner(warView, u) ?? undefined;
    const status = refused ? 'Order failed' : leavingOwner == null ? unitStatus(u, orders) : exitStatus(u);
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
  const errors = state.errors[state.seat] ?? [];
  const fresh = armyRows(current, list, errors).flatMap((r) => r.offers)
    .find((o) => JSON.stringify(o.order) === JSON.stringify(offer.order));
  if (!fresh || fresh.blocker) return list;
  return giveOrder({ orders: list, errors }, offer.order, 'unit').orders;
}
