// Campaigns (core `campaigns`): the player hands land units to the Hard AI's tactical planner to take one enemy city.
// Membership is a free order (`SetCampaign`); at Ready each campaign's members get this turn's orders from WASM,
// planned only from this seat's own view. A manual order to a member takes it out of the campaign.
import type { CampaignView, CityId, CityView, Order, PlayerView, UnitId, UnitView } from './types';
import { RULES, landMilitary } from './data';
import { UNIT_ACTIONS, orderUnit, pendingUnitOrder } from './orders';
import { atWar } from './diplomacy';
import { distance, hexEq } from './hex';

export const CAMPAIGN_GATHER_RADIUS: number = RULES.campaignGatherRadius;
export const CAMPAIGN_STALL_TURNS: number = RULES.campaignStallTurns;
export const PREPARED_PERCENT: number = RULES.campaignPreparedPercent;
export const PREPARED_TURNS: number = RULES.campaignPreparedTurns;
/** Units ordered at one enemy city before the game offers a campaign. */
export const CAMPAIGN_OFFER_AT = 3;

export type CampaignPhase = 'March' | 'Gather' | 'Assault';
export const PHASES: { phase: CampaignPhase | 'Taken'; label: string }[] = [
  { phase: 'March', label: 'March' }, { phase: 'Gather', label: 'Gather' }, { phase: 'Assault', label: 'Assault' }, { phase: 'Taken', label: 'Taken' },
];

/** Orders the planner made at Ready: they are the campaign's, not the player's, so they never take a unit out. */
const planned = new WeakSet<Order>();

/** The city this unit campaigns against once the turn resolves, or null. */
export function campaignOf(unit: UnitView, orders: readonly Order[]): CityId | null {
  const set = orders.findLast((o) => o.type === 'SetCampaign' && o.unit === unit.id);
  const city = set?.type === 'SetCampaign' ? set.city : unit.campaign ?? null;
  if (city === null) return null;
  // A manual order to a member takes it out of the campaign (the planner's own orders do not).
  const own = pendingUnitOrder(orders as Order[], unit.id);
  return own && !planned.has(own) ? null : city;
}

export const canJoinCampaign = (unit: UnitView): boolean => landMilitary(unit.kind);

export interface Campaign {
  city: CityId;
  target: CityView | undefined;
  members: UnitView[];
  record: CampaignView | undefined;
}

/** This seat's campaigns as they will stand at Ready: the server's records plus pending joins. */
export function campaignsOf(view: PlayerView, orders: readonly Order[]): Campaign[] {
  const by = new Map<CityId, UnitView[]>();
  for (const u of view.units) {
    if (u.owner !== view.me) continue;
    const city = campaignOf(u, orders);
    if (city !== null) by.set(city, [...(by.get(city) ?? []), u]);
  }
  return [...by.entries()].sort(([a], [b]) => a - b).map(([city, members]) => ({
    city, members: members.sort((a, b) => a.id - b.id),
    target: view.cities.find((c) => c.id === city),
    record: view.campaigns?.find((c) => c.city === city),
  }));
}

/** Where a campaign stands, as core `campaign_status` reads it: gathered or fighting at the walls is Assault. */
export function campaignPhase(c: Campaign): { phase: CampaignPhase; inPlace: number } {
  const pos = c.target?.pos;
  const inPlace = pos ? c.members.filter((u) => distance(u.pos, pos) <= CAMPAIGN_GATHER_RADIUS).length : 0;
  const engaged = !!pos && c.members.some((u) => distance(u.pos, pos) <= 1);
  return { phase: c.record?.gathered || engaged ? 'Assault' : inPlace > 0 ? 'Gather' : 'March', inPlace };
}

export const phaseLabel = (c: Campaign): string => {
  const { phase, inPlace } = campaignPhase(c);
  return phase === 'March' ? 'Marching' : phase === 'Gather' ? `Gathering · ${inPlace} of ${c.members.length} in place` : 'Assault';
};

/** Join (city) or leave (null). Joining drops the unit's own order: the planner gives it one at Ready. */
export function setCampaign(orders: Order[], view: PlayerView, units: UnitId[], city: CityId | null): Order[] {
  const ids = new Set(units);
  const kept = orders.filter((o) => {
    const u = orderUnit(o);
    if (u === null || !ids.has(u)) return true;
    if (o.type === 'SetCampaign') return false;
    return city === null ? !planned.has(o) : !UNIT_ACTIONS.has(o.type);
  });
  const changes = units.flatMap((id): Order[] => {
    const unit = view.units.find((u) => u.id === id);
    // Taking a unit out that has not joined yet needs no order.
    if (!unit || (city === null && (unit.campaign ?? null) === null) || (city !== null && unit.campaign === city)) return [];
    return [{ type: 'SetCampaign', unit: id, city }];
  });
  return [...kept, ...changes];
}

