// Campaigns (core `campaigns`): the player hands land units to the Hard AI's tactical planner to take one enemy city.
// Membership is a free order (`SetCampaign`); at Ready each campaign's members get this turn's orders from WASM,
// planned only from this seat's own view. A manual order to a member takes it out of the campaign.
import { create } from 'zustand';
import type { CampaignView, CityId, CityView, Hex, Order, PlayerView, UnitId, UnitView } from './types';
import { RULES, attacksInMelee, landMilitary } from './data';
import { decodeOrders } from './orderDecoding';
import { UNIT_ACTIONS, orderUnit, pendingUnitOrder, unitsNeedingOrders } from './orders';
import { atWar, warQueuedNow } from './diplomacy';
import { distance, hexEq } from './hex';

export const CAMPAIGN_GATHER_RADIUS: number = RULES.campaignGatherRadius;
export const CAMPAIGN_STALL_TURNS: number = RULES.campaignStallTurns;
export const PREPARED_PERCENT: number = RULES.campaignPreparedPercent;
export const PREPARED_TURNS: number = RULES.campaignPreparedTurns;
/** Units headed for one enemy city before the game offers a campaign. */
export const CAMPAIGN_OFFER_AT = 3;
/** The offer waits for the mid game: before this turn or era (0 Ancient, 2 Medieval) wars are small enough to fight by hand. */
export const CAMPAIGN_OFFER_TURN = 100;
export const CAMPAIGN_OFFER_ERA = 2;

export const CAMPAIGN_OFFERS_KEY = 'legatum.campaignOffers';
function readOffersOn(): boolean {
  try { return globalThis.localStorage?.getItem(CAMPAIGN_OFFERS_KEY) !== 'false'; }
  catch { return true; }
}
/** The player's setting: offer campaigns at all (Settings, or the offer's "Stop offering campaigns"). */
export const useCampaignOffers = create<{ enabled: boolean; setEnabled(enabled: boolean): void }>((set) => ({
  enabled: readOffersOn(),
  setEnabled: (enabled) => {
    try { globalThis.localStorage?.setItem(CAMPAIGN_OFFERS_KEY, String(enabled)); }
    catch { /* Keep the session preference when storage is unavailable. */ }
    set({ enabled });
  },
}));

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

export const canTakeCity = (members: readonly UnitView[]) => members.some((u) => attacksInMelee(u.kind));

/** Straight-line proximity only. Selecting a unit leaves all orders to the player. */
export function nearestReinforcement(view: PlayerView, orders: Order[], target: Hex) {
  return unitsNeedingOrders(view, orders)
    .filter((u) => canJoinCampaign(u) && attacksInMelee(u.kind))
    .sort((a, b) => distance(a.pos, target) - distance(b.pos, target) || a.id - b.id)[0];
}

export const phaseLabel = (c: Campaign): string => {
  if (!canTakeCity(c.members)) return 'Needs a melee unit';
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
  return pruneOrphanedCampaignMaintain(view, [...kept, ...changes]);
}

/** Drop any queued `SetCampaignMaintain` whose target campaign has no remaining members after this turn's orders. */
export function pruneOrphanedCampaignMaintain(view: PlayerView, orders: Order[]): Order[] {
  if (!orders.some((o) => o.type === 'SetCampaignMaintain')) return orders;
  const activeTargets = new Set(campaignsOf(view, orders).map((c) => c.city));
  const next = orders.filter((o) => o.type !== 'SetCampaignMaintain' || activeTargets.has(o.city));
  return next.length === orders.length ? orders : next;
}

export interface CampaignMaintainState {
  maintain: boolean;
  suppliers: CityId[];
  explicitSuppliers: boolean;
  suppliersPaused: boolean;
  canMaintain: boolean;
  blocker: string | null;
  pending: boolean;
}

const normalizeMaintainBlocker = (raw: string | null | undefined): string | null =>
  raw ? raw.replace(/^Requires\b/, 'Needs') : null;

