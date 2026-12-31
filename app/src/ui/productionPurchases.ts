import { isOccupied } from '../limitedWars';
import type { GameClient } from '../client';
import { BUILDING_STATS, buildingFamily, greatWorkRequirement, isNoGoldPlayer, itemKey, moveCost, RULES, sameItem, SIEGE_USES_IRON, UNIT_STATS, unitRequires } from '../data';
import { isAircraft } from '../airText';
import { canEnter } from '../diplomacy';
import { hexEq, neighbors, tileIndex } from '../hex';
import { isPurchase, orderUnit, pendingTile, queuedAircraftDisbands, UNIT_ACTIONS } from '../orders';
import { tilePriceTags } from '../map/buyTilePrices';
import { signedAmount } from './amountParts';
import type { Breakdown, BuildingKind, CityView, Order, OrderError, PlayerView, ProductionItem, ProductionOption, StockpileView, SupplyKind, UnitKind, UnitView } from '../types';
import { itemSupplyKinds, upgradeSupplyKinds } from '../resources';
import { COST, freeStock, inputShortage, materialShortage, shortKind } from '../stockpile';
import { isIndustryMode, worksInputs, worksTake } from '../industry';
import { withReserves } from '../reserves';
import { thousands } from '../score';

/** The refusal every other row shares once this city has a purchase pending. */
export const ONE_PURCHASE = 'One purchase per city per turn; cancel the current purchase first.';
const SPAWN_BLOCKER = 'No room for the new unit: move a unit away from the city';

const actionUnit = (order: Order) => UNIT_ACTIONS.has(order.type) ? orderUnit(order) : null;

function validDisbands(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[]): Set<number> {
  const disbanded = new Set<number>();
  if (!(view.players ?? []).find((p) => p.id === view.me)?.alive) return disbanded;
  const units = view.units ?? [];
  const acted = new Set<number>();
  orders.forEach((order, index) => {
    const unit = actionUnit(order);
    if (unit === null || !units.some((u) => u.id === unit && u.owner === view.me) || acted.has(unit)) return;
    // Core reserves the action even when that first order fails. An empty online error
    // cache is not validation: ownership and action conflicts must be checked here.
    acted.add(unit);
    if (order.type === 'DisbandUnit' && !errors.some((e) => e.index === index)) disbanded.add(unit);
  });
  return disbanded;
}

function disbandFreesSpawn(city: CityView, view: PlayerView, item: ProductionItem, disbanded: Set<number>): boolean {
  if (item.kind !== 'Unit' || isAircraft(item.unit) || !disbanded.size) return false;
  const military = UNIT_STATS[item.unit].military;
  const friendly = (owner: number) => view.players.find((p) => p.id === owner)?.team === view.team;
  // Match core can_spawn_at, using only visible occupancy.
  // Only a tile actually freed by a valid disband can invalidate the snapshot reason.
  return [city.pos, ...neighbors(city.pos)].some((pos) => {
    const tile = view.tiles[tileIndex(pos, view.width, view.height)];
    if (!tile?.visible || moveCost(tile.terrain) === null || !canEnter(view, item.unit, tile.owner)) return false;
    const units = view.units.filter((u) => hexEq(u.pos, pos));
    return units.some((u) => disbanded.has(u.id))
      && !view.cities.some((c) => hexEq(c.pos, pos) && !friendly(c.owner))
      && units.every((u) => disbanded.has(u.id) || (friendly(u.owner) && u.military !== military));
  });
}

/** How a purchase is priced: "The price is 200% of 54 Production: listed cost 60, −6 (Military Science: land units −10%). Banking takes 10% off." */
function priceSentence(percent: number, discount: number, production: Breakdown, pendingSettlers: number): string {
  const parts: [string, number][] = pendingSettlers ? [...production.parts, ['Settlers already queued to buy', pendingSettlers]] : production.parts;
  // Banking is the only source of the discount (core `buy_discount_percent`).
  const off = discount ? ` Banking takes ${discount}% off.` : '';
  const price = `The price is ${percent}% of ${thousands(production.total + pendingSettlers)} Production`;
  if (parts.length < 2) return `${price}.${off}`;
  // The first part is the listed cost; the rest add to it or take from it. "Repair (50%)" reads "Repair, 50%" inside the brackets.
  return `${price}: ${parts.map(([why, n], i) => (i === 0 ? `${why.charAt(0).toLowerCase()}${why.slice(1)} ${thousands(n)}` : `${signedAmount(n)}${thousands(Math.abs(n))} (${why.replace(/ \((.+)\)$/, ', $1').replace(/^Your /, 'your ')})`)).join(', ')}.${off}`;
}

const earlierSettlers = (orders: readonly Order[], errors: readonly OrderError[], before: number) => orders.slice(0, before)
  .filter((o, i) => o.type === 'BuyItem' && o.item.kind === 'Unit' && o.item.unit === 'Settler' && !errors.some((e) => e.index === i)).length;
