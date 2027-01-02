import { isOccupied } from '../limitedWars';
import { missionsLaid } from '../missions/model';
import type { GameClient } from '../client';
import { BUILDING_STATS, buildingFamily, greatWorkRequirement, isNoGoldPlayer, industryProduct, waitsUnderAttack, itemKey, RULES, sameItem, SIEGE_USES_IRON, UNIT_STATS, unitRequires, unitsMade } from '../data';
import { isAircraft } from '../airText';
import { hexEq, tileIndex } from '../hex';
import { hireGold } from '../hire';
import { isPurchase, orderUnit, pendingTile, queuedAircraftDisbands, UNIT_ACTIONS } from '../orders';
import { tilePriceTags } from '../map/buyTilePrices';
import { signedAmount } from './amountParts';
import type { Breakdown, BuildingKind, CityView, Cost, Order, OrderError, PlanCity, PlayerView, ProductionItem, ProductionOption, QueuedBuild, StockpileView, SupplyKind, UnitKind, UnitView } from '../types';
import { itemCosts, upgradeCosts } from '../resources';
import { SMALL_COST, amountOf, freeStock, materialShortage, pendingOutgoingResources, sayPromised, shortKind, shortageNow, shortageText } from '../stockpile';
import { isIndustryMode } from '../industry';
import { freeGold, promisedGold, promisedResources } from '../deals';
import { promisedNow, purchaseCost, ruleSale, sellingNow, stockForecast } from '../market';
import { thousands } from '../score';

/** The refusal every other row shares once this city has a purchase pending. */
export const ONE_PURCHASE = 'One purchase per city per turn; cancel the current purchase first.';

const PLANT: ProductionItem = { kind: 'Building', building: 'HaberBoschPlant' };
const actionUnit = (order: Order) => UNIT_ACTIONS.has(order.type) ? orderUnit(order) : null;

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

type SpendOrder = Extract<Order, { type: 'UpgradeUnit' | 'UpgradeSiege' | 'UpgradeAircraft' | 'BuyItem' | 'BuyTile' | 'MarketBuy' | 'HireUnit' }>;
type LateOrder = Exclude<SpendOrder, { type: 'UpgradeUnit' | 'UpgradeSiege' }>;
const phase = (order: SpendOrder) => order.type === 'UpgradeUnit' || order.type === 'UpgradeSiege' ? 0
  : order.type === 'HireUnit' ? 2 : order.type === 'UpgradeAircraft' ? 3 : 1;

/** "you have N", or, when queued orders already reserve part of the treasury, "N left after your queued orders". */
export const goldOnHand = (gold: number, view: PlayerView) => gold === view.economy.gold ? `you have ${thousands(gold)}` : `${thousands(gold)} left after your queued orders`;

/** The stockpiles once some of this turn's orders are paid for: `held` less what they spent, `set_aside` as their builds leave it. */
export type Stock = readonly StockpileView[];

const isConstructedItem = (item: ProductionItem): boolean =>
  item.kind === 'Building' || item.kind === 'Wonder' || item.kind === 'Improvement';

/** What an upgrade to `to` costs in materials: the view's own answer for `upgrade_to`, the exported table for an earlier step. */
const upgradeNeeds = (unit: UnitView, view: PlayerView, to: UnitKind): readonly Cost[] => {
  if (to !== unit.upgrade_to) return upgradeCosts(unit.kind, to, isIndustryMode(view));
  return unit.upgrade_supply_needs?.length ? unit.upgrade_supply_needs : unit.upgrade_need ? [{ kind: unit.upgrade_need, amount: SMALL_COST }] : [];
};

/** The upgrade a unit can take from `stock` (core `rules::units::supplied_upgrade_plan`). */
export interface ResolvedUpgradePlan {
  to: UnitKind;
  steps: UnitKind[];
  cost: number | null;
  breakdown: Breakdown | null;
  /** What it costs in materials. */
  needs: readonly Cost[];
  blocker: string | null;
  /** The newer unit the stockpiles can't pay for, and why. */
  heldBack: { to: UnitKind; need: SupplyKind; amount: number; reason: string } | null;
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
    to: newest, steps, cost, breakdown, needs: upgradeNeeds(unit, view, newest),
    blocker: unit.upgrade_supply_blocker ?? null,
    heldBack: null,
  };
  if (held) {
    const need = held.supply_need ?? held.need;
    const amount = amountOf(upgradeNeeds(unit, view, held.to), need);
    plan.heldBack = { to: held.to, need, amount, reason: shortageNow(held.reason, view, stock, [{ kind: need, amount }]) ?? held.reason };
  }
  // The order names no target: the engine picks it from all it has at that step, also what later orders are to pay with.
  const has = stock.map((s) => (s.promised ? { ...s, held: s.held + s.promised, promised: undefined } : s));
  const needsOf = (to: UnitKind) => upgradeNeeds(unit, view, to), short = (to: UnitKind) => materialShortage(has, needsOf(to));
  const free = (rows: Stock, kind: SupplyKind) => { const row = rows.find((s) => s.kind === kind); return row ? freeStock(row) : 0; };
  // The view has already ruled out what it blocks and every newer unit. Only material an earlier order gave back (Siege removed) changes that.
  const gained = (to: UnitKind) => needsOf(to).some((c) => free(has, c.kind) > free(view.stockpiles ?? [], c.kind));
  const payable = (to: UnitKind) => !short(to) && ((!plan.blocker && steps.includes(to)) || gained(to));
  // Every researched step with its price, from the core, also those the stock could not pay for when the turn began.
  const line = unit.upgrade_full_plan ?? { to: newest, steps, breakdown };
  const stepCosts = noGold ? line.steps.map(() => 0) : pricedSteps(line.breakdown, line.steps.length);
  for (let k = line.steps.length; k >= 1; k--) {
    const to = line.steps[k - 1]!;
    if (!payable(to)) continue;
    const needs = needsOf(to), blocker = materialShortage(stock, needs);
    if (to === newest && !plan.blocker) return { ...plan, blocker };
    if (!stepCosts) break;
    const need = needsOf(line.to).find((c) => materialShortage(has, [c]));
    return {
      to, steps: line.steps.slice(0, k), breakdown: line.breakdown, needs, blocker,
      cost: noGold ? cost : stepCosts.slice(0, k).reduce((sum, v) => sum + v, 0),
      heldBack: k < line.steps.length && need ? { to: line.to, need: need.kind, amount: need.amount, reason: materialShortage(stock, [need])! } : null,
    };
  }
  return { ...plan, blocker: plan.blocker ? shortageNow(plan.blocker, view, stock, plan.needs) : materialShortage(stock, plan.needs) };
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
  if (noGold) return inOwnCity && (unit.upgrade_cost !== null || unit.upgrade_supply_blocker) ? plan.to : null;
  return plan.cost !== null && gold >= plan.cost ? plan.to : null;
}