/** Effective Maintain replacement state for `city`, combining standing `CampaignView` with any queued order. */
export function effectiveCampaignMaintain(
  view: PlayerView,
  orders: readonly Order[],
  city: CityId,
  hasMembers = true,
): CampaignMaintainState {
  const record = view.campaigns?.find((c) => c.city === city);
  const queued = orders.findLast(
    (o): o is Extract<Order, { type: 'SetCampaignMaintain' }> =>
      o.type === 'SetCampaignMaintain' && o.city === city,
  );
  const hasTech = view.research.known.includes('MassMobilisation');
  const canMaintain = record ? Boolean(record.can_maintain) : Boolean(view.rule_experiments?.mobilization && hasTech && hasMembers);
  const blocker = record
    ? normalizeMaintainBlocker(record.maintain_blocker)
    : !view.rule_experiments?.mobilization
      ? 'Campaign mobilization is off in this game'
      : !hasTech
        ? 'Needs Mass Mobilisation'
        : !hasMembers
          ? 'Campaign has no living units'
          : null;
  if (queued) {
    const suppliers = queued.maintain ? [...(queued.suppliers ?? [])] : [];
    return {
      maintain: queued.maintain,
      suppliers,
      explicitSuppliers: suppliers.length > 0,
      suppliersPaused: false,
      canMaintain,
      blocker: queued.maintain ? null : blocker,
      pending: true,
    };
  }
  return {
    maintain: Boolean(record?.maintain),
    suppliers: [...(record?.reinforcing_cities ?? [])],
    explicitSuppliers: Boolean(record?.explicit_suppliers),
    suppliersPaused: Boolean(record?.suppliers_paused),
    canMaintain,
    blocker: record?.maintain ? null : blocker,
    pending: false,
  };
}

/** Set or update `Order::SetCampaignMaintain` for `city`; reverts cleanly if matching standing state. */
export function setCampaignMaintain(
  orders: readonly Order[],
  view: PlayerView,
  city: CityId,
  maintain: boolean,
  suppliers: CityId[] = [],
): Order[] {
  const rest = orders.filter((o) => !(o.type === 'SetCampaignMaintain' && o.city === city));
  const sorted = maintain ? [...new Set(suppliers)].sort((a, b) => a - b) : [];
  const record = view.campaigns?.find((c) => c.city === city);
  const standingMaintain = Boolean(record?.maintain);
  const standingSuppliers = [...(record?.reinforcing_cities ?? [])].sort((a, b) => a - b);
  const standingExplicit = Boolean(record?.explicit_suppliers);
  const sameSuppliers =
    sorted.length === standingSuppliers.length
    && sorted.every((id, i) => id === standingSuppliers[i])
    && (sorted.length > 0) === standingExplicit;
  if (maintain === standingMaintain && (!maintain || (sameSuppliers && !record?.suppliers_paused))) {
    return rest;
  }
  return [
    ...rest,
    {
      type: 'SetCampaignMaintain',
      city,
      maintain,
      ...(maintain && sorted.length > 0 ? { suppliers: sorted } : {}),
    },
  ];
}