const quotedBuyCost = (option: ProductionOption, orders: readonly Order[], errors: readonly OrderError[], before: number) => {
  const quote = option.buy_quote;
  if (!quote) return option.buy_cost;
  const prod = quote.production.total + quote.additional_settler_production * earlierSettlers(orders, errors, before);
  return Math.floor(prod * quote.gold_percent * (100 - (quote.discount_percent ?? 0)) / 10000);
};

type SpendOrder = Extract<Order, { type: 'UpgradeUnit' | 'UpgradeSiege' | 'UpgradeAircraft' | 'BuyItem' | 'BuyTile' }>;
const phase = (order: SpendOrder) => order.type === 'UpgradeUnit' || order.type === 'UpgradeSiege' ? 0
  : order.type === 'BuyItem' || order.type === 'BuyTile' ? 1 : 2;

/** "you have N", or, when queued orders already reserve part of the treasury, "N left after your queued orders". */
export const goldOnHand = (gold: number, view: PlayerView) => gold === view.economy.gold ? `you have ${thousands(gold)}` : `${thousands(gold)} left after your queued orders`;

/** The stockpiles once some of this turn's orders are paid for: `held` less what they spent, `set_aside` as their builds leave it. */
export type Stock = readonly StockpileView[];

const isConstructedItem = (item: ProductionItem): boolean =>
  item.kind === 'Building' || item.kind === 'Wonder' || item.kind === 'Improvement';

/** What an upgrade to `to` costs in materials: the view's own answer for `upgrade_to`, the exported table for an earlier step. */
const upgradeKinds = (unit: UnitView, view: PlayerView, to: UnitKind): readonly SupplyKind[] => {
  if (to !== unit.upgrade_to) return upgradeSupplyKinds(unit.kind, to, isIndustryMode(view));
  return unit.upgrade_supply_needs?.length ? unit.upgrade_supply_needs : unit.upgrade_need ? [unit.upgrade_need] : [];
};

/** The upgrade a unit can take from `stock` (core `rules::units::supplied_upgrade_plan`). */
export interface ResolvedUpgradePlan {
  to: UnitKind;
  steps: UnitKind[];
  cost: number | null;
  breakdown: Breakdown | null;
  /** The materials it costs, `COST` of each. */
  needs: readonly SupplyKind[];
  blocker: string | null;
  /** The newer unit the stockpiles can't pay for, and why. */
  heldBack: { to: UnitKind; need: SupplyKind; reason: string } | null;
}

export function resolveUpgradePlan(unit: UnitView, view: PlayerView, stock: Stock = view.stockpiles ?? []): ResolvedUpgradePlan | null {
  const newest = unit.upgrade_to ?? UNIT_STATS[unit.kind]?.upgradesTo;
  if (!newest) return null;
  const steps = unit.upgrade_steps?.length ? unit.upgrade_steps : [newest];
  const breakdown = unit.upgrade_breakdown ?? null;
  const noGold = isNoGoldPlayer(view, unit.owner);
  const cost = noGold ? unit.upgrade_cost ?? breakdown?.total ?? null : breakdown?.total ?? unit.upgrade_cost ?? null;
  const held = unit.upgrade_held_back;
  const plan: ResolvedUpgradePlan = {
    to: newest, steps, cost, breakdown, needs: upgradeKinds(unit, view, newest),
    // Orders only ever spend materials before an upgrade, so the core's own refusal always stands.
    blocker: unit.upgrade_supply_blocker ?? null,
    heldBack: held ? { to: held.to, need: held.supply_need ?? held.need, reason: held.reason } : null,
  };
  if (plan.blocker) return plan;
  const short = (to: UnitKind) => materialShortage(stock, upgradeKinds(unit, view, to));
  const reason = short(newest);
  if (!reason) return plan;
  // Earlier orders took the materials: the core then upgrades as far as what is left allows.
  const stepCosts = noGold ? steps.map(() => 0) : pricedSteps(breakdown, steps.length);
  for (let k = steps.length - 1; stepCosts && k >= 1; k--) {
    const to = steps[k - 1]!;
    if (short(to)) continue;
    const need = plan.needs.find((kind) => materialShortage(stock, [kind]))!;
    return {
      ...plan, to, steps: steps.slice(0, k), needs: upgradeKinds(unit, view, to),
      cost: noGold ? cost : stepCosts.slice(0, k).reduce((sum, v) => sum + v, 0),
      heldBack: { to: newest, need, reason },
    };
  }
  return { ...plan, blocker: reason };
}

/** The Gold of each step, when the breakdown opens every step with its base part (core `rules::units::step_price`). */
function pricedSteps(breakdown: Breakdown | null, steps: number): number[] | null {
  if (breakdown?.parts[0]?.[0] !== 'Base upgrade Gold') return null;
  const groups: number[] = [];
  for (const [label, value] of breakdown.parts) {
    if (label === 'Base upgrade Gold') groups.push(value);
    else groups[groups.length - 1]! += value;
  }
  return groups.length === steps ? groups : null;
}

