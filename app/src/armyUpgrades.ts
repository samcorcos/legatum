// Upgrading your army from a list (the desktop's Army overview, ui/ArmyOverview.tsx, and the phone's Cities and Army
// list, mobile/pages/EmpireListPage.tsx): each unit's and aircraft's upgrade, priced from the view with the same
// reservations as the unit cards, and the guarded order that queues one. No JSX.
import { isIndustryMode, upgradeIndustrySupplyNeeds } from './industry';
import { aircraftStatus, unitStatus } from './armyStatus';
import { isNoGoldPlayer, itemName, unitClass, unitEraTier } from './data';
import { pendingAirOrder, pendingUnitOrder, setAirOrder, setUnitOrder } from './orders';
import { airUpgradeSupply } from './airWing';
import { useGame } from './store';
import { thousands } from './score';
import type { Order, OrderError, PlayerView, SupplyKind } from './types';
import { pendingSpend } from './ui/productionPurchases';
import { upgradeCheck } from './ui/UnitImprovements';

/** One upgrade a unit or aircraft can take now, at its price, or why not. */
export type ArmyOffer = { order: Order; name: string; cost: number | null; need?: SupplyKind | null; needs?: readonly SupplyKind[]; blocker: string | null };
/** One unit or aircraft of yours with what it can upgrade to. */
export type ArmyUnitRow = { id: number; air: boolean; name: string; class: string; era: number; hp: number; status: string; heldBack?: string; offers: ArmyOffer[] };

/** View-owned prices and the same reservations as the individual unit cards. */
export function armyRows(view: PlayerView, orders: Order[], errors: OrderError[]): ArmyUnitRow[] {
  const spend = pendingSpend(view, orders, errors);
  const noGold = isNoGoldPlayer(view);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const name = (kind: Parameters<typeof unitClass>[0]) => itemName({ kind: 'Unit', unit: kind }, faction);
  const ground = view.units.filter((u) => u.owner === view.me).map((u): ArmyUnitRow => {
    const pending = pendingUnitOrder(orders, u.id);
    const order: Order = { type: 'UpgradeUnit', unit: u.id };
    const balance = spend.available(order);
    const check = upgradeCheck(u, view, balance.gold, balance.supply, balance.machines, balance.steel, balance.munitions, balance.microchips);
    const status = unitStatus(u, orders);
    const held = check ? check.heldBack : u.upgrade_held_back;
    const needs = check && isIndustryMode(view) ? upgradeIndustrySupplyNeeds(u.kind, check.to) : undefined;
    return { id: u.id, air: false, name: name(u.kind), class: unitClass(u.kind) ?? 'Civilian', era: unitEraTier(u.kind), hp: u.hp, status, heldBack: held ? `${name(held.to)} needs ${held.supply_need ?? held.need}` : undefined,
      offers: check ? [{ order, name: name(check.to), cost: check.cost, need: needs?.[0] ?? check.need, needs,
        blocker: pending ? 'Cancel the queued order in the unit card first.' : check.blocker ?? (check.cost === null ? 'Upgrade unavailable here.' : null) }] : [] };
  });
  const air = (view.aircraft ?? []).filter((u) => u.owner === view.me).map((u): ArmyUnitRow => {
    const pending = pendingAirOrder(orders, u.id);
    const balance = spend.available({ type: 'UpgradeAircraft', plane: u.id });
    return { id: u.id, air: true, name: name(u.kind), class: 'Air', era: unitEraTier(u.kind), hp: u.hp,
      status: aircraftStatus(u, orders),
      offers: (u.upgrade_options ?? []).map((option) => {
        const { needs, added: need, reason } = airUpgradeSupply(view, u, option.to, spend.airMunitions, spend.airChipBlocker);
        const spare = need ? (view.supply?.find((s) => s.resource === need)?.spare ?? 0) - (balance.supply.get(need) ?? 0) : 1;
        return { order: { type: 'UpgradeAircraft', plane: u.id, to: option.via }, name: name(option.to), cost: noGold ? 0 : option.cost, need: needs[0], needs,
          blocker: pending ? 'Cancel the queued order in the aircraft card first.' : !noGold && balance.gold < option.cost ? `Needs ${thousands(option.cost)} Gold (${thousands(balance.gold)} available).` : reason ?? (spare <= 0 ? `Needs 1 spare ${need}.` : null) };
      }) };
  });
  return [...ground, ...air];
}

/**
 * The orders after queueing `offer`, re-checked against the live reservations so a second tap cannot spend the same
 * Gold or supply twice; unchanged when the seat is not this human's, the game is over, or the offer no longer stands.
 */
export function withUpgrade(list: Order[], current: PlayerView, me: number, offer: ArmyOffer): Order[] {
  const state = useGame.getState();
  if (current.me !== me || current.finished || !state.humans.includes(current.me) || !current.players.find((p) => p.id === current.me)?.is_human) return list;
  const fresh = armyRows(current, list, state.errors[state.seat] ?? []).flatMap((r) => r.offers)
    .find((o) => JSON.stringify(o.order) === JSON.stringify(offer.order));
  if (!fresh || fresh.blocker) return list;
  return offer.order.type === 'UpgradeAircraft' ? setAirOrder(list, offer.order) : setUnitOrder(list, offer.order);
}