/** The army a manual order leaves behind: a member given its own order leaves at Ready. */
function leavers(view: PlayerView, orders: readonly Order[]): Order[] {
  return view.units.flatMap((u): Order[] => u.owner === view.me && (u.campaign ?? null) !== null && campaignOf(u, orders) === null
    && !orders.some((o) => o.type === 'SetCampaign' && o.unit === u.id) ? [{ type: 'SetCampaign', unit: u.id, city: null }] : []);
}

export function hasCampaigns(view: PlayerView, orders: readonly Order[]): boolean {
  return view.units.some((u) => u.owner === view.me && ((u.campaign ?? null) !== null || orders.some((o) => o.type === 'SetCampaign' && o.unit === u.id)));
}

interface CampaignPlan { orders: Order[]; phase: CampaignPhase; in_place: number; total: number }

/** At Ready: each campaign's members get the planner's orders for this turn, planned from the view this client shows. */
export async function addCampaignOrders(view: PlayerView, orders: Order[]): Promise<Order[]> {
  if (!hasCampaigns(view, orders)) return orders;
  const campaigns = campaignsOf(view, orders);
  const members = new Set(campaigns.flatMap((c) => c.members.map((u) => u.id)));
  // Last turn's planned orders are replaced; the player's own orders stay.
  const base = [...orders.filter((o) => !(planned.has(o) && members.has(orderUnit(o) ?? -1))), ...leavers(view, orders)];
  const ready = campaigns.filter((c) => c.target && c.members.length);
  if (!ready.length) return base;
  const { loadWasmModule } = await import('./wasmClient');
  const wasm = await loadWasmModule();
  const json = JSON.stringify(view);
  const out = [...base];
  for (const c of ready) {
    const plan = JSON.parse(wasm.campaign_orders(json, c.city, JSON.stringify(c.members.map((u) => u.id)))) as CampaignPlan;
    for (const o of plan.orders) {
      const u = orderUnit(o);
      if (u === null || !members.has(u) || out.some((p) => UNIT_ACTIONS.has(p.type) && orderUnit(p) === u)) continue;
      planned.add(o);
      out.push(o);
    }
  }
  return out;
}

/** Own land units, not yet in a campaign, with a move ordered onto this enemy city this turn. */
export function orderedAt(view: PlayerView, orders: readonly Order[], city: CityView): UnitView[] {
  return view.units.filter((u) => {
    if (u.owner !== view.me || !canJoinCampaign(u) || campaignOf(u, orders) !== null) return false;
    const o = pendingUnitOrder(orders as Order[], u.id);
    return (o?.type === 'MoveUnit' || o?.type === 'MoveUnitPath') && hexEq(o.to, city.pos);
  });
}

/** Cities whose offer the player answered Not now, for this turn only. */
export function declinedNow(view: PlayerView, declined: { turn: number; cities: readonly CityId[] }): ReadonlySet<CityId> {
  return new Set(declined.turn === view.turn ? declined.cities : []);
}

/** The enemy city the player has sent enough units at to be offered a campaign, if any. */
export function campaignOffer(view: PlayerView, orders: readonly Order[], declined: ReadonlySet<CityId>): { city: CityView; units: UnitView[] } | null {
  for (const city of view.cities) {
    if (city.owner === view.me || declined.has(city.id) || !atWar(view, city.owner)) continue;
    const units = orderedAt(view, orders, city);
    if (units.length >= CAMPAIGN_OFFER_AT) return { city, units };
  }
  return null;
}

/** The enemy city a unit could start or join a campaign against: the one it is ordered at, or the nearest open campaign. */
export function campaignChoiceFor(view: PlayerView, orders: readonly Order[], unit: UnitView): CityView | null {
  if (!canJoinCampaign(unit) || unit.owner !== view.me) return null;
  const o = pendingUnitOrder(orders as Order[], unit.id);
  const to = o?.type === 'MoveUnit' || o?.type === 'MoveUnitPath' ? o.to : unit.goto;
  const aimed = to ? view.cities.find((c) => hexEq(c.pos, to) && c.owner !== view.me && atWar(view, c.owner)) : undefined;
  if (aimed) return aimed;
  const open = campaignsOf(view, orders).flatMap((c) => c.target && atWar(view, c.target.owner) ? [c.target] : []);
  return open.sort((a, b) => distance(a.pos, unit.pos) - distance(b.pos, unit.pos))[0] ?? null;
}