/** Live upgrade target `unit` can legally upgrade into right now (tech, territory/city, Gold and materials), or null if blocked. */
export function eligibleUpgradeTarget(unit: UnitView, view: PlayerView, gold: number, stock?: Stock): UnitKind | null {
  const plan = resolveUpgradePlan(unit, view, stock);
  if (!plan || plan.blocker) return null;
  const tech = unitRequires(plan.to, isIndustryMode(view));
  if (tech && !view.research.known.includes(tech)) return null;
  const noGold = isNoGoldPlayer(view, unit.owner);
  const inOccupied = view.cities.some(
    (c) => c.owner === unit.owner
      && isOccupied(c)
      && ((c.pos.q === unit.pos.q && c.pos.r === unit.pos.r)
        || c.detail?.territory.some((h) => h.q === unit.pos.q && h.r === unit.pos.r)),
  );
  if (inOccupied) return null;
  const inOwnCity = view.cities.some((c) => c.owner === unit.owner && c.pos.q === unit.pos.q && c.pos.r === unit.pos.r);
  const inTerritory = view.tiles[tileIndex(unit.pos, view.width, view.height)]?.owner === view.me;
  if (!(noGold ? inOwnCity : inTerritory)) return null;
  if (noGold) return unit.upgrade_cost === null ? null : plan.to;
  return plan.cost !== null && gold >= plan.cost ? plan.to : null;
}

/** One change to a stockpile: `held` spent, or `aside` set aside (or given back) for a build. */
interface Move { phase: number; at: number; kind: SupplyKind; held: number; aside: number; by?: { city: number; item: ProductionItem } }

/** `stock` with `COST` of each kind in `back` no longer set aside. */
const givenBack = (stock: Stock, back: readonly SupplyKind[]): Stock =>
  back.length ? stock.map((s) => (back.includes(s.kind) ? { ...s, set_aside: Math.max(0, (s.set_aside ?? 0) - COST) } : s)) : stock;

/** `stock` with what `works` would take each turn added to what the standing works take (core `stockpile::claimed`). */
function withWorks(view: PlayerView, stock: Stock, works: readonly (ProductionItem | null)[]): Stock {
  const takes = works.map((item) => worksTake(item, view.research?.known ?? [], isIndustryMode(view)));
  // Each Haber–Bosch Plant stops 1 of the Steel that comes in, and Machines are made of Steel (core `stockpile::comes_in_beside`).
  const plants = works.filter((item) => item?.kind === 'Building' && item.building === 'HaberBoschPlant').length;
  const steel = (stock.find((s) => s.kind === 'Steel')?.comes_in ?? 0) - plants;
  return stock.map((s) => {
    const more = takes.reduce((n, take) => n + (take[s.kind] ?? 0), 0);
    const comesIn = plants && s.kind === 'Machines' ? Math.max(0, Math.min(s.comes_in ?? 0, steel)) : s.comes_in;
    return more || comesIn !== s.comes_in ? { ...s, works_take: (s.works_take ?? 0) + more, comes_in: comesIn } : s;
  });
}

/** Why `stock` can't start or buy `item`: a material it costs, or an input a new works lacks beside the `others` being built or bought. */
const itemShortage = (view: PlayerView, stock: Stock, item: ProductionItem | null, others: readonly (ProductionItem | null)[]): string | null =>
  materialShortage(stock, itemSupplyKinds(view, item)) ?? inputShortage(withWorks(view, stock, others), worksInputs(item, view.research?.known ?? [], isIndustryMode(view)));

/** One queued order this turn's Gold and materials pay for. */
export interface SpendEntry { order: SpendOrder; index: number; gold: number; supplies: readonly SupplyKind[] }

/** Core `rules/mod.rs::resolve_turn`: unit orders (including Siege and land upgrades), `cities::apply_city_orders` in
 * list order, then `air::resolve_ranged_phase` upgrades by plane id. Purchases, upgrades and Siege pay their materials
 * at once, and removing Siege gives its own back; a build sets its own aside when it starts and gives them back when the city switches away.
 * Prices come only from the core view's quotes, never from copied game rules. */