/** One change to a stockpile: `held` spent, or `aside` set aside (or given back) for a build. */
interface Move { phase: number; at: number; kind: SupplyKind; held: number; aside: number; by?: { city: number; item: ProductionItem } }

/** `stock` with `back` no longer set aside. */
const givenBack = (stock: Stock, back: readonly Cost[]): Stock =>
  back.length ? stock.map((s) => (amountOf(back, s.kind) ? { ...s, set_aside: Math.max(0, (s.set_aside ?? 0) - amountOf(back, s.kind)) } : s)) : stock;

/** Why `stock` can't start or buy `item`: a material it costs. */
const itemShortage = (view: PlayerView, stock: Stock, item: ProductionItem | null): string | null => materialShortage(stock, itemCosts(view, item));

/** One queued order this turn's Gold and materials pay for. */
export interface SpendEntry { order: SpendOrder; index: number; gold: number; supplies: readonly Cost[] }

/** Core `rules/mod.rs::resolve_turn`: unit orders (including Siege and land upgrades), `cities::apply_city_orders` in
 * list order, then soldiers for hire (`hire::reserve_orders`), then `air::resolve_ranged_phase` upgrades by plane id. Purchases, upgrades and Siege pay their materials
 * at once, and removing Siege gives its own back; a build sets its own aside when it starts and gives them back when the city switches away.
 * Prices come only from the core view's quotes, never from copied game rules. */