/** Toggle `Maintain this force`: re-enabling after a pending disable restores standing suppliers and pause state. */
export function toggleCampaignMaintain(
  orders: readonly Order[],
  view: PlayerView,
  city: CityId,
  maintain: boolean,
): Order[] {
  const record = view.campaigns?.find((c) => c.city === city);
  const queued = orders.findLast(
    (o): o is Extract<Order, { type: 'SetCampaignMaintain' }> =>
      o.type === 'SetCampaignMaintain' && o.city === city,
  );
  if (maintain && record?.maintain && queued && !queued.maintain) {
    return orders.filter((o) => !(o.type === 'SetCampaignMaintain' && o.city === city));
  }
  const current = effectiveCampaignMaintain(view, orders, city);
  return setCampaignMaintain(orders, view, city, maintain, maintain ? current.suppliers : []);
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
  const base = pruneOrphanedCampaignMaintain(view, [
    ...orders.filter((o) => !(planned.has(o) && members.has(orderUnit(o) ?? -1))),
    ...leavers(view, orders),
  ]);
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

/**
 * After a page reload or a reconnect, the host hands back the list this seat last sent. After Ready that includes the
 * campaigns' orders, which would read as the player's own and take each member out of its campaign. They are the
 * campaigns' again only when planning without them gives the same orders; otherwise they stay the player's.
 * Returns whether any were.
 */
export async function restoreCampaignOrders(view: PlayerView, held: Order[]): Promise<boolean> {
  const joined = (id: UnitId) => {
    const set = held.findLast((o) => o.type === 'SetCampaign' && o.unit === id);
    return (set?.type === 'SetCampaign' ? set.city : view.units.find((u) => u.id === id)?.campaign ?? null) !== null;
  };
  const theirs = held.filter((o) => UNIT_ACTIONS.has(o.type) && !planned.has(o) && joined(orderUnit(o)!));
  if (!theirs.length) return false;
  const again = (await addCampaignOrders(view, held.filter((o) => !theirs.includes(o)))).filter((o) => planned.has(o));
  const texts = (orders: Order[]) => orders.map((o) => JSON.stringify(o)).sort().join();
  if (texts(theirs) !== texts(decodeOrders(again))) return false;
  for (const o of theirs) planned.add(o);
  return true;
}

/** Where a unit is headed: this turn's move, or with no order this turn, the march it is still on. */
export function headedFor(unit: UnitView, orders: readonly Order[]): Hex | null {
  const o = pendingUnitOrder(orders as Order[], unit.id);
  return o?.type === 'MoveUnit' || o?.type === 'MoveUnitPath' ? o.to : o ? null : unit.goto ?? null;
}

/** At War with this empire, or with war declared on it this turn. */
export function hostileOwner(view: PlayerView, orders: readonly Order[], owner: number): boolean {
  if (owner === view.me) return false;
  if (atWar(view, owner)) return true;
  const team = view.players.find((p) => p.id === owner)?.team;
  return team !== undefined && team !== view.team && warQueuedNow(view, orders as Order[], team);
}

/** At War with this city's owner, or with war declared on it this turn. */
export const hostileCity = (view: PlayerView, orders: readonly Order[], city: CityView): boolean => hostileOwner(view, orders, city.owner);

/** Own land units outside every campaign, headed for this city (a unit leaving a campaign this turn is not offered back). */
export function headedAt(view: PlayerView, orders: readonly Order[], city: CityView): UnitView[] {
  return view.units.filter((u) => u.owner === view.me && canJoinCampaign(u) && (u.campaign ?? null) === null
    && campaignOf(u, orders) === null && hexEq(headedFor(u, orders), city.pos));
}

/** Offers the player answered Not now: the city and the units it named. A unit sent there later asks again. */
export type DeclinedOffers = readonly { city: CityId; units: readonly UnitId[] }[];

export const offersDue = (view: PlayerView): boolean => view.turn >= CAMPAIGN_OFFER_TURN || view.research.era >= CAMPAIGN_OFFER_ERA;

export interface CampaignOffer {
  city: CityView;
  /** The units the offer would send: headed there, outside every campaign. */
  units: UnitView[];
  /** The campaign against this city already under way, which they would join. */
  joining: Campaign | null;
}

/**
 * The offer to start (or join) a campaign: 3 or more land units headed for one hostile city, or any unit headed for a
 * city a campaign already attacks. It never starts one by itself: only its Launch button does.
 */
export function campaignOffer(view: PlayerView, orders: readonly Order[], declined: DeclinedOffers, enabled = true): CampaignOffer | null {
  if (!enabled || view.finished || !offersDue(view)) return null;
  const open = campaignsOf(view, orders);
  for (const city of view.cities) {
    if (!hostileCity(view, orders, city)) continue;
    const units = headedAt(view, orders, city);
    const joining = open.find((c) => c.city === city.id) ?? null;
    if (units.length < (joining ? 1 : CAMPAIGN_OFFER_AT)) continue;
    const asked = new Set(declined.filter((d) => d.city === city.id).flatMap((d) => d.units));
    if (units.every((u) => asked.has(u.id))) continue;
    return { city, units, joining };
  }
  return null;
}

/**
 * The enemy city a unit could start or join a campaign against: only the one it is ordered at. A unit
 * elsewhere on the map is never offered a campaign it was not sent toward, so one stray click cannot hand it over.
 */
export function campaignChoiceFor(view: PlayerView, orders: readonly Order[], unit: UnitView): CityView | null {
  if (!canJoinCampaign(unit) || unit.owner !== view.me) return null;
  const to = headedFor(unit, orders);
  return (to && view.cities.find((c) => hexEq(c.pos, to) && hostileCity(view, orders, c))) ?? null;
}