export function pendingSpend(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[] = []) {
  const rejected = new Set(errors.map((error) => error.index));
  const disbandedAircraft = queuedAircraftDisbands(view, orders, errors);
  const cities = view.cities ?? [];
  const units = view.units ?? [];
  const industry = isIndustryMode(view);
  const rank = (order: SpendOrder, index: number): [number, number] => [phase(order), order.type === 'UpgradeAircraft' ? order.plane : index];
  const earlier = (ap: number, an: number, bp: number, bn: number) => ap < bp || (ap === bp && an < bn);

  let rows: Stock = view.stockpiles ?? [];
  const moves: Move[] = [];
  const pay = (order: SpendOrder, index: number, kinds: readonly SupplyKind[]) => {
    const [p, at] = rank(order, index);
    for (const kind of kinds) moves.push({ phase: p, at, kind, held: -COST, aside: 0 });
  };
  /** The stockpiles after the moves that `counts` picks. */
  const stockAfter = (counts: (m: Move) => boolean = () => true): StockpileView[] => {
    const held = new Map<SupplyKind, number>(), aside = new Map<SupplyKind, number>(), by = new Map<SupplyKind, NonNullable<StockpileView['set_aside_by']>>();
    for (const m of moves) {
      if (!counts(m)) continue;
      held.set(m.kind, (held.get(m.kind) ?? 0) + m.held);
      aside.set(m.kind, (aside.get(m.kind) ?? 0) + m.aside);
      if (m.by) {
        const before = by.get(m.kind) ?? rows.find((s) => s.kind === m.kind)?.set_aside_by ?? [];
        by.set(m.kind, m.aside > 0 ? [...before, m.by] : before.filter((b) => b.city !== m.by!.city));
      }
    }
    return rows.map((s) => (held.get(s.kind) || by.has(s.kind)
      ? { ...s, held: s.held + (held.get(s.kind) ?? 0), set_aside: Math.max(0, (s.set_aside ?? 0) + (aside.get(s.kind) ?? 0)), ...(by.has(s.kind) ? { set_aside_by: by.get(s.kind) } : {}) } : s));
  };
  const stockBefore = (p: number, at: number) => stockAfter((m) => earlier(m.phase, m.at, p, at));

  // Unit orders, one per unit, in list order. An upgrade goes as far as what the earlier ones leave allows.
  let remaining = view.economy?.gold ?? 0;
  const entries: SpendEntry[] = [];
  const affordableSpend = new Set<number>();
  const disbandedUnits = validDisbands(view, orders, errors);
  const acted = new Set<number>();
  orders.forEach((order, i) => {
    const uid = actionUnit(order);
    const unit = uid === null ? undefined : units.find((u) => u.id === uid && u.owner === view.me);
    if (unit) {
      if (acted.has(unit.id)) return;
      acted.add(unit.id);
    }
    if (order.type === 'RemoveSiege' && unit?.siege && !rejected.has(i)) {
      for (const kind of siegeSupplyKinds(view)) moves.push({ phase: 0, at: i, kind, held: COST, aside: 0 });
    }
    if (rejected.has(i) || (order.type !== 'UpgradeUnit' && order.type !== 'UpgradeSiege')) return;
    let gold: number, supplies: readonly SupplyKind[];
    if (order.type === 'UpgradeUnit') {
      const plan = unit ? resolveUpgradePlan(unit, view, stockBefore(0, i)) : null;
      if (plan?.blocker) return;
      gold = plan?.cost ?? 0;
      supplies = plan?.needs ?? [];
    } else {
      gold = unit?.siege_offer?.price.total ?? 0;
      supplies = siegeSupplyKinds(view);
    }
    if (gold > remaining || materialShortage(stockBefore(0, i), supplies)) return;
    remaining -= gold;
    entries.push({ order, index: i, gold, supplies });
    pay(order, i, supplies);
  });

  // Purchases and aircraft upgrades against the treasury the unit orders leave. Air validation checks the starting
  // treasury; at resolution it runs after city spending, so a later unaffordable order reserves nothing.
  const quoteLate = (order: Extract<SpendOrder, { type: 'BuyItem' | 'BuyTile' | 'UpgradeAircraft' }>, index: number): Pick<SpendEntry, 'gold' | 'supplies'> => {
    if (order.type === 'UpgradeAircraft') {
      const plane = view.aircraft?.find((a) => a.id === order.plane);
      const option = plane?.upgrade_options?.find((o) => (order.to ? o.via === order.to : true));
      return { gold: option?.cost ?? plane?.upgrade_cost ?? 0, supplies: plane && option ? upgradeSupplyKinds(plane.kind, option.to, industry) : [] };
    }
    if (order.type === 'BuyTile') return { gold: cities.find((c) => c.id === order.city)?.detail?.buyable_tiles.find((b) => hexEq(b.tile, order.tile))?.price ?? 0, supplies: [] };
    const option = cities.find((c) => c.id === order.city)?.detail?.options.find((o) => sameItem(o.item, order.item));
    return { gold: option ? quotedBuyCost(option, orders, errors, index) ?? 0 : 0, supplies: itemSupplyKinds(view, order.item) };
  };
  /** Pays for a purchase or an aircraft upgrade, unless the Gold or the materials left are short. `finishes`: it buys the city's build in progress, which gives back what it set aside. */
  const payLate = (order: Extract<SpendOrder, { type: 'BuyItem' | 'BuyTile' | 'UpgradeAircraft' }>, index: number, finishes = false) => {
    const entry: SpendEntry = { order, index, ...quoteLate(order, index) };
    const left = givenBack(stockAfter(), finishes ? entry.supplies : []);
    if (entry.gold > remaining || (order.type === 'BuyItem' ? itemShortage(view, left, order.item, otherWorks(finishes ? order.city : null)) : materialShortage(left, entry.supplies))) return;
    remaining -= entry.gold;
    affordableSpend.add(index);
    entries.push(entry);
    pay(order, index, entry.supplies);
  };

  // Replay each owned city's effective active build and queue tail in city-order sequence
  // (core `rules/cities.rs`): buying the active building, wonder or improvement finishes it
  // immediately and advances the queue to the first startable item.
  const effectiveProducing = new Map<number, ProductionItem | null>();
  /** What is being built outside city `except`, and what is bought: new works count what these take. */
  const otherWorks = (except: number | null): (ProductionItem | null)[] => [
    ...[...effectiveProducing].flatMap(([id, item]) => (id === except ? [] : [item])),
    ...entries.flatMap(({ order }) => (order.type === 'BuyItem' ? [order.item] : [])),
  ];
  const effectiveQueue = new Map<number, ProductionItem[]>();
  const effectiveAutomation = new Map<number, string | null>();
  const effectiveAutoQueued = new Map<number, ProductionItem | null>();
  const cityById = new Map<number, CityView>();
  const runningBuildings = new Map<number, Set<BuildingKind>>();
  const runningFactories = new Set(view.industry?.factory_cities ?? []);
  const boughtBuildingsInCity = new Set<number>();
  for (const c of cities) {
    if (c.owner !== view.me || !c.detail) continue;
    cityById.set(c.id, c);
    effectiveProducing.set(c.id, c.detail.producing ?? null);
    effectiveQueue.set(c.id, [...(c.detail.production_queue ?? [])]);
    effectiveAutomation.set(c.id, c.detail.build_automation ?? null);
    effectiveAutoQueued.set(c.id, c.detail.auto_queued ?? null);
    runningBuildings.set(c.id, new Set(c.detail.buildings ?? []));
  }
  const buildingSatisfies = (built: BuildingKind, required: BuildingKind): boolean => {
    for (let b: BuildingKind | undefined = built; b; b = BUILDING_STATS[b]?.predecessor) {
      if (b === required) return true;
    }
    return false;
  };
  const hasBuilding = (cityId: number, required: BuildingKind): boolean =>
    [...(runningBuildings.get(cityId) ?? [])].some((b) => buildingSatisfies(b, required));
  const installBuilding = (cityId: number, building: BuildingKind) => {
    const set = runningBuildings.get(cityId);
    if (building === 'UpgradeWalls' || !set) return;
    const family = buildingFamily(building);
    for (const existing of [...set]) {
      if (buildingFamily(existing) === family) set.delete(existing);
    }
    set.add(building);
    boughtBuildingsInCity.add(cityId);
  };
  /** Points a city at its next build. False, changing nothing, when the materials are short; the old build gives its own back. */
  const switchCityBuild = (cityId: number, nextItem: ProductionItem | null, at: number): boolean => {
    const prev = effectiveProducing.get(cityId) ?? null;
    if (sameItem(prev, nextItem)) return true;
    if (itemShortage(view, givenBack(stockAfter(), itemSupplyKinds(view, prev)), nextItem, otherWorks(cityId))) return false;
    for (const kind of itemSupplyKinds(view, prev)) moves.push({ phase: 1, at, kind, held: 0, aside: -COST, by: { city: cityId, item: prev! } });
    for (const kind of itemSupplyKinds(view, nextItem)) moves.push({ phase: 1, at, kind, held: 0, aside: COST, by: { city: cityId, item: nextItem! } });
    effectiveProducing.set(cityId, nextItem);
    return true;
  };
  const canStartQueued = (c: CityView, item: ProductionItem, at: number): boolean => {
    const opt = c.detail?.options.find((o) => sameItem(o.item, item));
    if (!opt && !boughtBuildingsInCity.has(c.id)) return false;
    const rawNoRoom = opt
      ? Boolean(opt.no_room)
      : item.kind === 'Unit' && Boolean(c.detail?.options.some((o) => {
          if (o.item.kind !== 'Unit' || !o.no_room) return false;
          const air = isAircraft(item.unit);
          return isAircraft(o.item.unit) === air && (air || UNIT_STATS[o.item.unit].military === UNIT_STATS[item.unit].military);
        }));
    if (rawNoRoom && !disbandFreesSpawn(c, view, item, disbandedUnits)) return false;
    if (item.kind === 'Building' || item.kind === 'Wonder') {
      const b = item.building;
      if (b === 'UpgradeWalls') {
        if (!c.walls && !hasBuilding(c.id, 'Walls')) return false;
      } else {
        if (hasBuilding(c.id, b)) return false;
        const pred = BUILDING_STATS[b].predecessor;
        if (pred && !runningBuildings.get(c.id)?.has(pred)) return false;
        if (b === 'FertilizerWorks' && !hasBuilding(c.id, 'Mill')) return false;
        if (b === 'HaberBoschPlant' && !runningFactories.has(c.id)) return false;
        const minPop = b === 'Forge' && industry ? 3 : (BUILDING_STATS[b].minPopulation ?? 0);
        if (c.population < minPop) return false;
        const gw = greatWorkRequirement(b);
        if (gw) {
          const [req, count] = gw;
          if (!hasBuilding(c.id, req)) return false;
          if ([...runningBuildings.keys()].filter((id) => hasBuilding(id, req)).length < count) return false;
        }
      }
    } else if (item.kind === 'Unit') {
      if (item.unit === 'Settler' && c.population < 2) return false;
    }
    const kinds = itemSupplyKinds(view, item);
    if (item.kind === 'Unit' && kinds.includes('Machines') && !runningFactories.has(c.id)) return false;
    return !itemShortage(view, stockAfter((m) => m.phase === 0 || (m.phase === 1 && m.at <= at)), item, otherWorks(c.id));
  };
  orders.forEach((o, i) => {
    if (rejected.has(i)) return;
    if (o.type === 'SetReserve') rows = rows.map((s) => s.kind === o.kind ? { ...s, keep: o.keep } : s);
    if (o.type === 'BuyItem' || o.type === 'BuyTile') {
      const finishes = o.type === 'BuyItem' && isConstructedItem(o.item) && sameItem(effectiveProducing.get(o.city) ?? null, o.item);
      payLate(o, i, finishes);
    }
    if (!('city' in o) || typeof o.city !== 'number' || !effectiveProducing.has(o.city)) return;
    if (o.type === 'SetProduction') {
      if (!switchCityBuild(o.city, o.item, i)) return;
      effectiveAutoQueued.set(o.city, null);
      effectiveQueue.set(o.city, []);
    } else if (o.type === 'SetProductionQueue') {
      if (!switchCityBuild(o.city, o.queue[0] ?? null, i)) return;
      effectiveAutoQueued.set(o.city, null);
      effectiveQueue.set(o.city, o.queue.slice(1));
    } else if (o.type === 'SetCityAutomation') {
      const nextFocus = o.focus ?? null;
      const tail = effectiveQueue.get(o.city) ?? [];
      if ((effectiveAutomation.get(o.city) ?? null) !== nextFocus) {
        const aq = effectiveAutoQueued.get(o.city) ?? null;
        if (aq && tail.length > 0 && sameItem(tail[tail.length - 1]!, aq)) tail.pop();
        effectiveAutoQueued.set(o.city, null);
      }
      effectiveAutomation.set(o.city, nextFocus);
      if (nextFocus && o.picked) {
        effectiveAutoQueued.set(o.city, tail.length > 0 && sameItem(tail[tail.length - 1]!, o.picked) ? o.picked : null);
      }
    } else if (o.type === 'BuyItem' && affordableSpend.has(i)) {
      const c = cityById.get(o.city)!;
      if (o.item.kind === 'Building' || o.item.kind === 'Wonder') installBuilding(c.id, o.item.building);
      if (o.item.kind === 'Building' && o.item.building === 'Factory' && !c.detail?.resistance
        && !isOccupied(c)) runningFactories.add(c.id);
      if (!isConstructedItem(o.item)) return;
      const wasActive = sameItem(effectiveProducing.get(o.city) ?? null, o.item);
      const tail = effectiveQueue.get(o.city) ?? [];
      if (o.item.kind === 'Building' && o.item.building === 'UpgradeWalls') {
        const idx = wasActive ? -1 : tail.findIndex((q) => sameItem(q, o.item));
        if (idx >= 0) tail.splice(idx, 1);
      } else {
        for (let j = tail.length - 1; j >= 0; j--) {
          if (sameItem(tail[j]!, o.item)) tail.splice(j, 1);
        }
      }
      if (!wasActive) return;
      switchCityBuild(o.city, null, i);
      const nextIdx = tail.findIndex((q) => canStartQueued(c, q, i));
      if (nextIdx < 0) return;
      const [nextItem] = tail.splice(nextIdx, 1);
      if (sameItem(effectiveAutoQueued.get(o.city) ?? null, nextItem!)) effectiveAutoQueued.set(o.city, null);
      switchCityBuild(o.city, nextItem!, i);
    }
  });
  orders.flatMap((order, index) => (!rejected.has(index) && order.type === 'UpgradeAircraft' ? [{ order, index }] : []))
    .sort((a, b) => a.order.plane - b.order.plane || a.index - b.index)
    .forEach(({ order, index }) => payLate(order, index));

  const gold = remaining;
  rows = withReserves(view, orders, rejected);
  const stock = stockAfter();
  /** Gold and stockpiles when this action pays, after the queued ones that pay first. */
  const before = (order: SpendOrder, index = orders.length) => {
    const [p, at] = rank(order, index);
    return {
      gold: (view.economy?.gold ?? 0) - entries.reduce((n, entry) => earlier(...rank(entry.order, entry.index), p, at) ? n + entry.gold : n, 0),
      stock: stockBefore(p, at),
    };
  };
  /** Spendable if this action is added now; an already selected action gets its own Gold and materials back. */
  const available = (order: SpendOrder, index = orders.length): { gold: number; stock: StockpileView[] } => {
    const own = entries.find((entry) => entry.index === index && entry.order.type === order.type);
    const unitOrder = order.type === 'UpgradeUnit' || order.type === 'UpgradeSiege';
    if (own) {
      const [p, at] = rank(own.order, own.index);
      return { gold: gold + own.gold, stock: unitOrder ? stockBefore(p, at) : stockAfter((m) => m.phase !== p || m.at !== at || m.held === 0) };
    }
    if (!unitOrder) return { gold, stock };
    // Dispatching via `setUnitOrder` replaces the unit's own queued action, so quote the queue without it.
    if (orders.some((o) => actionUnit(o) === order.unit)) {
      const kept = orders.map((o, i) => ({ o, i })).filter(({ o }) => actionUnit(o) !== order.unit);
      return pendingSpend(view, kept.map(({ o }) => o), errors.flatMap((e) => {
        const at = kept.findIndex(({ i }) => i === e.index);
        return at < 0 ? [] : [{ ...e, index: at }];
      })).available(order, kept.length);
    }
    // Unit orders pay first: they can't use what a later city order gives back, and shouldn't take what one already claims.
    const then = stockBefore(0, orders.length);
    return { gold, stock: then.map((s, i) => (freeStock(s) <= freeStock(stock[i]!) ? s : stock[i]!)) };
  };
  return { gold, stock, entries, before, available, disbandedAircraft, effectiveProducing, otherWorks };
}
export type PendingSpend = ReturnType<typeof pendingSpend>;