export function pendingSpend(began: PlayerView, orders: readonly Order[], errors: readonly OrderError[] = []) {
  // A mission begun this turn brings its landmark's quote with it. What each city makes now is still the turn's start.
  const view = missionsLaid(began, orders), standing = new Map((began.cities ?? []).map((c) => [c.id, c.detail]));
  const rejected = new Set(errors.map((error) => error.index));
  const disbandedAircraft = queuedAircraftDisbands(view, orders, errors);
  const cities = view.cities ?? [];
  const units = view.units ?? [];
  const industry = isIndustryMode(view);
  const rank = (order: SpendOrder, index: number): [number, number] => [phase(order), order.type === 'UpgradeAircraft' ? order.plane : index];
  const earlier = (ap: number, an: number, bp: number, bn: number) => ap < bp || (ap === bp && an < bn);

  const rows: Stock = view.stockpiles ?? [];
  const moves: Move[] = [];
  const pay = (order: SpendOrder, index: number, costs: readonly Cost[]) => {
    const [p, at] = rank(order, index);
    for (const { kind, amount } of costs) moves.push({ phase: p, at, kind, held: -amount, aside: 0 });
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
  const acted = new Set<number>();
  orders.forEach((order, i) => {
    const uid = actionUnit(order);
    const unit = uid === null ? undefined : units.find((u) => u.id === uid && u.owner === view.me);
    if (unit) {
      if (acted.has(unit.id)) return;
      acted.add(unit.id);
    }
    if (order.type === 'RemoveSiege' && unit?.siege && !rejected.has(i)) {
      for (const { kind, amount } of siegeCosts(view)) moves.push({ phase: 0, at: i, kind, held: amount, aside: 0 });
    }
    if (rejected.has(i) || (order.type !== 'UpgradeUnit' && order.type !== 'UpgradeSiege')) return;
    let gold: number, supplies: readonly Cost[];
    if (order.type === 'UpgradeUnit') {
      const plan = unit ? resolveUpgradePlan(unit, view, stockBefore(0, i)) : null;
      if (plan?.blocker) return;
      gold = plan?.cost ?? 0;
      supplies = plan?.needs ?? [];
    } else {
      gold = unit?.siege_offer?.price.total ?? 0;
      supplies = siegeCosts(view);
    }
    if (gold > remaining || materialShortage(stockBefore(0, i), supplies)) return;
    remaining -= gold;
    entries.push({ order, index: i, gold, supplies });
    pay(order, i, supplies);
  });

  // Purchases and aircraft upgrades against the treasury the unit orders leave. Air validation checks the starting
  // treasury; at resolution it runs after city spending, so a later unaffordable order reserves nothing.
  const quoteLate = (order: LateOrder, index: number): Pick<SpendEntry, 'gold' | 'supplies'> => {
    if (order.type === 'UpgradeAircraft') {
      const plane = view.aircraft?.find((a) => a.id === order.plane);
      const option = plane?.upgrade_options?.find((o) => (order.to ? o.via === order.to : true));
      return { gold: option?.cost ?? plane?.upgrade_cost ?? 0, supplies: plane && option ? upgradeCosts(plane.kind, option.to, industry) : [] };
    }
    if (order.type === 'HireUnit') return { gold: hireGold(view, order), supplies: view.hire?.soldiers.find((s) => s.unit === order.kind)?.costs ?? [] };
    if (order.type === 'MarketBuy') return { gold: purchaseCost(view, order.kind, order.amount) ?? 0, supplies: [] };
    if (order.type === 'BuyTile') return { gold: cities.find((c) => c.id === order.city)?.detail?.buyable_tiles.find((b) => hexEq(b.tile, order.tile))?.price ?? 0, supplies: [] };
    const option = cities.find((c) => c.id === order.city)?.detail?.options.find((o) => sameItem(o.item, order.item));
    return { gold: option ? quotedBuyCost(option, orders, errors, index) ?? 0 : 0, supplies: itemCosts(view, order.item) };
  };
  let heldForCity = 0;
  /** Pays for a purchase or an aircraft upgrade, unless the Gold or the materials left are short. `finishes`: it buys the city's build in progress, which gives back what it set aside. */
  const payLate = (order: LateOrder, index: number, finishes = false) => {
    const entry: SpendEntry = { order, index, ...quoteLate(order, index) };
    const left = givenBack(stockAfter(), finishes ? entry.supplies : []);
    if (entry.gold > remaining - heldForCity || materialShortage(left, entry.supplies)) return;
    remaining -= entry.gold;
    affordableSpend.add(index);
    entries.push(entry);
    pay(order, index, entry.supplies);
  };

  // Replay each owned city's effective active build and queue tail in city-order sequence
  // (core `rules/cities.rs`): buying the active building, wonder or improvement finishes it
  // immediately and advances the queue to the first startable item.
  const effectiveProducing = new Map<number, ProductionItem | null>();
  const effectiveQueue = new Map<number, ProductionItem[]>();
  const cityById = new Map<number, CityView>();
  const runningBuildings = new Map<number, Set<BuildingKind>>();
  const runningFactories = new Set(view.industry?.factory_cities ?? []);
  const boughtBuildingsInCity = new Set<number>();
  for (const c of cities) {
    if (c.owner !== view.me || !c.detail) continue;
    cityById.set(c.id, c);
    effectiveProducing.set(c.id, standing.get(c.id)?.producing ?? null);
    effectiveQueue.set(c.id, [...(standing.get(c.id)?.production_queue ?? [])]);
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
    if (itemShortage(view, givenBack(stockAfter(), itemCosts(view, prev)), nextItem)) return false;
    for (const { kind, amount } of itemCosts(view, prev)) moves.push({ phase: 1, at, kind, held: 0, aside: -amount, by: { city: cityId, item: prev! } });
    for (const { kind, amount } of itemCosts(view, nextItem)) moves.push({ phase: 1, at, kind, held: 0, aside: amount, by: { city: cityId, item: nextItem! } });
    effectiveProducing.set(cityId, nextItem);
    return true;
  };
  /** Whether a queued build can start, its materials aside (core `stockpile::QueuedStart`). */
  const queuedStart = (c: CityView, item: ProductionItem): QueuedBuild['start'] => {
    const opt = c.detail?.options.find((o) => sameItem(o.item, item));
    if (!opt && !boughtBuildingsInCity.has(c.id)) return 'Never';
    const rawNoRoom = opt
      ? Boolean(opt.no_room)
      : item.kind === 'Unit' && Boolean(c.detail?.options.some((o) => {
          // No room for two Conscripts can still be room for one other unit.
          if (o.item.kind !== 'Unit' || !o.no_room || (o.units ?? 1) > unitsMade(view, item)) return false;
          const air = isAircraft(item.unit);
          return isAircraft(o.item.unit) === air && (air || UNIT_STATS[o.item.unit].military === UNIT_STATS[item.unit].military);
        }));
    if (rawNoRoom) return 'Waits';
    if (item.kind === 'Building' || item.kind === 'Wonder') {
      const b = item.building;
      if (b === 'UpgradeWalls') {
        if (!c.walls && !hasBuilding(c.id, 'Walls')) return 'Never';
      } else {
        if (hasBuilding(c.id, b)) return 'Never';
        const pred = BUILDING_STATS[b].predecessor;
        if (pred && !runningBuildings.get(c.id)?.has(pred)) return 'Never';
        if (b === 'FertilizerWorks' && !hasBuilding(c.id, 'Mill')) return 'Never';
        if (b === 'HaberBoschPlant' && !runningFactories.has(c.id)) return 'Never';
        const minPop = b === 'Forge' && industry ? 3 : (BUILDING_STATS[b].minPopulation ?? 0);
        if (c.population < minPop) return 'Never';
        const gw = greatWorkRequirement(b);
        if (gw) {
          const [req, count] = gw;
          if (!hasBuilding(c.id, req)) return 'Never';
          if ([...runningBuildings.keys()].filter((id) => hasBuilding(id, req)).length < count) return 'Never';
        }
      }
    } else if (item.kind === 'Unit') {
      if (item.unit === 'Settler' && c.population < 2) return 'Never';
    }
    if (item.kind === 'Unit' && amountOf(itemCosts(view, item), 'Machines') > 0 && !runningFactories.has(c.id)) return 'Never';
    return 'Ready';
  };
  const canStartQueued = (c: CityView, item: ProductionItem, at: number): boolean =>
    queuedStart(c, item) === 'Ready' && !itemShortage(view, stockAfter((m) => m.phase === 0 || (m.phase === 1 && m.at <= at)), item);
  const again: Cost = { kind: 'Microchips', amount: view.research?.again?.microchips ?? 0 };
  let repeating = !!view.research?.again?.under_way;
  orders.forEach((o, i) => {
    if (rejected.has(i)) return;
    // Recursive AI again pays its Microchips once, with the city orders (core `recursive_ai::start`).
    if (o.type === 'SetResearch' && o.tech === 'RecursiveAi' && view.research?.again && !repeating && !materialShortage(stockAfter(), [again])) {
      repeating = true;
      moves.push({ phase: 1, at: i, kind: again.kind, held: -again.amount, aside: 0 });
    }
    if (o.type === 'BuyItem' || o.type === 'BuyTile' || o.type === 'MarketBuy') {
      const finishes = o.type === 'BuyItem' && isConstructedItem(o.item) && sameItem(effectiveProducing.get(o.city) ?? null, o.item);
      payLate(o, i, finishes);
    }
    if (!('city' in o) || typeof o.city !== 'number' || !effectiveProducing.has(o.city)) return;
    if (o.type === 'SetProduction') {
      if (!switchCityBuild(o.city, o.item, i)) return;
      effectiveQueue.set(o.city, []);
    } else if (o.type === 'SetProductionQueue') {
      if (!switchCityBuild(o.city, o.queue[0] ?? null, i)) return;
      effectiveQueue.set(o.city, o.queue.slice(1));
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
      switchCityBuild(o.city, nextItem!, i);
    }
  });
  // Byzantium's city purchase is set aside before the ranged phase, so aircraft upgrades spend only what it leaves.
  const cityPrice = orders.reduce((n, o, i) => (o.type === 'BuyCity' && !rejected.has(i) ? view.city_buys?.find((b) => b.city === o.city && b.buyer === view.me)?.price ?? 0 : n), 0);
  if (cityPrice <= remaining) heldForCity = cityPrice;
  // Soldiers for hire are paid after the purchases, in list order.
  orders.forEach((o, i) => {
    if (o.type === 'HireUnit' && !rejected.has(i)) payLate(o, i);
  });
  orders.flatMap((order, index) => (!rejected.has(index) && order.type === 'UpgradeAircraft' ? [{ order, index }] : []))
    .sort((a, b) => a.order.plane - b.order.plane || a.index - b.index)
    .forEach(({ order, index }) => payLate(order, index));

  const gold = remaining;
  const stock = stockAfter();
  /** What each city completes at the end of this turn (core `rules::cities::finishing`). */
  const finishing = (c: CityView): ProductionItem | null => {
    const item = effectiveProducing.get(c.id);
    if (!item || item.kind === 'Project' || (c.detail!.walls_blocked && waitsUnderAttack(item))) return null;
    const turns = sameItem(item, c.detail!.producing ?? null) ? c.detail!.turns_to_complete : c.detail!.options.find((o) => sameItem(o.item, item))?.turns;
    return turns === 1 ? item : null;
  };
  /** The cities that matter to the forecast, as the orders leave them (core `stockpile::plan_cities`). The engine's own answer stands for every city whose builds no order changes. */
  const planCities = (): PlanCity[] => [...cityById.values()].filter((c) => !c.detail?.resistance && !isOccupied(c)).map((c): PlanCity => {
    const item = effectiveProducing.get(c.id) ?? null, queue = effectiveQueue.get(c.id) ?? [];
    const before = standing.get(c.id)!.production_queue ?? [];
    const buildings = () => (industry ? [...runningBuildings.get(c.id)!] : []);
    if (!boughtBuildingsInCity.has(c.id) && sameItem(item, standing.get(c.id)!.producing ?? null) && queue.length === before.length && queue.every((q, i) => sameItem(q, before[i]!))) {
      return view.stock_plan?.cities.find((p) => p.id === c.id) ?? { id: c.id, buildings: buildings(), converting: sameItem(item, PLANT) };
    }
    const option = (q: ProductionItem) => c.detail!.options.find((o) => sameItem(o.item, q));
    const blocked = !!item && queue.length > 0 && !!option(item)?.no_room, done = blocked ? null : finishing(c), idle = !item || blocked;
    if (!done && !idle) return { id: c.id, buildings: buildings(), converting: sameItem(item, PLANT) };
    const works = (q: ProductionItem) => (industry && q.kind === 'Building' && (q.building === 'HaberBoschPlant' || industryProduct(q.building)) ? q.building : null);
    /** `work`, with `built` in place. */
    const withBuilt = <T,>(built: ProductionItem | null, work: () => T): T => {
      const had = runningBuildings.get(c.id)!, fresh = !boughtBuildingsInCity.has(c.id), factory = runningFactories.has(c.id);
      runningBuildings.set(c.id, new Set(had));
      if (built?.kind === 'Building' || built?.kind === 'Wonder') installBuilding(c.id, built.building);
      if (built?.kind === 'Building' && built.building === 'Factory') runningFactories.add(c.id);
      const result = work();
      runningBuildings.set(c.id, had);
      if (fresh) boughtBuildingsInCity.delete(c.id);
      if (!factory) runningFactories.delete(c.id);
      return result;
    };
    const queued = (q: ProductionItem): QueuedBuild => ({ costs: itemCosts(view, q), start: queuedStart(c, q), makes: works(q) });
    return withBuilt(done, () => {
      const all = [...(blocked ? [item!] : []), ...queue], next = all.map(queued);
      if (idle) {
        next.forEach((n, i) => {
          const q = all[i]!;
          if (n.start !== 'Ready' || option(q)?.turns !== 1 || (c.detail!.walls_blocked && waitsUnderAttack(q))) return;
          n.then = withBuilt(q, () => all.filter((_, j) => j > i || (j < i && next[j]!.start !== 'Never')).map(queued));
        });
      }
      return { id: c.id, buildings: buildings(), returns: blocked ? itemCosts(view, item) : [], next };
    });
  });
  /** What the next build in each city's queue costs, where the queue doesn't move up this turn: works leave it alone. */
  const nextBuilds = (plan: readonly PlanCity[]): Cost[] => [...cityById.values()].filter((c) => !plan.find((p) => p.id === c.id)?.next?.length).flatMap((c) => itemCosts(view, effectiveQueue.get(c.id)?.[0] ?? null));
  let outlook: StockpileView[] | undefined;
  /** `stock`, with the income, works and coming turns that these orders lead to. */
  const forecast = (): StockpileView[] => {
    if (outlook || !orders.length) return outlook ?? stock;
    const plan = planCities();
    return (outlook = stockForecast(view, orders, errors, stock, nextBuilds(plan), plan, effectiveProducing));
  };
  /** Rows of another moment this turn, with the same outlook. */
  const withOutlook = (rows: StockpileView[]): StockpileView[] => rows.map((s) => {
    const then = forecast().find((f) => f.kind === s.kind);
    return then ? { ...s, income: then.income, coming: then.coming, works: then.works, hint: then.hint } : s;
  });
  /** Gold and stockpiles when this action pays, after the queued ones that pay first. */
  const before = (order: SpendOrder, index = orders.length) => {
    const [p, at] = rank(order, index);
    return {
      gold: (view.economy?.gold ?? 0) - entries.reduce((n, entry) => earlier(...rank(entry.order, entry.index), p, at) ? n + entry.gold : n, 0),
      stock: stockBefore(p, at),
    };
  };
  const accepted = orders.filter((_, i) => !rejected.has(i));
  /** Whether this turn sells `kind` by hand or offers it: the engine then counts open offers from earlier turns too. */
  const newPromise = (kind: SupplyKind): boolean => accepted.some((o) => (o.type === 'MarketSell' && o.kind === kind) || (o.type === 'ProposeTreaty' && o.resources?.some((t) => t.resource === kind && t.amount > 0)));
  /**
   * What an upgrade or Siege paid at step `p`, `at` may use. It pays from what the engine has at that step, but may not take what
   * an order of this turn pays with later: a build or purchase in a city, or what the turn's end takes (a city purchase, gifts,
   * deals, Peace payments, sales by hand, leaving an Alliance early). `counts`: every move but the order's own.
   * An open offer from an earlier turn keeps nothing by itself. But at the turn's end a sale or a new offer of ours may only use
   * what such offers leave (core `available_resource_for_new_deal`), so then they count. A deal we accept takes no notice of them.
   * City purchases keep their own rule: they may spend what a gift or a deal promised, as in the core.
   * It also says what it kept, so a card can explain the lower figures: `kept` Gold, and `promised` on each material.
   * What an open offer promises and nothing above has counted is `in_offers`: still there to use, but not free.
   */
  const keepPromises = (has: number, p: number, at: number, counts: (m: Move) => boolean = () => true) => {
    const kept = Math.min(Math.max(0, has), promisedGold(view, accepted));
    const then = stockAfter((m) => counts(m) && earlier(m.phase, m.at, p, at)), end = stockAfter(counts);
    // The stock can dip below its end: one city takes what another gives back later in the list.
    const later = moves.filter((m) => counts(m) && !earlier(m.phase, m.at, p, at))
      .map((to) => stockAfter((m) => counts(m) && !earlier(to.phase, to.at, m.phase, m.at)));
    return {
      gold: has - kept,
      kept,
      stock: withOutlook(then.map((s, i) => {
        // An open offer counts once a sale or a new offer of ours needs what it leaves. Until then it only makes the material not free.
        const open = newPromise(s.kind) ? 0 : pendingOutgoingResources(view, s.kind), all = promisedNow(view, orders, errors, s.kind);
        const free = Math.max(0, freeStock(s)), lows = [free, ...later.map((rest) => freeStock(rest[i]!))], ends = freeStock(end[i]!);
        const left = Math.max(0, Math.min(...lows, ends - (all - open))), in_offers = left - Math.max(0, Math.min(...lows, ends - all));
        const row = in_offers ? { ...s, in_offers } : s;
        return left < free ? { ...row, held: s.held - (free - left), promised: free - left } : row;
      })).map((s, i) => {
        // The outlook counts from what the turn's purchases and builds leave, and takes a sale by hand off itself. It knows no other
        // promise. So the turns ahead start from there, less the other promises, and not from the lower figure this row shows.
        if (forecast() === stock) return s;
        const offers = promisedResources(view, accepted, s.kind) - sellingNow(orders, errors, s.kind);
        const shift = freeStock(end[i]!) - offers - freeStock(s);
        return shift ? { ...s, coming: s.coming.map((n) => n + shift) } : s;
      }),
    };
  };
  /** Spendable if this action is added now; an already selected action gets its own Gold and materials back. */
  const available = (order: SpendOrder, index = orders.length): { gold: number; kept?: number; stock: StockpileView[] } => {
    const own = entries.find((entry) => entry.index === index && entry.order.type === order.type);
    const unitOrder = order.type === 'UpgradeUnit' || order.type === 'UpgradeSiege';
    if (own) {
      const [p, at] = rank(own.order, own.index), others = (m: Move) => m.phase !== p || m.at !== at || m.held === 0;
      return unitOrder ? keepPromises(gold + own.gold, p, at, others)
        : order.type === 'UpgradeAircraft' ? keepPromises(gold + own.gold, Infinity, 0, others) : { gold: gold + own.gold, stock: withOutlook(stockAfter(others)) };
    }
    if (!unitOrder) return order.type === 'UpgradeAircraft' ? keepPromises(gold, Infinity, 0) : { gold, stock: forecast() };
    // Dispatching via `setUnitOrder` replaces the unit's own queued action, so quote the queue without it.
    if (orders.some((o) => actionUnit(o) === order.unit)) {
      const kept = orders.map((o, i) => ({ o, i })).filter(({ o }) => actionUnit(o) !== order.unit);
      return pendingSpend(view, kept.map(({ o }) => o), errors.flatMap((e) => {
        const at = kept.findIndex(({ i }) => i === e.index);
        return at < 0 ? [] : [{ ...e, index: at }];
      })).available(order, kept.length);
    }
    // Unit orders pay first: they can't use what a later city order gives back.
    return keepPromises(gold, 0, orders.length);
  };
  /** `row`, a stockpile with less free than `stock` has: the outlook has already taken the difference off, so its turns count from here. */
  const outlookFrom = (row: StockpileView, i: number): StockpileView => {
    const shift = freeStock(stock[i]!) - freeStock(row);
    return shift ? { ...row, coming: row.coming.map((n) => n + shift) } : row;
  };
  let sold: Stock | undefined;
  /** What the market leaves when the turn ends, before any city looks at its queue (core `market::take_sales`). */
  const afterSales = (): Stock => (sold ??= withOutlook(stock).map((s) => {
    const hand = sellingNow(orders, errors, s.kind), row = view.market?.find((m) => m.kind === s.kind), rule = row ? ruleSale(view, orders, errors, row)?.sold ?? 0 : 0;
    return hand || rule ? { ...s, held: s.held - hand, set_aside: (s.set_aside ?? 0) + rule, ...(hand ? { promised: hand } : {}) } : s;
  }));
  const keptFor = (rows: Stock, costs: readonly Cost[]): Stock => rows.map((s) => (amountOf(costs, s.kind) ? { ...s, set_aside: (s.set_aside ?? 0) + amountOf(costs, s.kind) } : s));
  /**
   * The cities at the end of the turn, in the order of their ids: each starts the first build in its queue that it can pay for. `seen`:
   * what is left when each looks. `takes`: what each starts with. `starts`: what each starts. `left`: what there is before the first.
   */
  const startQueues = (left: Stock) => {
    const seen = new Map<number, Stock>(), takes: (Cost & { city: number })[] = [], begun: { city: number; item: ProductionItem }[] = [];
    for (const c of planCities()) {
      seen.set(c.id, left = givenBack(left, c.returns ?? []));
      // The plan has the queue's builds in order, after a build under way that has no room and goes back to the front.
      let items = effectiveQueue.get(c.id) ?? [];
      if ((c.next?.length ?? 0) > items.length) items = [effectiveProducing.get(c.id)!, ...items];
      for (let queue: readonly QueuedBuild[] | null | undefined = c.next; queue;) {
        const now: readonly QueuedBuild[] = queue, at = now.findIndex((q) => q.start === 'Ready' && !materialShortage(left, q.costs)), starts: QueuedBuild | undefined = now[at];
        if (starts) {
          begun.push({ city: c.id, item: items[at]! });
          // A build done at once leaves the rest, without what could never start (core `stockpile::left_queued`).
          items = items.filter((_, i) => i > at || (i < at && now[i]!.start !== 'Never'));
          takes.push(...starts.costs.map((cost) => ({ ...cost, city: c.id })));
          left = keptFor(left, starts.costs);
        }
        queue = starts?.then;
      }
    }
    return { seen, takes, begun };
  };
  let started: ReturnType<typeof startQueues> | undefined, unsold: ReturnType<typeof startQueues> | undefined;
  const queues = () => (started ??= startQueues(afterSales()));
  /** What is left when `city` looks at its queue. Material that is bought, mined or comes in a deal arrives later, and a deal we pay for is settled later. */
  const atQueue = (city: number): StockpileView[] => (queues().seen.get(city) ?? afterSales()).map(outlookFrom);
  /**
   * Why `city` can't pay `costs` when it looks at its queue, where this turn's sales or the cities that start before it took the
   * material: the sales, if without them it could pay. Null when it can pay, or lacks it for another reason.
   */
  const takenAtQueue = (city: number, costs: readonly Cost[]): string | null => {
    const rows = atQueue(city), cost = costs.find((c) => materialShortage(rows, [c])), row = cost && rows.find((s) => s.kind === cost.kind);
    if (!row) return null;
    // Without the sales another city may take it first, so the cities are gone through again.
    if (!materialShortage((unsold ??= startQueues(withOutlook(stock))).seen.get(city) ?? stock, costs)) {
      return `Needs ${cost.amount} ${cost.kind}: you have ${Math.max(0, freeStock(row))} left after this turn's sales. ${SELL_LESS}`;
    }
    return materialShortage(afterSales(), [cost]) ? null : shortageText(row, cost.amount, "your other cities' builds");
  };
  /** The queued builds that start when the turn ends, and where. */
  const starts = () => queues().begun;
  /** How much of `kind` the builds that wait take when the turn ends. */
  const buildsTake = (kind: SupplyKind): number => queues().takes.reduce((n, t) => (t.kind === kind ? n + t.amount : n), 0);
  /**
   * What advice may use: what `freeNow` calls free, so never what a sale, an offer (also an open one from an earlier turn) or a deal is to pay with, nor what the queues of other cities start
   * with when the turn ends. `city`: the one whose queue the advice replaces.
   */
  const spare = (city?: number): Stock => stock.map((s) => {
    // Below 0 where a build already takes what a deal needs: another build of the same material would too.
    const kept = promisedNow(view, orders, errors, s.kind) + queues().takes.reduce((n, t) => (t.city !== city && t.kind === s.kind ? n + t.amount : n), 0);
    return kept ? { ...s, held: s.held - kept, promised: kept } : s;
  });
  /** What waits in a city with nothing under way, without what this turn's orders buy. `city` may stand after a takeover, which ends its project. */
  const waitingQueue = (city: CityView): ProductionItem[] => {
    const under = effectiveProducing.get(city.id), ended = !city.detail?.producing && sameItem(under ?? null, standing.get(city.id)?.producing ?? null);
    return under && !ended ? [] : effectiveQueue.get(city.id) ?? [];
  };
  /** Whether a build waiting in `city` can start, its materials aside, where a building bought there this turn may have changed the view's own answer. */
  const startAfterBuying = (city: CityView, item: ProductionItem): QueuedBuild['start'] | null => (boughtBuildingsInCity.has(city.id) ? queuedStart(cityById.get(city.id)!, item) : null);
  /** Whether this turn's orders buy `item` in `city` and can pay for it, so that it leaves the queue. A unit bought is an extra one: the same unit in the queue still has to be paid for. */
  const buysFromQueue = (city: number, item: ProductionItem): boolean =>
    isConstructedItem(item) && orders.some((o, i) => affordableSpend.has(i) && o.type === 'BuyItem' && o.city === city && sameItem(o.item, item));
  return { gold, stock, forecast, entries, before, available, disbandedAircraft, effectiveProducing, atQueue, takenAtQueue, starts, buildsTake, spare, waitingQueue, startAfterBuying, buysFromQueue, promised: (kind: SupplyKind) => promisedNow(view, orders, errors, kind) };
}
export type PendingSpend = ReturnType<typeof pendingSpend>;
/** How a shortage that only this turn's sales cause ends. */
export const SELL_LESS = 'Sell less and it starts when the turn ends.';

/** What Siege costs in materials (core `industry::siege_cost`). */
export const siegeCosts = (view: Pick<PlayerView, 'industry' | 'rule_experiments'>): readonly Cost[] =>
  SIEGE_USES_IRON ? [{ kind: isIndustryMode(view) ? 'Steel' : 'Iron', amount: SMALL_COST }] : [];

const costsOf = (view: PlayerView, option: ProductionOption): readonly Cost[] => (option.supply_needs?.length ? option.supply_needs : itemCosts(view, option.item));
type Credit = { start: ProductionItem | null; now: ProductionItem | null };
/**
 * Why `city` can't pay for `option` in materials once this turn's queued orders are counted. The core's own `base`
 * refusal stands word for word unless an order changed what is free. `credit`: how much of each material the city
 * would get back, before and after the orders. `rows`: what it pays from, when that isn't simply what the orders leave.
 */
function liveShortage(view: PlayerView, option: ProductionOption, pending: PendingSpend, base: string | null, credit: Credit, rows?: Stock): string | null {
  // "Needs a working Factory" and other refusals about this city, not the stockpiles.
  if (base && !shortKind(base)) return base;
  const costs = costsOf(view, option);
  if (!costs.length) return base;
  const free = (stock: Stock, back: ProductionItem | null) => givenBack(stock.filter((s) => amountOf(costs, s.kind)), itemCosts(view, back));
  const before = free(view.stockpiles ?? [], credit.start), after = free(rows ?? pending.stock, credit.now);
  if (after.every((s, i) => freeStock(s) === freeStock(before[i]!)) && (!base || pending.forecast() === pending.stock)) return base;
  // Orders that leave it as short as before can still change when enough comes in.
  return materialShortage(after, costs) && materialShortage(free(rows ?? pending.forecast(), credit.now), costs);
}

const replaced = (city: CityView, pending: PendingSpend): Credit => ({ start: city.detail?.producing ?? null, now: pending.effectiveProducing.get(city.id) ?? null });
/** Buying a building in progress uses what it set aside; a bought unit leaves the build in progress alone. */
const finished = (city: CityView, option: ProductionOption, pending: PendingSpend): Credit => {
  const same = (item: ProductionItem | null | undefined) => (item && option.item.kind !== 'Unit' && sameItem(item, option.item) ? item : null);
  return { start: same(city.detail?.producing), now: same(pending.effectiveProducing.get(city.id)) };
};

/**
 * Live material shortage for starting `option` in `city` this turn, counting queued builds, purchases, upgrades and
 * Siege. The build it replaces gives its own materials back. An order to build comes before this turn's sales and deals, so
 * the engine accepts it and then refuses the sale. The words say how much of what you have is promised. `cityAdvised` is for advice, which never takes what those need.
 */
export function liveResourceBlocker(view: PlayerView, city: CityView, option: ProductionOption, pending: PendingSpend): string | null {
  const why = liveShortage(view, option, pending, option.resource_blocker ?? null, replaced(city, pending));
  return why && sayPromised(why, pending.promised);
}

/** `city` with what each of its builds lacks, as `lacks` has it. */
function cityLacking(view: PlayerView, city: CityView, lacks: (o: ProductionOption) => string | null): CityView {
  if (!city.detail || city.owner !== view.me) return city;
  let changed = false;
  const options = city.detail.options.map((o) => {
    const blocker = lacks(o);
    if (blocker === (o.resource_blocker ?? null)) return o;
    changed = true;
    return { ...o, resource_blocker: blocker };
  });
  return changed ? { ...city, detail: { ...city.detail, options } } : city;
}
/** `city` with what each build lacks if it is ordered now, as on its build list. */
export const cityNow = (view: PlayerView, city: CityView, pending: PendingSpend): CityView => cityLacking(view, city, (o) => liveResourceBlocker(view, city, o, pending));
/** `city` with what each build lacks when the turn ends and the city looks at its queue: what "waiting for Iron" and "starts when the turn ends" are about. */
export const cityAtTurnEnd = (view: PlayerView, city: CityView, pending: PendingSpend): CityView => {
  const rows = city.owner === view.me ? pending.atQueue(city.id) : undefined;
  return cityLacking(view, city, (o) => {
    const base = o.resource_blocker ?? null;
    // "Needs a working Factory" is about this city, not the stockpiles.
    return (base && !shortKind(base) ? null : pending.takenAtQueue(city.id, costsOf(view, o))) ?? liveShortage(view, o, pending, base, replaced(city, pending), rows);
  });
};
/** `city` with what each build lacks when it may not take what this turn's sales, deals and other cities' queues need: for advice. */
export const cityAdvised = (view: PlayerView, city: CityView, pending: PendingSpend): CityView => {
  const rows = city.owner === view.me ? pending.spare(city.id) : undefined;
  return cityLacking(view, city, (o) => liveShortage(view, o, pending, o.resource_blocker ?? null, replaced(city, pending), rows));
};
/** The view with every city of yours as `cityAdvised` has it. */
export function viewAdvised(view: PlayerView, orders: readonly Order[]): PlayerView {
  const pending = pendingSpend(view, orders);
  return { ...view, cities: view.cities.map((c) => cityAdvised(view, c, pending)) };
}

/** `city` with nothing under way, its queue without what this turn's orders buy, which arrives by itself. Any other city stays as it is. */
export function cityAfterPurchases(view: PlayerView, city: CityView, orders: readonly Order[], errors: readonly OrderError[] = []): CityView {
  const d = city.detail;
  if (!d || d.producing || !d.production_queue?.length || !orders.some((o) => o.type === 'BuyItem' && o.city === city.id)) return city;
  return { ...city, detail: { ...d, production_queue: pendingSpend(view, orders, errors).waitingQueue(city) } };
}

/** Whether to advise buying `item` in `city` now: it can be bought, and nothing else this turn needs its materials or the Gold. */
export function mayAdviseBuying(view: PlayerView, city: CityView, item: ProductionItem, orders: readonly Order[]): boolean {
  const option = city.detail?.options.find((o) => sameItem(o.item, item));
  const quote = purchasePreviews(null, city, view, [...orders], []).options.get(itemKey(item));
  // The engine lets a purchase spend the Gold a gift or a deal needs later this turn. Advice doesn't.
  if (!option || option.no_room || !quote || quote.reason || (quote.cost ?? Infinity) > freeGold(view, [...orders])) return false;
  const pending = pendingSpend(view, orders);
  return !liveShortage(view, option, pending, null, finished(city, option, pending), pending.spare());
}

/**
 * The Gold left once this turn's purchases are paid: unit and Siege upgrades, city purchases, then aircraft
 * upgrades. Core pays all of them before Gold gifts and treaty payments, which wait until combat is over.
 */
export function goldAfterPurchases(view: PlayerView, orders: readonly Order[], errors: OrderError[] = []): number {
  const paid = pendingSpend(view, [...orders], errors).entries;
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
    let viewBlocker = o.buy_blocker?.startsWith('Not enough Gold:') ? null : o.buy_blocker;
    const buy = selected ? buying! : { type: 'BuyItem' as const, city: city.id, item: o.item };
    if (!local) {
      const air = o.item.kind === 'Unit' && isAircraft(o.item.unit);
      const hangarFreed = air && o.buy_block === 'no_spawn_tile' && slotFreed;
      const selectedOwnBuy = selected && spend.entries.some((e) => e.index === index && e.order.type === 'BuyItem');
      if (hangarFreed || !viewBlocker || o.buy_block === 'resource') {
        // A selected purchase has already paid.
        viewBlocker = selectedOwnBuy ? null : liveShortage(view, o, spend, o.buy_block === 'resource' ? o.buy_blocker ?? null : hangarFreed ? o.resource_blocker ?? null : null, finished(city, o, spend));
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
    // A purchase may use promised material too, and says so like the build beside it.
    return [itemKey(o.item), { cost, reason: reason && sayPromised(reason, spend.promised), selected, breakdown, gold }] as const;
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