/** Free Steel that would feed a Factory if the player let buildings use all of it. */
export function keptSteel(view: PlayerView, pending: PendingSpend, city: CityView) {
  const steel = withWorks(view, pending.stock, pending.otherWorks(city.id)).find((s) => s.kind === 'Steel');
  return steel && steel.keep > 0 && !inputShortage([{ ...steel, keep: 0 }], ['Steel']) ? steel : null;
}

/** What Siege costs in materials (core `industry::siege_supply_kind`). */
export const siegeSupplyKinds = (view: Pick<PlayerView, 'industry' | 'rule_experiments'>): readonly SupplyKind[] =>
  !SIEGE_USES_IRON ? [] : isIndustryMode(view) ? ['Steel'] : ['Iron'];

/**
 * Why `city` can't pay for `option` in materials once this turn's queued orders are counted. The core's own `base`
 * refusal stands word for word unless an order changed what is free. `credit`: how much of each material the city
 * would get back, before and after the orders.
 */
function liveShortage(view: PlayerView, city: CityView, option: ProductionOption, pending: PendingSpend, base: string | null, credit: { start: ProductionItem | null; now: ProductionItem | null }): string | null {
  // "Needs a working Factory" and other refusals about this city, not the stockpiles.
  if (base && !shortKind(base)) return base;
  const kinds = option.supply_needs?.length ? option.supply_needs : itemSupplyKinds(view, option.item);
  const inputs = worksInputs(option.item, view.research?.known ?? [], isIndustryMode(view));
  const start = itemSupplyKinds(view, credit.start), now = itemSupplyKinds(view, credit.now);
  const given = (stock: Stock, back: readonly SupplyKind[]) => stock.filter((s) => kinds.includes(s.kind) || inputs.includes(s.kind)).map((s) => ({
    ...s,
    set_aside: Math.max(0, (s.set_aside ?? 0) - (back.includes(s.kind) ? COST : 0)),
  }));
  const building = view.cities.flatMap((c) => (c.owner !== view.me || (credit.start && c.id === city.id) ? [] : [c.detail?.producing ?? null]));
  const before = given(withWorks(view, view.stockpiles ?? [], building), start);
  const after = given(withWorks(view, pending.stock, pending.otherWorks(credit.now ? city.id : null)), now);
  if (after.every((s, i) => s.keep === before[i]!.keep && freeStock(s) === freeStock(before[i]!) && s.works_take === before[i]!.works_take && s.comes_in === before[i]!.comes_in)) return base;
  return materialShortage(after, kinds) ?? inputShortage(after, inputs);
}

/**
 * Live material shortage for starting `option` in `city` this turn, counting queued builds, purchases, upgrades and
 * Siege. The build it replaces gives its own materials back.
 */
export function liveResourceBlocker(view: PlayerView, city: CityView, option: ProductionOption, pending: PendingSpend): string | null {
  return liveShortage(view, city, option, pending, option.resource_blocker ?? null, { start: city.detail?.producing ?? null, now: pending.effectiveProducing.get(city.id) ?? null });
}

/**
 * The Gold left once this turn's purchases are paid. Core pays unit and Siege upgrades and city
 * purchases before Byzantium's Buy a city and Gold gifts; aircraft upgrades come after both.
 */
export function goldAfterPurchases(view: PlayerView, orders: readonly Order[], errors: OrderError[] = []): number {
  const paid = pendingSpend(view, [...orders], errors).entries.filter((entry) => phase(entry.order) < 2);
  return view.economy.gold - paid.reduce((n, entry) => n + entry.gold, 0);
}

/** Recomputed only when the view or pending orders change, never by tooltip/UI renders. */
export function purchasePreviews(client: GameClient | null, city: CityView, view: PlayerView, orders: Order[], errors: OrderError[]) {
  const purchase = orders.find((o) => isPurchase(o, city.id));
  const buying = purchase?.type === 'BuyItem' ? purchase : undefined;
  const local = client?.kind === 'remote' ? null : client;
  let pendingErrors = errors;
  if (local && city.detail) {
    try { pendingErrors = local.validate(view.me, orders); } catch { pendingErrors = errors; }
  }
  const disbanded = client?.kind === 'remote' ? validDisbands(view, orders, pendingErrors) : new Set<number>();
  const price = (option: ProductionOption, before: number) => quotedBuyCost(option, orders, pendingErrors, before);
  const spend = pendingSpend(view, orders, pendingErrors);
  const disbandingHere = spend.disbandedAircraft.filter((aircraft) => aircraft.city === city.id).length;
  const basedHere = (view.aircraft ?? []).filter((aircraft) => aircraft.city === city.id).length;
  const hangarCap = view.research.known.includes('StealthTechnology') ? 3 : RULES.airBaseCap;
  const slotFreed = disbandingHere > 0 && basedHere - disbandingHere < hangarCap;
  const options = new Map((city.detail?.options ?? []).map((o) => {
    const selected = buying?.type === 'BuyItem' && sameItem(buying.item, o.item);
    const candidate: Order[] = selected ? orders : [...orders.filter((ord) => !isPurchase(ord, city.id)), { type: 'BuyItem', city: city.id, item: o.item }];
    const index = selected ? orders.indexOf(buying!) : candidate.length - 1;
    const before = selected ? index : orders.length;
    const cost = price(o, before);
    let viewBlocker = o.buy_blocker?.startsWith('Not enough Gold:')
      || (o.buy_blocker === SPAWN_BLOCKER && disbandFreesSpawn(city, view, o.item, disbanded)) ? null : o.buy_blocker;
    const buy = selected ? buying! : { type: 'BuyItem' as const, city: city.id, item: o.item };
    if (!local) {
      const air = o.item.kind === 'Unit' && isAircraft(o.item.unit);
      const hangarFreed = air && o.buy_block === 'no_spawn_tile' && slotFreed;
      const selectedOwnBuy = selected && spend.entries.some((e) => e.index === index && e.order.type === 'BuyItem');
      if (hangarFreed || !viewBlocker || o.buy_block === 'resource') {
        // Buying a building in progress uses what it set aside; a bought unit leaves the build in progress alone.
        const building = (item: ProductionItem | null | undefined) => (item && o.item.kind !== 'Unit' && sameItem(item, o.item) ? item : null);
        // A selected purchase already paid against the setting in force at its place in the list.
        viewBlocker = selectedOwnBuy ? null : liveShortage(view, city, o, spend, o.buy_block === 'resource' ? o.buy_blocker ?? null : hangarFreed ? o.resource_blocker ?? null : null, {
          start: building(city.detail?.producing), now: building(spend.effectiveProducing.get(city.id)),
        });
      }
    }
    const gold = spend.available(buy, before).gold;
    const reason = purchase && !selected ? ONE_PURCHASE
      : cost !== null && cost > gold ? `Costs ${thousands(cost)} Gold. You have ${thousands(gold)}.`
      : local ? local.validate(view.me, candidate).find((e) => e.index === index)?.message ?? null
      : (selected ? pendingErrors.find((e) => e.index === index)?.message : null) ?? viewBlocker
        ?? (cost === null ? (o.item.kind === 'Building' && o.item.building === 'WallsOfConstantinople' ? "The Walls of Constantinople can't be bought." : "World wonders can't be bought.") : cost > gold ? `Costs ${thousands(cost)} Gold. You have ${thousands(gold)}.` : null);
    const quote = o.buy_quote;
    const extra = quote ? quote.additional_settler_production * earlierSettlers(orders, pendingErrors, before) : 0;
    const breakdown = quote ? priceSentence(quote.gold_percent, quote.discount_percent ?? 0, quote.production, extra) : '';
    // `gold`: the treasury this purchase is paid from (after earlier queued purchases and upgrades).
    return [itemKey(o.item), { cost, reason, selected, breakdown, gold }] as const;
  }));
  return { options, gold: spend.gold, buying };
}

/**
 * The map's price tags and the city's "Buy a tile" row: each buyable tile with its price, the queued tile, and why this city
 * can buy none. A tag is payable from the treasury less every other queued spend; the city's own queued tile would be
 * replaced, so its Gold counts as free. An item queued here blocks the control instead (`other`).
 */
export function tilePurchasePreview(city: CityView, view: PlayerView, orders: Order[], errors: OrderError[]) {
  const d = city.detail;
  const queued = pendingTile(orders, city.id);
  const spend = pendingSpend(view, orders, errors);
  const own = spend.entries.find((entry) => isPurchase(entry.order, city.id));
  // A queued tile replaces itself, but never an item purchase (the control refuses until that is cancelled).
  const funds = spend.gold + (own?.order.type === 'BuyTile' ? own.gold : 0);
  const blocker = d?.buy_tile_blocker || null;
  const tags = d && !blocker ? tilePriceTags(d.buyable_tiles, funds, queued?.tile ?? null) : [];
  const price = queued ? tags.find((t) => t.queued)?.price ?? null : null;
  const other = orders.find((o) => isPurchase(o, city.id) && o.type !== 'BuyTile');
  const error = queued ? errors.find((e) => orders[e.index] === queued)?.message ?? null : null;
  const cheapest = tags.length ? Math.min(...tags.map((t) => t.price)) : null;
  const goldBefore = queued ? spend.before(queued, orders.indexOf(queued)).gold : funds;
  return { tags, queued, price, funds, goldBefore, blocker, other, error, cheapest };
}
