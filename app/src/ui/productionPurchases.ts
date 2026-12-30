import type { GameClient } from '../client';
import { BUILDING_STATS, buildingFamily, builtInSiege, FACTION_INFO, greatWorkRequirement, isNoGoldPlayer, itemKey, itemName, moveCost, RULES, sameItem, SIEGE_USES_IRON, UNIT_STATS, unitRequires } from '../data';
import { isAircraft } from '../airText';
import { isBarbarian } from '../barbarians';
import { atWar, canEnter } from '../diplomacy';
import { hexEq, neighbors, tileIndex } from '../hex';
import { improvementKindFor } from '../improvements';
import { isPurchase, orderUnit, pendingTile, queuedAircraftDisbands, UNIT_ACTIONS } from '../orders';
import { tilePriceTags } from '../map/buyTilePrices';
import { signedAmount } from './amountParts';
import type { Breakdown, BuildingKind, CityBuildFocus, CityView, Hex, Order, OrderError, PlayerView, ProductionItem, ProductionOption, Resource, SupplyView, UnitKind, UnitView } from '../types';
import { isStrategic, itemNeedsFor, RESOURCE_INFO, SUPPLY_PER_DEPOSIT, SUPPLY_PER_MINE, unitNeedFor, unitNeedsFor, type SupplyTarget } from '../resources';
import { chipBatches, chipCommitments, itemMicrochipsNeed, projectMicrochips, unitMicrochipsNeed, MUNITIONS_PER_WORKS, isIndustryMode, itemMachinesNeed, itemMunitionsNeed, itemSteelNeed, unitMachinesNeed, unitManufacturedNeed, unitMunitionsNeed, unitSteelNeed } from '../industry';
import { thousands } from '../score';

/** The refusal every other row shares once this city has a purchase pending. */
export const ONE_PURCHASE = 'One purchase per city per turn; cancel the current purchase first.';
const SPAWN_BLOCKER = 'No room for the new unit: move a unit away from the city';

const actionUnit = (order: Order) => UNIT_ACTIONS.has(order.type) ? orderUnit(order) : null;

function validDisbands(view: PlayerView, orders: Order[], errors: OrderError[]): Set<number> {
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

const earlierSettlers = (orders: Order[], errors: OrderError[], before: number) => orders.slice(0, before)
  .filter((o, i) => o.type === 'BuyItem' && o.item.kind === 'Unit' && o.item.unit === 'Settler' && !errors.some((e) => e.index === i)).length;
const quotedBuyCost = (option: ProductionOption, orders: Order[], errors: OrderError[], before: number) => {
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

/** Strategic supplies required for a city option, preferring `option.supply_need` verbatim when present so an explicit `null` (e.g. University in Industry mode) never falls back to default tables. */
function optionNeeds(view: PlayerView, option: ProductionOption | undefined, item: ProductionItem): Resource[] {
  if (!option) return itemNeedsFor(view, item);
  const out: Resource[] = option.supply_need ? [option.supply_need] : [];
  if (isIndustryMode(view) && item.kind === 'Unit') {
    if (unitMunitionsNeed(item.unit)) {
      if (!out.includes('Niter')) out.push('Niter');
      if (!out.includes('Coal')) out.push('Coal');
    }
    if (unitMachinesNeed(item.unit) && !out.includes('Oil')) {
      out.push('Oil');
    }
  }
  return out;
}

const isConstructedItem = (item: ProductionItem): boolean =>
  item.kind === 'Building' || item.kind === 'Wonder' || item.kind === 'Improvement';

/** Resolved upgrade target, paid steps, Gold cost, and supply diff after queued reservations (core `supplied_upgrade_plan_with_supply`). */
export interface ResolvedUpgradePlan {
  to: UnitKind;
  steps: UnitKind[];
  cost: number | null;
  breakdown: Breakdown | null;
  addedNeeds: Resource[];
  freedNeeds: Resource[];
  need: Resource | null;
  blocker: string | null;
  heldBack: NonNullable<UnitView['upgrade_held_back']> | null;
}

export function resolveUpgradePlan(
  unit: UnitView,
  view: PlayerView,
  reserved: ReadonlyMap<Resource, number> = new Map(),
  reservedMachines = 0,
  reservedSteel = 0,
  reservedMunitions = 0,
  reservedMicrochips = 0,
): ResolvedUpgradePlan | null {
  const noGold = isNoGoldPlayer(view, unit.owner);
  const full = unit.upgrade_full_plan
    && (noGold || !unit.upgrade_breakdown || unit.upgrade_breakdown.parts[0]?.[0] === 'Base upgrade Gold')
    ? unit.upgrade_full_plan
    : null;
  const newest = full?.to ?? unit.upgrade_to ?? (unit.kind ? UNIT_STATS[unit.kind]?.upgradesTo : undefined);
  if (!newest) return null;
  const steps = full?.steps?.length ? full.steps : (unit.upgrade_steps?.length ? unit.upgrade_steps : [newest]);
  const breakdown = full?.breakdown ?? unit.upgrade_breakdown ?? null;
  const baseCost = noGold
    ? (unit.upgrade_cost ?? breakdown?.total ?? null)
    : (breakdown?.total ?? unit.upgrade_cost ?? null);
  const stepCosts: number[] | null = (() => {
    if (!breakdown || breakdown.parts[0]?.[0] !== 'Base upgrade Gold') return null;
    const groups: number[] = [];
    breakdown.parts.forEach(([label, value], i) => {
      if (label === 'Base upgrade Gold' || i === 0) groups.push(value);
      else if (groups.length > 0) groups[groups.length - 1] = (groups[groups.length - 1] ?? 0) + value;
    });
    return groups.length === steps.length ? groups : null;
  })();
  const costFor = (k: number): number | null => {
    if (noGold || k === steps.length) return baseCost;
    if (stepCosts) return stepCosts.slice(0, k).reduce((sum, v) => sum + v, 0);
    return baseCost;
  };
  const industry = isIndustryMode(view);
  const oldNeeds = unit.kind ? unitNeedsFor(view, unit.kind) : [];
  const primaryUpgradeNeed = (stepKind: UnitKind): Resource | null => {
    if (!full && stepKind === newest) return unit.upgrade_need ?? null;
    if (full && stepKind === unit.upgrade_to) return unit.upgrade_need ?? null;
    if (!unit.kind) return null;
    const targetNeed = unitNeedFor(view, stepKind);
    if (!targetNeed) return null;
    return unitNeedFor(view, unit.kind) === targetNeed ? null : targetNeed;
  };
  const addedFor = (stepKind: UnitKind): Resource[] => {
    const added = unit.kind ? unitNeedsFor(view, stepKind).filter((r) => !oldNeeds.includes(r)) : [];
    const stepNeed = primaryUpgradeNeed(stepKind);
    if (stepNeed && !added.includes(stepNeed)) added.push(stepNeed);
    return added;
  };
  const freedFor = (stepKind: UnitKind): Resource[] => {
    if (!unit.kind) return [];
    const newNeeds = unitNeedsFor(view, stepKind);
    return oldNeeds.filter((r) => !newNeeds.includes(r));
  };
  let anyFreed = reservedMachines < 0 || reservedSteel < 0 || reservedMunitions < 0 || reservedMicrochips < 0;
  if (!anyFreed) {
    for (const v of reserved.values()) {
      if (v < 0) { anyFreed = true; break; }
    }
  }
  // No form can be supplied: the core names the next one up (`rules::units::next_upgrade_step`), not the newest.
  const blockedPlan = (to: UnitKind, blocker: string): ResolvedUpgradePlan => {
    const own = !full ? breakdown : to === unit.upgrade_to ? unit.upgrade_breakdown ?? null : null;
    const at = steps.indexOf(to);
    return {
      to,
      steps: at < 0 ? [to] : steps.slice(0, at + 1),
      cost: own && full ? own.total : at < 0 ? unit.upgrade_cost ?? baseCost : costFor(at + 1),
      breakdown: own,
      addedNeeds: addedFor(to),
      freedNeeds: freedFor(to),
      need: primaryUpgradeNeed(to),
      blocker,
      heldBack: null,
    };
  };
  if (unit.upgrade_supply_blocker && !anyFreed) {
    return blockedPlan((full && unit.upgrade_to) || newest, unit.upgrade_supply_blocker);
  }
  const hasViewSupply = Boolean(view.supply?.length);
  const stepSupplyBlocker = (stepKind: UnitKind): { blocker: string; missingNeed: Resource | null } | null => {
    const oldGood = industry && unit.kind ? unitManufacturedNeed(unit.kind) : null;
    const newGood = industry ? unitManufacturedNeed(stepKind) : null;
    const siegeFreesSteel = industry && Boolean(unit.siege) && builtInSiege(stepKind);
    const needsSteel = newGood === 'Steel' && oldGood !== 'Steel';
    const needsMunitions = industry && unitMunitionsNeed(stepKind) && !unitMunitionsNeed(unit.kind);
    const needsChip = newGood === 'Microchips' && oldGood !== 'Microchips';
    const needsMachine = newGood === 'Machines' && oldGood !== 'Machines';
    const keepsMunitions = oldGood === 'Munitions' && unitMunitionsNeed(stepKind);
    if (industry && oldGood && (newGood === oldGood || keepsMunitions)) {
      // Matches core `industry::existing_material_covered`: same-material upgrades require the
      // unit's existing allocation to be non-idle AND the empire to hold >= 1 supply of the
      // material. Mid-turn Phase 0 disbands do NOT clear `industry_supply[i].idle`, so an
      // unsupplied unit stays blocked whenever its new form still needs the old material.
      const mfgIdle = unit.unsupplied_manufactured === oldGood || unit.also_unsupplied === oldGood
        || (!unit.unsupplied_manufactured && Boolean(unit.unsupplied_steel) && !unit.unsupplied_siege_steel);
      const iv0 = view.industry;
      const missingEmpireSupply = Boolean(iv0) && (
        (oldGood === 'Steel' && iv0!.steel_supply < 1)
        || (oldGood === 'Munitions' && (
          !view.research?.known?.includes('Gunpowder')
          || !view.research?.known?.includes('Machinery')
          || (iv0!.munitions_cities?.length ?? 0) < 1
          || (iv0!.coal_available ?? 0) < 1
          || (view.supply?.find((s) => s.resource === 'Niter')?.supplied.total ?? 0) < 1
        ))
        || (oldGood === 'Microchips' && (iv0!.microchips_supply ?? 0) < 1)
        || (oldGood === 'Machines' && (
          !view.research?.known?.includes('Combustion')
          || (iv0!.factory_cities?.length ?? 0) < 1
          || iv0!.machines_supply < 1
          || iv0!.steel_supply < 1
        ))
      );
      if (mfgIdle || missingEmpireSupply) {
        if (oldGood === 'Microchips') {
          return { blocker: unit.upgrade_supply_blocker ?? 'Needs 1 Microchip: this unit is unsupplied.', missingNeed: null };
        }
        if (oldGood === 'Steel') {
          return { blocker: unit.upgrade_supply_blocker ?? 'Needs 1 Steel: this unit is unsupplied.', missingNeed: null };
        }
        if (oldGood === 'Munitions') {
          return { blocker: unit.upgrade_supply_blocker ?? 'Needs 1 Munitions: this unit is unsupplied.', missingNeed: null };
        }
        return { blocker: unit.upgrade_supply_blocker ?? 'Needs 1 Machines: this unit is unsupplied.', missingNeed: 'Oil' };
      }
    }
    const iv = view.industry;
    if (needsChip && iv) {
      const { blocker } = projectMicrochips(iv, {
        chips: reservedMicrochips, deployed: reservedMicrochips, machines: reservedMachines - Number(oldGood === 'Machines'),
        steel: reservedSteel - Number(siegeFreesSteel) - Number(oldGood === 'Steel'),
      });
      if (blocker) return { blocker, missingNeed: 'Silicon' };
    }
    if (needsSteel && iv) {
      const steelUsedTotal = (iv.steel_direct_used ?? 0)
        + (iv.steel_reserved ?? 0)
        + iv.machines_used
        + (iv.machines_reserved ?? 0)
        + reservedSteel
        + reservedMachines
        - (siegeFreesSteel ? 1 : 0);
      if (iv.steel_supply - steelUsedTotal < 1) {
        return { blocker: iv.steel_supply === 0 ? 'Needs 1 Steel: build a working Forge.' : 'No Steel to spare after your queued orders.', missingNeed: null };
      }
    }
    if (needsMunitions) {
      const niterReserved = reserved.get('Niter') ?? 0;
      const coalReserved = reserved.get('Coal') ?? 0;
      const niterView = view.supply?.find((s) => s.resource === 'Niter');
      const coalView = view.supply?.find((s) => s.resource === 'Coal');
      const niterSpare = (niterView?.spare ?? 0) - niterReserved;
      const coalSpare = (coalView?.spare ?? 0) - coalReserved;
      if (iv) {
        const mwCap = (iv.munitions_cities?.length ?? 0) * MUNITIONS_PER_WORKS;
        const mwSpare = mwCap - (iv.munitions_used ?? 0) - (iv.munitions_reserved ?? 0) - reservedMunitions;
        if (mwSpare < 1) {
          return { blocker: mwCap === 0 ? 'Needs 1 Munitions: build a Munitions Works.' : 'No Munitions to spare after your queued orders: build another Munitions Works.', missingNeed: null };
        }
        if (niterView && niterSpare < 1) {
          return { blocker: 'No Munitions to spare after your queued orders: no Niter to spare.', missingNeed: 'Niter' };
        }
        if (coalView && coalSpare < 1) {
          return { blocker: 'No Munitions to spare after your queued orders: no Coal to spare.', missingNeed: 'Coal' };
        }
      }
    }
    if (needsMachine) {
      const oilReserved = reserved.get('Oil') ?? 0;
      if (reservedMachines !== 0 || reservedSteel !== 0 || oilReserved !== 0 || stepKind !== newest || Boolean(unit.upgrade_supply_blocker) || Boolean(full)) {
        const oilView = view.supply?.find((s) => s.resource === 'Oil');
        const oilRevealed = Boolean(oilView?.revealed || view.research?.known?.includes('Combustion'));
        const oilSpare = (oilView?.spare ?? 0) - oilReserved;
        if (!oilRevealed && hasViewSupply) {
          return { blocker: 'Needs Machines: Combustion reveals Oil on the map.', missingNeed: 'Oil' };
        }
        if (iv) {
          const factoryCap = iv.factory_cities?.length ?? 0;
          const factorySpare = factoryCap - iv.machines_used - (iv.machines_reserved ?? 0) - reservedMachines;
          const steelRelease = (oldGood === 'Steel' ? 1 : 0) + (siegeFreesSteel ? 1 : 0);
          const steelSpare = iv.steel_supply
            - (iv.steel_direct_used ?? 0)
            - (iv.steel_reserved ?? 0)
            - iv.machines_used
            - (iv.machines_reserved ?? 0)
            - reservedSteel
            - reservedMachines
            + steelRelease;
          if (factorySpare < 1) {
            return { blocker: factoryCap === 0 ? 'Needs 1 Machines: build a working Factory.' : 'No Machines to spare after your queued orders: build another working Factory.', missingNeed: null };
          }
          if (steelSpare < 1) {
            return { blocker: 'No Machines to spare after your queued orders: all Steel in use.', missingNeed: null };
          }
          if (oilSpare < 1) {
            return { blocker: 'No Machines to spare after your queued orders: no Oil to spare.', missingNeed: 'Oil' };
          }
        } else if (oilView && oilSpare < 1) {
          return { blocker: 'No Machines to spare after your queued orders: no Oil to spare.', missingNeed: 'Oil' };
        }
      }
    }
    const stepNeed = primaryUpgradeNeed(stepKind);
    for (const r of addedFor(stepKind)) {
      if (needsMachine && r === 'Oil') continue;
      if (needsMunitions && (r === 'Niter' || r === 'Coal')) continue;
      const rReserved = reserved.get(r) ?? 0;
      if (rReserved === 0 && stepKind === newest && r !== stepNeed && !unit.upgrade_supply_blocker && !full) continue;
      const s = view.supply?.find((e) => e.resource === r);
      if (!s && !hasViewSupply) continue;
      const rSpare = (s?.spare ?? 0) - rReserved;
      if (s?.revealed === false || rSpare < 1) {
        return { blocker: `No ${r} to spare after your queued orders.`, missingNeed: r };
      }
    }
    return null;
  };
  const targetBlocker = stepSupplyBlocker(newest);
  if (targetBlocker === null) {
    return {
      to: newest,
      steps,
      cost: baseCost,
      breakdown,
      addedNeeds: addedFor(newest),
      freedNeeds: freedFor(newest),
      need: primaryUpgradeNeed(newest),
      blocker: null,
      heldBack: full ? null : (unit.upgrade_held_back ?? null),
    };
  }
  const canFallbackSteps = steps.length > 1 && (noGold || stepCosts !== null);
  if (canFallbackSteps) {
    for (let k = steps.length - 1; k >= 1; k--) {
      const stepKind = steps[k - 1]!;
      if (stepSupplyBlocker(stepKind) === null) {
        const isMachinesShort = targetBlocker.blocker.includes('Machines');
        const heldBack = stepKind === unit.upgrade_to && unit.upgrade_held_back
          ? unit.upgrade_held_back
          : industry && unitMicrochipsNeed(newest) && targetBlocker.blocker.includes('Microchip')
            ? { to: newest, need: 'Silicon' as const, supply_need: 'Microchips' as const, reason: targetBlocker.blocker }
          : !isMachinesShort && targetBlocker.missingNeed
            ? { to: newest, need: targetBlocker.missingNeed, reason: targetBlocker.blocker }
            : null;
        return {
          to: stepKind,
          steps: steps.slice(0, k),
          cost: costFor(k),
          breakdown,
          addedNeeds: addedFor(stepKind),
          freedNeeds: freedFor(stepKind),
          need: primaryUpgradeNeed(stepKind),
          blocker: null,
          heldBack,
        };
      }
    }
  }
  // The step and its reason both come from what is left after the queued orders.
  const next = steps[0]!;
  const short = stepSupplyBlocker(next);
  return short ? blockedPlan(next, unit.upgrade_supply_blocker ?? short.blocker) : blockedPlan(newest, targetBlocker.blocker);
}

/** Live upgrade target `unit` can legally upgrade into right now (tech, territory/city, Gold, and live supply/Machines), or null if blocked. */
export function eligibleUpgradeTarget(
  unit: UnitView,
  view: PlayerView,
  gold: number,
  reserved: ReadonlyMap<Resource, number> = new Map(),
  reservedMachines = 0,
  reservedSteel = 0,
  reservedMunitions = 0,
  reservedMicrochips = 0,
): UnitKind | null {
  const plan = resolveUpgradePlan(unit, view, reserved, reservedMachines, reservedSteel, reservedMunitions, reservedMicrochips);
  if (!plan || plan.blocker) return null;
  const tech = unitRequires(plan.to, isIndustryMode(view));
  if (tech && !view.research.known.includes(tech)) return null;
  const noGold = isNoGoldPlayer(view, unit.owner);
  const inUnannexedOutpost = view.cities.some(
    (c) => c.owner === unit.owner
      && c.detail?.disposition != null && c.detail.disposition !== 'Annexed'
      && ((c.pos.q === unit.pos.q && c.pos.r === unit.pos.r)
        || c.detail.territory.some((h) => h.q === unit.pos.q && h.r === unit.pos.r)),
  );
  if (inUnannexedOutpost) return null;
  const inOwnCity = view.cities.some((c) => c.owner === unit.owner && c.pos.q === unit.pos.q && c.pos.r === unit.pos.r);
  const inTerritory = view.tiles[tileIndex(unit.pos, view.width, view.height)]?.owner === view.me;
  if (!(noGold ? inOwnCity : inTerritory)) return null;
  if (noGold) {
    return unit.upgrade_cost === null && !unit.upgrade_supply_blocker ? null : plan.to;
  }
  return plan.cost !== null && gold >= plan.cost ? plan.to : null;
}

function otherProcessors(producing: Map<number, ProductionItem | null>, city: number, item: ProductionItem) {
  let count = 0;
  for (const [id, build] of producing) if (id !== city && sameItem(build, item)) count++;
  return count;
}

/** Core `rules/mod.rs::resolve_turn`: unit orders (including Siege and land upgrades),
 * `cities::apply_city_orders` in list order, then `air::resolve_ranged_phase` upgrades by plane id.
 * Prices come only from the core view's quotes, never from copied game rules. */
export function pendingSpend(view: PlayerView, orders: Order[], errors: OrderError[]) {
  const rejected = new Set(errors.map((error) => error.index));
  const disbandedAircraft = queuedAircraftDisbands(view, orders, errors);
  const released = new Map<Resource, number>();
  for (const aircraft of disbandedAircraft) {
    for (const need of unitNeedsFor(view, aircraft.kind)) {
      released.set(need, (released.get(need) ?? 0) + 1);
    }
  }
  const cities = view.cities ?? [];
  const units = view.units ?? [];
  const industry = isIndustryMode(view);
  const rank = (order: SpendOrder, index: number): [number, number] => [phase(order), order.type === 'UpgradeAircraft' ? order.plane : index];
  const earlier = (a: SpendOrder, ai: number, b: SpendOrder, bi: number) => {
    const [ap, an] = rank(a, ai), [bp, bn] = rank(b, bi);
    return ap < bp || (ap === bp && an < bn);
  };
  const runningNet = new Map<Resource, number>();
  const runningAdded = new Map<Resource, number>();
  const supplyAddedParts = new Map<Resource, [string, number][]>();
  let runningMachinesDelta = 0;
  let runningSteelDelta = 0;
  let runningSteelDemand = 0;
  let runningMunitionsDelta = 0;
  const bump = (map: Map<Resource, number>, r: Resource, n: number) => map.set(r, (map.get(r) ?? 0) + n);

  let runningMicrochipsDelta = 0;
  const startingChips = view.industry ? chipCommitments(view.industry) : 0;
  const changeChips = (count: number) => {
    const before = startingChips + runningMicrochipsDelta;
    runningMicrochipsDelta += count;
    const batches = chipBatches(before + count) - chipBatches(before);
    if (!batches) return;
    runningMachinesDelta += batches;
    bump(runningNet, 'Silicon', batches);
    bump(runningNet, 'Oil', batches * (view.industry?.nuclear_fission ? 1 : 2));
  };

  // Replay Phase 0 unit actions (DisbandUnit, UpgradeUnit, UpgradeSiege) sequentially in list order
  // (core `rules/units.rs:638-660`), resolving each multi-step UpgradeUnit against prior disbands,
  // Gold spend, and supply/Steel/Munitions/Machines reservations.
  let remaining = view.economy?.gold ?? 0;
  const entries: { order: SpendOrder; index: number; gold: number; supplies: Resource[]; addsMunitions?: boolean; addsChip?: boolean }[] = [];
  const affordableSpend = new Set<number>();
  const resolvedUpgrades = new Map<number, ResolvedUpgradePlan>();
  const phase0NetBefore = new Map<number, Map<Resource, number>>();
  const phase0MachinesBefore = new Map<number, number>();
  const phase0SteelBefore = new Map<number, number>();
  const phase0MicrochipsBefore = new Map<number, number>();
  const phase0MunitionsBefore = new Map<number, number>();
  const disbandedUnits = validDisbands(view, orders, errors);
  const appliedDisbands = new Set<number>();
  const disbandedAirById = new Map(disbandedAircraft.map((a) => [a.id, a]));
  const actedPhase0 = new Set<number>();
  for (let i = 0; i < orders.length; i++) {
    const order = orders[i]!;
    const uid = actionUnit(order);
    if (uid !== null) {
      const ownUnitOrAir = units.some((u) => u.id === uid && u.owner === view.me) || disbandedAirById.has(uid);
      if (ownUnitOrAir) {
        if (actedPhase0.has(uid)) continue;
        actedPhase0.add(uid);
      }
    }
    if (rejected.has(i)) continue;
    if (order.type === 'DisbandUnit') {
      if (disbandedUnits.has(order.unit) && !appliedDisbands.has(order.unit)) {
        appliedDisbands.add(order.unit);
        const u = units.find((x) => x.id === order.unit && x.owner === view.me);
        if (u && u.kind) {
          for (const need of unitNeedsFor(view, u.kind)) bump(runningNet, need, -1);
          if (industry) {
            if (unitSteelNeed(u.kind)) runningSteelDemand -= 1;
            if (unitMicrochipsNeed(u.kind)) changeChips(-1);
            if (unitMunitionsNeed(u.kind)) runningMunitionsDelta -= 1;
            if (unitMachinesNeed(u.kind)) runningMachinesDelta -= 1;
          }
          if (u.siege && SIEGE_USES_IRON) {
            if (industry) runningSteelDemand -= 1;
            else bump(runningNet, 'Iron', -1);
          }
        }
      } else if (disbandedAirById.has(order.unit) && !appliedDisbands.has(order.unit)) {
        appliedDisbands.add(order.unit);
        const a = disbandedAirById.get(order.unit)!;
        for (const need of unitNeedsFor(view, a.kind)) bump(runningNet, need, -1);
        if (industry && unitMachinesNeed(a.kind)) runningMachinesDelta -= 1;
        if (industry && unitMicrochipsNeed(a.kind)) changeChips(-1);
        if (industry && unitMunitionsNeed(a.kind)) runningMunitionsDelta -= 1;
      }
    } else if (order.type === 'UpgradeUnit') {
      phase0NetBefore.set(i, new Map(runningNet));
      phase0MachinesBefore.set(i, runningMachinesDelta);
      phase0SteelBefore.set(i, runningSteelDemand);
      phase0MicrochipsBefore.set(i, runningMicrochipsDelta);
      phase0MunitionsBefore.set(i, runningMunitionsDelta);
      const u = units.find((x) => x.id === order.unit && x.owner === view.me);
      const plan = u ? resolveUpgradePlan(u, view, runningNet, runningMachinesDelta, runningSteelDemand, runningMunitionsDelta, runningMicrochipsDelta) : null;
      const gold = plan?.cost ?? u?.upgrade_breakdown?.total ?? u?.upgrade_cost ?? 0;
      const supplies = plan ? plan.addedNeeds : (u?.upgrade_need ? [u.upgrade_need] : []);
      if (gold <= remaining) {
        remaining -= gold;
        if (plan) resolvedUpgrades.set(i, plan);
        affordableSpend.add(i);
        entries.push({ order, index: i, gold, supplies });
        for (const r of supplies) bump(runningNet, r, 1);
        if (u && plan) {
          for (const freedNeed of plan.freedNeeds) bump(runningNet, freedNeed, -1);
          if (industry && u.kind) {
            runningSteelDemand += (unitSteelNeed(plan.to) ? 1 : 0) - (unitSteelNeed(u.kind) ? 1 : 0);
            changeChips(Number(unitMicrochipsNeed(plan.to)) - Number(unitMicrochipsNeed(u.kind)));
            runningMunitionsDelta += (unitMunitionsNeed(plan.to) ? 1 : 0) - (unitMunitionsNeed(u.kind) ? 1 : 0);
            runningMachinesDelta += (unitMachinesNeed(plan.to) ? 1 : 0) - (unitMachinesNeed(u.kind) ? 1 : 0);
          }
          if (u.siege && SIEGE_USES_IRON && builtInSiege(plan.to)) {
            if (industry) runningSteelDemand -= 1;
            else bump(runningNet, 'Iron', -1);
          }
        }
      }
    } else if (order.type === 'UpgradeSiege') {
      phase0NetBefore.set(i, new Map(runningNet));
      phase0MachinesBefore.set(i, runningMachinesDelta);
      phase0SteelBefore.set(i, runningSteelDemand);
      phase0MicrochipsBefore.set(i, runningMicrochipsDelta);
      phase0MunitionsBefore.set(i, runningMunitionsDelta);
      const gold = units.find((u) => u.id === order.unit)?.siege_offer?.price.total ?? 0;
      const supplies: Resource[] = SIEGE_USES_IRON && !industry ? ['Iron'] : [];
      if (gold <= remaining) {
        remaining -= gold;
        affordableSpend.add(i);
        entries.push({ order, index: i, gold, supplies });
        for (const r of supplies) bump(runningNet, r, 1);
        if (SIEGE_USES_IRON && industry) runningSteelDemand += 1;
      }
    } else if (order.type === 'RemoveSiege') {
      if (SIEGE_USES_IRON && units.some((u) => u.id === order.unit && u.owner === view.me && u.siege)) {
        if (industry) runningSteelDemand -= 1;
        else bump(runningNet, 'Iron', -1);
      }
    }
  }
  const phase0NetEnd = new Map(runningNet);
  const phase0MachinesEnd = runningMachinesDelta;
  const phase0SteelEnd = runningSteelDemand;
  const phase0MicrochipsEnd = runningMicrochipsDelta;
  const phase0MunitionsEnd = runningMunitionsDelta;

  // Quote Phase 1 (`BuyItem`, `BuyTile`) and Phase 2 (`UpgradeAircraft`) spend orders against the
  // treasury remaining after Phase 0.
  const quoteLate = (order: Extract<SpendOrder, { type: 'BuyItem' | 'BuyTile' | 'UpgradeAircraft' }>, index: number): { gold: number; supplies: Resource[]; addsMunitions?: boolean; addsChip?: boolean } => {
    if (order.type === 'UpgradeAircraft') {
      const plane = view.aircraft?.find((a) => a.id === order.plane);
      const option = plane?.upgrade_options?.find((o) => (order.to ? o.via === order.to : true));
      const oldNeeds = plane ? unitNeedsFor(view, plane.kind) : [];
      const newNeeds = option ? unitNeedsFor(view, option.to) : [];
      return { gold: option?.cost ?? plane?.upgrade_cost ?? 0, supplies: newNeeds.filter((r) => !oldNeeds.includes(r)),
        addsChip: industry && !!plane && !!option && unitMicrochipsNeed(option.to) && !unitMicrochipsNeed(plane.kind),
        addsMunitions: industry && !!plane && !!option && unitMunitionsNeed(option.to) && !unitMunitionsNeed(plane.kind) };
    }
    if (order.type === 'BuyTile') return { gold: cities.find((c) => c.id === order.city)?.detail?.buyable_tiles.find((b) => hexEq(b.tile, order.tile))?.price ?? 0, supplies: [] };
    const option = cities.find((c) => c.id === order.city)?.detail?.options.find((o) => sameItem(o.item, order.item));
    const gold = option ? quotedBuyCost(option, orders, errors, index) ?? 0 : 0;
    const needs = optionNeeds(view, option, order.item);
    return { gold, supplies: needs };
  };
  const lateQuoted = orders.flatMap((order, index) => (
    !rejected.has(index) && (order.type === 'BuyItem' || order.type === 'BuyTile' || order.type === 'UpgradeAircraft')
      ? [{ order, index, ...quoteLate(order, index) }]
      : []
  ));
  lateQuoted.sort((a, b) => { const [ap, an] = rank(a.order, a.index), [bp, bn] = rank(b.order, b.index); return ap - bp || an - bn; });
  // Air validation checks the starting treasury; at resolution it runs after city spending.
  // A later unaffordable order therefore reserves neither Gold nor supply.
  for (const entry of lateQuoted) {
    if (entry.gold > remaining) continue;
    remaining -= entry.gold;
    affordableSpend.add(entry.index);
    entries.push(entry);
  }

  // Replay each owned city's effective active build and queue tail in city-order sequence
  // (core `rules/cities.rs:450-485`): buying the active building/wonder/improvement finishes it
  // immediately, clears `producing` (so it ceases to count as replaceable build credit), and
  // advances the queue to the first startable item.
  const effectiveProducing = new Map<number, ProductionItem | null>();
  const effectiveQueue = new Map<number, ProductionItem[]>();
  const effectiveAutomation = new Map<number, CityBuildFocus | null>();
  const effectiveAutoQueued = new Map<number, ProductionItem | null>();
  const cityById = new Map<number, CityView>();
  for (const c of cities) {
    if (c.owner === view.me && c.detail) {
      cityById.set(c.id, c);
      effectiveProducing.set(c.id, c.detail.producing ?? null);
      effectiveQueue.set(c.id, [...(c.detail.production_queue ?? [])]);
      effectiveAutomation.set(c.id, c.detail.build_automation ?? null);
      effectiveAutoQueued.set(c.id, c.detail.auto_queued ?? null);
    }
  }
  const mePlayer = (view.players ?? []).find((p) => p.id === view.me);
  const faction = mePlayer?.faction;
  const germanyDoubleSupply = faction === 'Germany'
    && !view.rule_experiments?.faction_rules_off?.includes('germany_double_supply');
  const steamIronBonus = (r: Resource) =>
    industry && r === 'Iron' && Boolean(view.research?.known?.includes('SteamPower')) ? 2 : 0;
  const depositSupplyGain = (r: Resource, mined: boolean) =>
    (SUPPLY_PER_DEPOSIT + (mined ? SUPPLY_PER_MINE + steamIronBonus(r) : 0)) * (germanyDoubleSupply ? 2 : 1);
  const mineSupplyGain = (r: Resource) =>
    (SUPPLY_PER_MINE + steamIronBonus(r)) * (germanyDoubleSupply ? 2 : 1);
  const factoryIds = new Set(view.industry?.factory_cities ?? []);
  const munitionsIds = new Set(view.industry?.munitions_cities ?? []);
  const runningDiverted = new Set<number>();
  const runningFactories = new Set(factoryIds);
  const runningChipFabs = new Set(view.industry?.chip_fab_cities ?? []);
  const runningMunitionsWorks = new Set(munitionsIds);
  const runningBuildings = new Map<number, Set<BuildingKind>>();
  const boughtBuildingsInCity = new Set<number>();
  const boughtTiles = new Set<string>();
  const minedTiles = new Set<string>();
  const hexKey = (h: Hex) => `${h.q},${h.r}`;
  // Track remaining unfilled outgoing export lease capacity per resource (core `effective_resource_transfers`):
  // newly bought deposits/mines expand exportable deposit supply and feed active unfilled leases first;
  // synthetic Haber–Bosch Niter is not exportable (`deposits_only`).
  const unfilledExports = new Map<Resource, { toFaction: string; turnsLeft: number; remaining: number }[]>();
  const resourceDeals = view.diplomacy?.resource_deals ?? [];
  if (resourceDeals.length) {
    const startExported = new Map<Resource, number>();
    for (const sv of view.supply ?? []) {
      const exported = sv.supplied.parts
        .filter(([label, v]) => label.startsWith('Exported to ') && v < 0)
        .reduce((sum, [, v]) => sum - v, 0);
      if (exported > 0) startExported.set(sv.resource, exported);
    }
    const remStart = new Map(startExported);
    for (const deal of resourceDeals) {
      if (deal.from !== view.me || deal.turns_left <= 0 || deal.amount <= 0 || !isStrategic(deal.resource)) continue;
      const target = (view.players ?? []).find((p) => p.id === deal.to);
      if (!target?.alive || atWar(view, deal.to)) continue;
      const toFaction = FACTION_INFO[target.faction]?.name ?? target.faction;
      // Whether a running deal's road is open is told, not read off the known roads.
      if (view.diplomacy?.blocked_partners?.includes(deal.to)) continue;
      const already = remStart.get(deal.resource) ?? 0;
      const deliveredStart = Math.min(deal.amount, already);
      remStart.set(deal.resource, already - deliveredStart);
      const unfilled = deal.amount - deliveredStart;
      if (unfilled > 0) {
        const list = unfilledExports.get(deal.resource) ?? [];
        list.push({ toFaction, turnsLeft: deal.turns_left, remaining: unfilled });
        unfilledExports.set(deal.resource, list);
      }
    }
  }
  const addSupplyGain = (r: Resource, amount: number, label: string, exportable = false) => {
    if (amount <= 0) return;
    const list = supplyAddedParts.get(r) ?? [];
    list.push([label, amount]);
    let exportTaken = 0;
    if (exportable) {
      let left = amount;
      for (const deal of unfilledExports.get(r) ?? []) {
        if (left <= 0) break;
        const taken = Math.min(left, deal.remaining);
        if (taken <= 0) continue;
        deal.remaining -= taken;
        left -= taken;
        exportTaken += taken;
        const turnsWord = deal.turnsLeft === 1 ? 'turn' : 'turns';
        list.push([`Additional export to ${deal.toFaction} (${deal.turnsLeft} ${turnsWord})`, -taken]);
      }
    }
    supplyAddedParts.set(r, list);
    const netAmount = amount - exportTaken;
    if (netAmount > 0) {
      runningAdded.set(r, (runningAdded.get(r) ?? 0) + netAmount);
    }
  };
  for (const c of cities) {
    if (c.owner !== view.me || !c.detail) continue;
    runningBuildings.set(c.id, new Set(c.detail.buildings ?? []));
    const hasFactory = view.industry ? factoryIds.has(c.id) : Boolean(c.detail.buildings?.includes('Factory'));
    if (hasFactory) runningFactories.add(c.id);
    const hasMw = view.industry ? munitionsIds.has(c.id) : Boolean(c.detail.buildings?.includes('MunitionsWorks'));
    if (hasMw) runningMunitionsWorks.add(c.id);
    if (c.detail.buildings?.includes('HaberBoschPlant') || isPlant(c.detail.producing)) runningDiverted.add(c.id);
  }
  const buildingSatisfies = (built: BuildingKind, required: BuildingKind): boolean => {
    for (let b: BuildingKind | undefined = built; b; b = BUILDING_STATS[b]?.predecessor) {
      if (b === required) return true;
    }
    return false;
  };
  const hasBuilding = (cityId: number, required: BuildingKind): boolean => {
    const built = runningBuildings.get(cityId);
    if (!built) return false;
    for (const b of built) {
      if (buildingSatisfies(b, required)) return true;
    }
    return false;
  };
  const installBuilding = (cityId: number, building: BuildingKind) => {
    if (building === 'UpgradeWalls') return;
    const set = runningBuildings.get(cityId);
    if (!set) return;
    const family = buildingFamily(building);
    for (const existing of [...set]) {
      if (buildingFamily(existing) === family) set.delete(existing);
    }
    set.add(building);
    boughtBuildingsInCity.add(cityId);
  };
  const tileOccupiedByEnemy = (at: Hex): boolean => {
    if (cities.some((c) => c.owner === view.me && hexEq(c.pos, at))) return false;
    if (view.barbarian_camps?.some((camp) => hexEq(camp.pos, at))) return true;
    return units.some((u) => hexEq(u.pos, at) && !disbandedUnits.has(u.id) && (isBarbarian(u.owner) || (u.military && atWar(view, u.owner))));
  };
  const depositSuppressed = (c: CityView): boolean => {
    if (!view.rule_experiments?.provinces) return false;
    if (!c.detail?.disposition || c.detail.disposition === 'Annexed') return false;
    return !units.some((u) => u.owner === view.me && u.military && hexEq(u.pos, c.pos) && !disbandedUnits.has(u.id));
  };
  const switchCityBuild = (cityId: number, nextItem: ProductionItem | null) => {
    const prev = effectiveProducing.get(cityId) ?? null;
    if (sameItem(prev, nextItem)) return;
    for (const r of itemNeedsFor(view, prev)) bump(runningNet, r, -1);
    for (const r of itemNeedsFor(view, nextItem)) bump(runningNet, r, 1);
    if (industry) {
      if (prev && itemSteelNeed(prev)) runningSteelDemand -= 1;
      if (nextItem && itemSteelNeed(nextItem)) runningSteelDemand += 1;
      changeChips(Number(!!nextItem && itemMicrochipsNeed(nextItem)) - Number(!!prev && itemMicrochipsNeed(prev)));
      if (prev && itemMunitionsNeed(prev)) runningMunitionsDelta -= 1;
      if (nextItem && itemMunitionsNeed(nextItem)) runningMunitionsDelta += 1;
      if (prev && itemMachinesNeed(prev)) runningMachinesDelta -= 1;
      if (nextItem && itemMachinesNeed(nextItem)) runningMachinesDelta += 1;
      const hasBuiltPlant = hasBuilding(cityId, 'HaberBoschPlant');
      if (runningFactories.has(cityId) && !hasBuiltPlant) {
        if (isPlant(prev) && !isPlant(nextItem) && runningDiverted.has(cityId)) {
          runningDiverted.delete(cityId);
          runningSteelDelta += 1;
        } else if (!isPlant(prev) && isPlant(nextItem) && !runningDiverted.has(cityId)) {
          runningDiverted.add(cityId);
          runningSteelDelta -= 1;
        }
      }
    }
    effectiveProducing.set(cityId, nextItem);
  };
  const chipBlocker = (releaseMachines: number, extraFabs = 0) => {
    const iv = view.industry;
    if (!iv) return null;
    const projection = projectMicrochips(iv, {
      chips: runningMicrochipsDelta, deployed: phase0MicrochipsEnd, machines: runningMachinesDelta - releaseMachines,
      steel: runningSteelDemand - runningSteelDelta,
      factories: runningFactories.size - factoryIds.size, fabs: runningChipFabs.size - (iv.chip_fab_cities?.length ?? 0) + extraFabs,
      oil: runningAdded.get('Oil'), silicon: runningAdded.get('Silicon'),
    });
    return extraFabs ? projection.fabBlocker : projection.blocker;
  };
  const canStartQueued = (c: CityView, item: ProductionItem): boolean => {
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
    if (opt?.resource_blocker?.startsWith("This city's ") || opt?.resource_blocker?.includes('Combustion reveals Oil')) {
      return false;
    }
    if (opt?.resource_blocker?.startsWith('Needs a working Factory') && !runningFactories.has(c.id)) {
      return false;
    }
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
          let owned = 0;
          for (const cityId of runningBuildings.keys()) {
            if (hasBuilding(cityId, req)) owned += 1;
          }
          if (owned < count) return false;
        }
      }
    } else if (item.kind === 'Unit') {
      if (industry && unitMachinesNeed(item.unit) && !runningFactories.has(c.id)) return false;
      if (item.unit === 'Settler' && c.population < 2) return false;
    }
    if (industry && isPlant(item)) {
      const iv = view.industry;
      if (!iv || !runningFactories.has(c.id)) return false;
      const diverted = runningDiverted.has(c.id) ? 0 : 1;
      const steelCommitted = (iv.steel_direct_used ?? 0)
        + (iv.steel_reserved ?? 0)
        + runningSteelDemand
        + iv.machines_used
        + (iv.machines_reserved ?? 0)
        + runningMachinesDelta;
      return (iv.steel_supply + runningSteelDelta) - diverted >= steelCommitted;
    }
    const isSteel = industry && itemSteelNeed(item);
    const isMunitions = industry && itemMunitionsNeed(item);
    const isMachines = industry && itemMachinesNeed(item);
    const needs = opt ? optionNeeds(view, opt, item) : itemNeedsFor(view, item);
    if (isSteel) {
      const iv = view.industry;
      const ironView = view.supply?.find((e) => e.resource === 'Iron');
      if (ironView && !ironView.revealed) return false;
      if (iv) {
        const availSteel = iv.steel_supply
          + runningSteelDelta
          - (iv.steel_direct_used ?? 0)
          - (iv.steel_reserved ?? 0)
          - runningSteelDemand
          - iv.machines_used
          - (iv.machines_reserved ?? 0)
          - runningMachinesDelta;
        if (availSteel <= 0) return false;
      }
    }
    if (industry && itemMicrochipsNeed(item) && chipBlocker(0)) return false;
    if (industry && item.kind === 'Building' && item.building === 'ChipFab') return !chipBlocker(0, 1 + otherProcessors(effectiveProducing, c.id, item));
    const newWorks = industry && item.kind === 'Building' && item.building === 'MunitionsWorks';
    if (isMunitions || newWorks) {
      const iv = view.industry;
      const niterView = view.supply?.find((e) => e.resource === 'Niter');
      const coalView = view.supply?.find((e) => e.resource === 'Coal');
      const niterRevealed = Boolean(niterView?.revealed || view.research?.known?.includes('Gunpowder'));
      const coalRevealed = Boolean(coalView?.revealed || view.research?.known?.includes('Machinery'));
      if (!niterRevealed || !coalRevealed) return false;
      const availNiter = (niterView?.spare ?? 0) + (runningAdded.get('Niter') ?? 0) - (runningNet.get('Niter') ?? 0);
      const availCoal = (coalView?.spare ?? 0) + (runningAdded.get('Coal') ?? 0) - (runningNet.get('Coal') ?? 0);
      if (availNiter <= 0 || availCoal <= 0) return false;
      if (iv) {
        const availMw = runningMunitionsWorks.size * MUNITIONS_PER_WORKS - (iv.munitions_used ?? 0) - (iv.munitions_reserved ?? 0) - runningMunitionsDelta;
        if (newWorks) return Math.min(availNiter, availCoal) > availMw + otherProcessors(effectiveProducing, c.id, item) * MUNITIONS_PER_WORKS;
        if (availMw <= 0) return false;
      }
    }
    if (isMachines) {
      const iv = view.industry;
      const oilView = view.supply?.find((e) => e.resource === 'Oil');
      const oilRevealed = Boolean(oilView?.revealed || view.research?.known?.includes('Combustion'));
      if (!oilRevealed) return false;
      const availOil = (oilView?.spare ?? 0) + (runningAdded.get('Oil') ?? 0) - (runningNet.get('Oil') ?? 0);
      if (availOil <= 0) return false;
      if (iv) {
        const factoryCap = runningFactories.size;
        const steelAvail = Math.max(
          0,
          iv.steel_supply + runningSteelDelta - (iv.steel_direct_used ?? 0) - (iv.steel_reserved ?? 0) - runningSteelDemand,
        );
        const availMachines = Math.min(factoryCap, steelAvail) - (iv.machines_used + (iv.machines_reserved ?? 0) + runningMachinesDelta);
        if (availMachines <= 0) return false;
      }
    }
    const checked = needs.filter((r) => !(isMachines && r === 'Oil') && !(isMunitions && (r === 'Niter' || r === 'Coal')));
    for (const r of checked) {
      const s = view.supply?.find((e) => e.resource === r);
      const avail = (s?.spare ?? 0) + (runningAdded.get(r) ?? 0) - (runningNet.get(r) ?? 0);
      if (!s?.revealed || avail <= 0) return false;
    }
    return true;
  };
  for (let i = 0; i < orders.length; i++) {
    if (rejected.has(i)) continue;
    const o = orders[i]!;
    if (o.type === 'SetProduction' && effectiveProducing.has(o.city)) {
      effectiveAutoQueued.set(o.city, null);
      effectiveQueue.set(o.city, []);
      switchCityBuild(o.city, o.item);
    } else if (o.type === 'SetProductionQueue' && effectiveProducing.has(o.city)) {
      effectiveAutoQueued.set(o.city, null);
      switchCityBuild(o.city, o.queue[0] ?? null);
      effectiveQueue.set(o.city, o.queue.slice(1));
    } else if (o.type === 'SetCityAutomation' && effectiveProducing.has(o.city)) {
      const prevFocus = effectiveAutomation.get(o.city) ?? null;
      const nextFocus = o.focus ?? null;
      const tail = effectiveQueue.get(o.city) ?? [];
      if (prevFocus !== nextFocus) {
        const aq = effectiveAutoQueued.get(o.city) ?? null;
        if (aq && tail.length > 0 && sameItem(tail[tail.length - 1]!, aq)) {
          tail.pop();
        }
        effectiveAutoQueued.set(o.city, null);
      }
      effectiveAutomation.set(o.city, nextFocus);
      if (nextFocus && o.picked) {
        effectiveAutoQueued.set(o.city, tail.length > 0 && sameItem(tail[tail.length - 1]!, o.picked) ? o.picked : null);
      }
    } else if (o.type === 'SetCityDisposition' && o.disposition === 'Occupy' && effectiveProducing.has(o.city)) {
      effectiveAutoQueued.set(o.city, null);
      effectiveQueue.set(o.city, []);
      switchCityBuild(o.city, null);
    } else if (o.type === 'BuyTile' && affordableSpend.has(i)) {
      const c = cityById.get(o.city);
      const t = view.tiles?.[tileIndex(o.tile, view.width, view.height)];
      const tk = hexKey(o.tile);
      if (c && t && t.owner !== view.me && !boughtTiles.has(tk)) {
        boughtTiles.add(tk);
        const r = t.resource;
        if (
          r && isStrategic(r)
          && view.supply?.find((s) => s.resource === r)?.revealed
          && !tileOccupiedByEnemy(o.tile)
          && !depositSuppressed(c)
        ) {
          const mined = Boolean(t.improvement && t.improvement.kind === improvementKindFor(r) && !t.improvement.pillaged);
          addSupplyGain(r, depositSupplyGain(r, mined), `Buying ${RESOURCE_INFO[r].name} deposit in ${c.name}`, true);
        }
      }
    } else if (o.type === 'BuyItem' && affordableSpend.has(i)) {
      const entry = entries.find((e) => e.index === i);
      if (entry) {
        for (const r of entry.supplies) bump(runningNet, r, 1);
      }
      if (industry) {
        if (itemSteelNeed(o.item)) runningSteelDemand += 1;
        if (itemMicrochipsNeed(o.item)) changeChips(1);
        if (itemMunitionsNeed(o.item)) runningMunitionsDelta += 1;
        if (itemMachinesNeed(o.item)) runningMachinesDelta += 1;
      }
      const c = cityById.get(o.city);
      const hadForgeBefore = c ? hasBuilding(c.id, 'Forge') : false;
      const hadPlantBefore = c ? hasBuilding(c.id, 'HaberBoschPlant') : false;
      if (c && (o.item.kind === 'Building' || o.item.kind === 'Wonder')) {
        installBuilding(c.id, o.item.building);
      }
      if (c && o.item.kind === 'Improvement') {
        const impTile = o.item.tile;
        const impKind = o.item.improvement;
        const t = view.tiles?.[tileIndex(impTile, view.width, view.height)];
        const tk = hexKey(impTile);
        const r = t?.resource;
        if (
          t && r && isStrategic(r)
          && impKind === improvementKindFor(r)
          && view.supply?.find((s) => s.resource === r)?.revealed
          && (t.owner === view.me || boughtTiles.has(tk))
          && !minedTiles.has(tk)
          && !tileOccupiedByEnemy(impTile)
          && !depositSuppressed(c)
        ) {
          const isCentre = cities.some((x) => x.owner === view.me && hexEq(x.pos, impTile));
          const alreadyMined = isCentre || Boolean(t.improvement && t.improvement.kind === impKind && !t.improvement.pillaged);
          if (!alreadyMined) {
            minedTiles.add(tk);
            addSupplyGain(r, mineSupplyGain(r), `Buying ${itemName(o.item, faction)} in ${c.name}`, true);
          }
        }
      }
      if (industry && c) {
        if (o.item.kind === 'Building' && o.item.building === 'Forge' && !hadForgeBefore && !(c.detail?.resistance ?? 0) && (!c.detail?.disposition || c.detail.disposition === 'Annexed')) {
          runningSteelDelta += 1;
        }
        if (o.item.kind === 'Building' && o.item.building === 'ChipFab' && !(c.detail?.resistance ?? 0) && (!c.detail?.disposition || c.detail.disposition === 'Annexed')) {
          runningChipFabs.add(c.id);
        }
        if (o.item.kind === 'Building' && o.item.building === 'MunitionsWorks' && !runningMunitionsWorks.has(c.id) && !(c.detail?.resistance ?? 0) && (!c.detail?.disposition || c.detail.disposition === 'Annexed')) {
          runningMunitionsWorks.add(c.id);
        }
        if (o.item.kind === 'Building' && o.item.building === 'Factory' && !runningFactories.has(c.id) && !(c.detail?.resistance ?? 0) && (!c.detail?.disposition || c.detail.disposition === 'Annexed')) {
          runningFactories.add(c.id);
        }
        if (isPlant(o.item)) {
          if (runningFactories.has(c.id) && !runningDiverted.has(c.id)) {
            runningDiverted.add(c.id);
            runningSteelDelta -= 1;
          }
          if (runningFactories.has(c.id) && !hadPlantBefore) {
            addSupplyGain('Niter', NITER_PER_PLANT, 'Queued: Synthetic ammonia (Haber–Bosch)');
          }
        }
      }
      if (c && isConstructedItem(o.item)) {
        const wasActive = sameItem(effectiveProducing.get(o.city) ?? null, o.item);
        const tail = effectiveQueue.get(o.city) ?? [];
        const isUpgradeWalls = o.item.kind === 'Building' && o.item.building === 'UpgradeWalls';
        if (isUpgradeWalls) {
          if (!wasActive) {
            const idx = tail.findIndex((q) => sameItem(q, o.item));
            if (idx >= 0) tail.splice(idx, 1);
          }
        } else {
          for (let j = tail.length - 1; j >= 0; j--) {
            if (sameItem(tail[j]!, o.item)) tail.splice(j, 1);
          }
        }
        if (wasActive) {
          switchCityBuild(o.city, null);
          const nextIdx = tail.findIndex((q) => canStartQueued(c, q));
          if (nextIdx >= 0) {
            const [nextItem] = tail.splice(nextIdx, 1);
            if (sameItem(effectiveAutoQueued.get(o.city) ?? null, nextItem!)) {
              effectiveAutoQueued.set(o.city, null);
            }
            switchCityBuild(o.city, nextItem!);
          }
        }
      }
    }
  }
  // Air upgrades run after the cities. Each new bomber holds a Works slot as well as both inputs.
  if (industry) {
    for (const entry of entries) {
      if (entry.order.type !== 'UpgradeAircraft') continue;
      // Upgrading a propeller aircraft releases its Machines before allocating its Microchip.
      if (entry.addsChip) {
        runningMachinesDelta -= 1;
        bump(runningNet, 'Oil', -1);
        changeChips(1);
      }
      if (entry.addsMunitions) runningMunitionsDelta += 1;
      for (const r of entry.supplies) bump(runningNet, r, 1);
    }
  }
  const airSpare = (r: Resource) => (view.supply?.find((row) => row.resource === r)?.spare ?? 0)
    + (runningAdded.get(r) ?? 0) - (runningNet.get(r) ?? 0);
  const airChipBlocker = industry ? chipBlocker(1) : null;
  const airMunitions = industry ? Math.min(
    runningMunitionsWorks.size * MUNITIONS_PER_WORKS - (view.industry?.munitions_used ?? 0)
      - (view.industry?.munitions_reserved ?? 0) - runningMunitionsDelta,
    airSpare('Coal'), airSpare('Niter'),
  ) : 0;
  const citySupplyDelta = new Map<Resource, number>();
  for (const c of cities) {
    if (c.owner !== view.me || !c.detail) continue;
    const startItem = c.detail.producing ?? null;
    const endItem = effectiveProducing.get(c.id) ?? null;
    if (sameItem(startItem, endItem)) continue;
    for (const startNeed of itemNeedsFor(view, startItem)) {
      citySupplyDelta.set(startNeed, (citySupplyDelta.get(startNeed) ?? 0) - 1);
    }
    for (const endNeed of itemNeedsFor(view, endItem)) {
      citySupplyDelta.set(endNeed, (citySupplyDelta.get(endNeed) ?? 0) + 1);
    }
  }
  const before = (order: SpendOrder, index = orders.length) => {
    const preceding = entries.filter((entry) => earlier(entry.order, entry.index, order, index));
    const map = preceding.reduce((acc, entry) => {
      for (const r of entry.supplies) acc.set(r, (acc.get(r) ?? 0) + 1);
      return acc;
    }, new Map<Resource, number>());
    if (phase(order) >= 2) {
      for (const [r, delta] of citySupplyDelta) {
        if (delta !== 0) map.set(r, (map.get(r) ?? 0) + delta);
      }
    }
    return { gold: (view.economy?.gold ?? 0) - preceding.reduce((n, entry) => n + entry.gold, 0), supply: map };
  };
  const gold = remaining;
  const supply = entries.reduce((map, entry) => {
    for (const r of entry.supplies) map.set(r, (map.get(r) ?? 0) + 1);
    return map;
  }, new Map<Resource, number>());
  for (const [r, delta] of citySupplyDelta) {
    if (delta !== 0) supply.set(r, (supply.get(r) ?? 0) + delta);
  }
  const lateNet = new Map<Resource, number>();
  for (const entry of entries) {
    if (phase(entry.order) === 0) continue;
    for (const r of entry.supplies) bump(lateNet, r, 1);
  }
  for (const [r, delta] of citySupplyDelta) {
    if (delta !== 0) bump(lateNet, r, delta);
  }
  // Shared batches and the Machines freed by a propeller aircraft are already
  // included in the running balances. Per-unit raw supply rows omit both.
  if (industry && (runningMicrochipsDelta || phase0MicrochipsEnd || entries.some((e) => e.addsChip))) {
    for (const resource of ['Oil', 'Silicon'] as const) {
      const net = runningNet.get(resource) ?? 0;
      supply.set(resource, net);
      lateNet.set(resource, net - (phase0NetEnd.get(resource) ?? 0));
    }
  }
  const lateMachinesDelta = runningMachinesDelta - phase0MachinesEnd;
  const lateSteelDemand = runningSteelDemand - phase0SteelEnd;
  const lateMunitionsDelta = runningMunitionsDelta - phase0MunitionsEnd;
  /** Spendable if this action is added now; an already selected action gets its own reservation back. */
  const available = (order: SpendOrder, index = orders.length): { gold: number; supply: Map<Resource, number>; machines: number; steel: number; munitions: number; microchips: number } => {
    const own = entries.find((entry) => entry.index === index && entry.order.type === order.type);
    if (order.type === 'UpgradeUnit' || order.type === 'UpgradeSiege') {
      if (own) {
        const held = new Map(phase0NetBefore.get(own.index) ?? []);
        const machines = industry ? (phase0MachinesBefore.get(own.index) ?? 0) : 0;
        const steel = industry ? (phase0SteelBefore.get(own.index) ?? 0) : 0;
        const munitions = industry ? (phase0MunitionsBefore.get(own.index) ?? 0) : 0;
        const microchips = phase0MicrochipsBefore.get(own.index) ?? 0;
        return { gold: gold + own.gold, supply: held, machines, steel, munitions, microchips };
      }
      // Dispatching via `setUnitOrder` removes any existing unit action for `order.unit`, so
      // quote the actual replacement queue (excluding its own displaced disband/upgrade and
      // remapping error indices) rather than letting a unit spend supply freed by its own disband.
      if (orders.some((o) => actionUnit(o) === order.unit)) {
        const replacedOrders: Order[] = [];
        const indexMap = new Map<number, number>();
        orders.forEach((o, i) => {
          if (actionUnit(o) === order.unit) return;
          indexMap.set(i, replacedOrders.length);
          replacedOrders.push(o);
        });
        const replacedErrors: OrderError[] = [];
        for (const err of errors) {
          const mapped = indexMap.get(err.index);
          if (mapped !== undefined) replacedErrors.push({ ...err, index: mapped });
        }
        return pendingSpend(view, replacedOrders, replacedErrors).available(order, replacedOrders.length);
      }
      const held = new Map(phase0NetEnd);
      for (const [r, delta] of lateNet) {
        if (delta > 0) bump(held, r, delta);
      }
      const machines = industry ? phase0MachinesEnd + Math.max(0, lateMachinesDelta) : 0;
      const steel = industry ? phase0SteelEnd + Math.max(0, lateSteelDemand) + Math.max(0, -runningSteelDelta) : 0;
      const munitions = industry ? phase0MunitionsEnd + Math.max(0, lateMunitionsDelta) : 0;
      const microchips = Math.max(phase0MicrochipsEnd, runningMicrochipsDelta);
      return { gold, supply: held, machines, steel, munitions, microchips };
    }
    const held = new Map(supply);
    let ownMachines = 0;
    let ownSteel = 0;
    let ownMunitions = 0;
    if (own) {
      for (const r of own.supplies) held.set(r, (held.get(r) ?? 0) - 1);
      if (own.addsMunitions) ownMunitions = 1;
      if (industry && own.order.type === 'BuyItem') {
        if (itemMachinesNeed(own.order.item)) ownMachines = 1;
        if (itemSteelNeed(own.order.item)) ownSteel = 1;
        if (itemMunitionsNeed(own.order.item)) ownMunitions = 1;
      }
    }
    const machines = industry ? runningMachinesDelta - ownMachines : 0;
    const steel = industry ? runningSteelDemand - ownSteel + Math.max(0, -runningSteelDelta) : 0;
    const munitions = industry ? runningMunitionsDelta - ownMunitions : 0;
    const microchips = runningMicrochipsDelta - Number(!!own?.addsChip || (own?.order.type === 'BuyItem' && itemMicrochipsNeed(own.order.item)));
    return { gold: gold + (own?.gold ?? 0), supply: held, machines, steel, munitions, microchips };
  };
  return { gold, supply, entries, before, available, airMunitions, airChipBlocker, deployedChipDelta: phase0MicrochipsEnd, disbandedAircraft, released, effectiveProducing, citySupplyDelta, supplyAdded: runningAdded, supplyAddedParts, resolvedUpgrades };
}

/** One queued order or shared batch commitment. Positive amounts consume supply and negative amounts free it. */
export interface PendingSupplyItem {
  resource: Resource;
  delta: number;
  label: string;
  targets: SupplyTarget[];
  /** True for a city production order (Build/Queue) started this turn. */
  isBuild?: boolean;
}

export interface PendingSupply {
  /** Net change to committed supply per resource (> 0 reduces spare, < 0 frees spare). */
  net: Map<Resource, number>;
  /** Extra domestic supply created immediately this turn (e.g. +2 Niter from buying a Haber–Bosch Plant). */
  supplyAdded: Map<Resource, number>;
  /** Count of orders committing supply this turn (for hover summary). */
  queued: Map<Resource, number>;
  /** Count of existing-user releases this turn (disbands and upgrade switches, not cancelled builds). */
  freed: Map<Resource, number>;
  /** Itemized breakdown rows for SupplyTip. */
  entries: PendingSupplyItem[];
  /** Owned cities whose start-of-turn `producing` build was replaced or cleared this turn. */
  replacedCities: Set<number>;
  /** Effective active build per owned city after valid SetProduction/SetProductionQueue orders. */
  effectiveProducing: Map<number, ProductionItem | null>;
  /** Net change to Steel supply from Forge purchases and Haber–Bosch Plant conversions/cancellations this turn. */
  steelSupplyDelta: number;
  /** Net change to direct Steel demand (Steel units and Industry Siege) this turn. */
  steelDemandDelta: number;
  /** Count of orders committing direct Steel this turn. */
  steelQueued: number;
  /** Count of existing-user direct Steel releases this turn (disbands, upgrades, Siege removal). */
  steelFreed: number;
  /** Itemized breakdown rows for SteelTip. */
  steelEntries: { label: string; count: 1 | -1; targets: SupplyTarget[] }[];
  /** Owned cities whose start-of-turn Steel build was replaced or cleared this turn. */
  replacedSteelCities: Set<number>;
  /** Owned cities buying a working Forge this turn (immediately adding 1 Steel). */
  boughtForgeCities: Set<number>;
  /** Net change to committed Munitions in Industry mode (> 0 reduces spare, < 0 frees spare). */
  munitionsDelta: number;
  /** Count of orders committing Munitions this turn. */
  munitionsQueued: number;
  /** Count of existing-user Munitions releases this turn (disbands/upgrades). */
  munitionsFreed: number;
  /** Count of covered (non-idle) Munitions allocations released this turn. */
  munitionsCoveredFreed: number;
  /** Itemized breakdown rows for MunitionsTip. */
  munitionsEntries: { label: string; count: 1 | -1; targets: SupplyTarget[] }[];
  /** Owned cities whose start-of-turn Munitions build was replaced or cleared this turn. */
  replacedMunitionsCities: Set<number>;
  /** Owned cities buying a working Munitions Works this turn. */
  boughtMunitionsWorksCities: Set<number>;
  /** Shared Chip Fab batches, including the ones held by active builds. */
  microchipsDelta: number;
  deployedChipDelta: number;
  microchipsIdleFreed: number;
  microchipsEntries: { label: string; count: 1 | -1; targets: SupplyTarget[] }[];
  replacedMicrochipsCities: Set<number>;
  boughtChipFabCities: Set<number>;
  /** Owned cities buying a working Factory this turn. */
  boughtFactoryCities: Set<number>;
  /** Owned cities buying a Haber–Bosch Plant this turn (immediately diverting Steel and producing Niter). */
  boughtPlantCities: Set<number>;
  /** Net change to committed Machines in Industry mode (> 0 reduces spare, < 0 frees spare). */
  machinesDelta: number;
  /** Count of orders committing Machines this turn. */
  machinesQueued: number;
  /** Count of existing-user Machines releases this turn (disbands). */
  machinesFreed: number;
  /** Count of covered (non-idle) Machines allocations released this turn. */
  machinesCoveredFreed: number;
  /** Itemized breakdown rows for MachinesTip. */
  machinesEntries: { label: string; count: number; targets: SupplyTarget[] }[];
  /** Owned cities whose start-of-turn Machines build was replaced or cleared this turn. */
  replacedMachinesCities: Set<number>;
  /** Adjust a start-of-turn SupplyView to reflect live spare supply left for decisions this turn. */
  effectiveSupply: (s: SupplyView) => SupplyView;
}

const isPlant = (item: ProductionItem | null | undefined): boolean =>
  item?.kind === 'Building' && item.building === 'HaberBoschPlant';

const NITER_PER_PLANT = 2;

/**
 * Strategic supply committed or freed by this turn's valid queued orders (builds, purchases,
 * upgrades, Siege, and disbands), so the top-bar supply chips and city/unit pickers stay in sync.
 */
export function pendingSupply(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[] = []): PendingSupply {
  const orderList = [...orders];
  const errorList = [...errors];
  const spend = pendingSpend(view, orderList, errorList);
  const industry = isIndustryMode(view);
  const cities = view.cities ?? [];
  const units = view.units ?? [];
  const faction = (view.players ?? []).find((p) => p.id === view.me)?.faction;
  const net = new Map<Resource, number>();
  const supplyAdded = spend.supplyAdded;
  const queued = new Map<Resource, number>();
  const freed = new Map<Resource, number>();
  const entries: PendingSupplyItem[] = [];
  const replacedCities = new Set<number>();
  let steelSupplyDelta = 0;
  let steelDemandDelta = 0;
  let steelQueued = 0;
  let steelFreed = 0;
  const steelEntries: { label: string; count: 1 | -1; targets: SupplyTarget[] }[] = [];
  const replacedSteelCities = new Set<number>();
  const boughtForgeCities = new Set<number>();
  let munitionsDelta = 0;
  let munitionsQueued = 0;
  let munitionsFreed = 0;
  let munitionsCoveredFreed = 0;
  const munitionsEntries: { label: string; count: 1 | -1; targets: SupplyTarget[] }[] = [];
  const replacedMunitionsCities = new Set<number>();
  const boughtMunitionsWorksCities = new Set<number>();
  let microchipsIdleFreed = 0;
  const microchipsEntries: PendingSupply['microchipsEntries'] = [];
  const replacedMicrochipsCities = new Set<number>();
  const boughtChipFabCities = new Set<number>();
  const boughtFactoryCities = new Set<number>();
  const boughtPlantCities = new Set<number>();
  let machinesDelta = 0;
  let machinesQueued = 0;
  let machinesFreed = 0;
  let machinesCoveredFreed = 0;
  const machinesEntries: { label: string; count: number; targets: SupplyTarget[] }[] = [];
  const replacedMachinesCities = new Set<number>();
  const add = (map: Map<Resource, number>, r: Resource, n: number) => map.set(r, (map.get(r) ?? 0) + n);

  // 1. City production switches (`SetProduction` / `SetProductionQueue`).
  for (const c of cities) {
    if (c.owner !== view.me || !c.detail) continue;
    const startItem = c.detail.producing ?? null;
    const endItem = spend.effectiveProducing.get(c.id) ?? null;
    if (sameItem(startItem, endItem)) continue;
    const startNeeds = itemNeedsFor(view, startItem);
    const endNeeds = itemNeedsFor(view, endItem);
    if (startNeeds.length) {
      replacedCities.add(c.id);
      for (const startNeed of startNeeds) add(net, startNeed, -1);
    }
    if (endItem) {
      for (const endNeed of endNeeds) {
        add(net, endNeed, 1);
        add(queued, endNeed, 1);
        entries.push({
          resource: endNeed,
          delta: 1,
          label: `Queued: ${itemName(endItem, faction)} in ${c.name}`,
          targets: [{ kind: 'city', id: c.id, hex: c.pos }],
          isBuild: true,
        });
      }
    }
    if (industry) {
      if (startItem && itemSteelNeed(startItem)) {
        replacedSteelCities.add(c.id);
        steelDemandDelta -= 1;
      }
      if (endItem && itemSteelNeed(endItem)) {
        steelDemandDelta += 1;
        steelQueued += 1;
        steelEntries.push({
          label: `Queued: ${itemName(endItem, faction)} in ${c.name}`,
          count: 1,
          targets: [{ kind: 'city', id: c.id, hex: c.pos }],
        });
      }
      if (startItem && itemMunitionsNeed(startItem)) {
        replacedMunitionsCities.add(c.id);
        munitionsDelta -= 1;
      }
      if (endItem && itemMunitionsNeed(endItem)) {
        munitionsDelta += 1;
        munitionsQueued += 1;
        munitionsEntries.push({
          label: `Queued: ${itemName(endItem, faction)} in ${c.name}`,
          count: 1,
          targets: [{ kind: 'city', id: c.id, hex: c.pos }],
        });
      }
      if (startItem && itemMicrochipsNeed(startItem)) replacedMicrochipsCities.add(c.id);
      if (endItem && itemMicrochipsNeed(endItem)) {
        microchipsEntries.push({
          label: `Queued: ${itemName(endItem, faction)} in ${c.name}`, count: 1,
          targets: [{ kind: 'city', id: c.id, hex: c.pos }],
        });
      }
      if (startItem && itemMachinesNeed(startItem)) {
        replacedMachinesCities.add(c.id);
        machinesDelta -= 1;
      }
      if (endItem && itemMachinesNeed(endItem)) {
        machinesDelta += 1;
        machinesQueued += 1;
        machinesEntries.push({
          label: `Queued: ${itemName(endItem, faction)} in ${c.name}`,
          count: 1,
          targets: [{ kind: 'city', id: c.id, hex: c.pos }],
        });
      }
    }
  }

  // 2. Unit & aircraft disbands freeing existing supply.
  const disbandedUnits = validDisbands(view, orderList, errorList);
  for (const unitId of disbandedUnits) {
    const u = units.find((x) => x.id === unitId && x.owner === view.me);
    if (!u) continue;
    const uName = itemName({ kind: 'Unit', unit: u.kind }, faction);
    const target: SupplyTarget[] = [{ kind: 'unit', id: u.id, hex: u.pos }];
    for (const need of unitNeedsFor(view, u.kind)) {
      add(net, need, -1);
      add(freed, need, 1);
      entries.push({ resource: need, delta: -1, label: `Disbanding ${uName}`, targets: target });
    }
    if (industry) {
      if (unitSteelNeed(u.kind)) {
        steelDemandDelta -= 1;
        steelFreed += 1;
        steelEntries.push({ label: `Disbanding ${uName}`, count: -1, targets: target });
      }
      if (unitMicrochipsNeed(u.kind)) {
        if (u.unsupplied_manufactured === 'Microchips' || u.also_unsupplied === 'Microchips') microchipsIdleFreed += 1;
        microchipsEntries.push({ label: `Disbanding ${uName}`, count: -1, targets: target });
      }
      if (unitMunitionsNeed(u.kind)) {
        munitionsDelta -= 1;
        munitionsFreed += 1;
        if (u.unsupplied_manufactured !== 'Munitions' && u.also_unsupplied !== 'Munitions') munitionsCoveredFreed += 1;
        munitionsEntries.push({ label: `Disbanding ${uName}`, count: -1, targets: target });
      }
      if (unitMachinesNeed(u.kind)) {
        machinesDelta -= 1;
        machinesFreed += 1;
        const machineIdle = u.unsupplied_manufactured === 'Machines'
          || (!u.unsupplied_manufactured && !u.unsupplied_siege_steel && Boolean(u.unsupplied_steel));
        if (!machineIdle) machinesCoveredFreed += 1;
        machinesEntries.push({ label: `Disbanding ${uName}`, count: -1, targets: target });
      }
    }
    if (u.siege && SIEGE_USES_IRON) {
      if (industry) {
        steelDemandDelta -= 1;
        steelFreed += 1;
        steelEntries.push({ label: `Disbanding ${uName} (Siege)`, count: -1, targets: target });
      } else {
        add(net, 'Iron', -1);
        add(freed, 'Iron', 1);
        entries.push({ resource: 'Iron', delta: -1, label: `Disbanding ${uName} (Siege)`, targets: target });
      }
    }
  }
  // Removed Siege frees its Iron (or Steel in Industry mode).
  orderList.forEach((order, i) => {
    if (order.type !== 'RemoveSiege' || !SIEGE_USES_IRON || errorList.some((e) => e.index === i)) return;
    if (orderList.findIndex((o) => actionUnit(o) === order.unit) !== i) return;
    const u = units.find((x) => x.id === order.unit && x.owner === view.me && x.siege);
    if (!u) return;
    if (industry) {
      steelDemandDelta -= 1;
      steelFreed += 1;
      steelEntries.push({ label: `Removing Siege from ${itemName({ kind: 'Unit', unit: u.kind }, faction)}`, count: -1, targets: [{ kind: 'unit', id: u.id, hex: u.pos }] });
    } else {
      add(net, 'Iron', -1);
      add(freed, 'Iron', 1);
      entries.push({ resource: 'Iron', delta: -1, label: `Removing Siege from ${itemName({ kind: 'Unit', unit: u.kind }, faction)}`, targets: [{ kind: 'unit', id: u.id, hex: u.pos }] });
    }
  });
  for (const a of spend.disbandedAircraft) {
    const needs = unitNeedsFor(view, a.kind);
    const usesMachines = industry && unitMachinesNeed(a.kind);
    const usesChips = industry && unitMicrochipsNeed(a.kind);
    if (!needs.length && !usesMachines && !usesChips) continue;
    const hangar = cities.find((c) => c.id === a.city);
    const aName = itemName({ kind: 'Unit', unit: a.kind }, faction);
    const target: SupplyTarget[] = hangar ? [{ kind: 'air', id: a.id, hex: hangar.pos }] : [];
    const label = `Disbanding ${aName}${hangar ? ` in ${hangar.name}` : ''}`;
    for (const need of needs) {
      add(net, need, -1);
      add(freed, need, 1);
      entries.push({ resource: need, delta: -1, label, targets: target });
    }
    if (usesChips) {
      if (a.unsupplied_manufactured === 'Microchips' || a.also_unsupplied === 'Microchips') microchipsIdleFreed += 1;
      microchipsEntries.push({ label, count: -1, targets: target });
    }
    if (industry && unitMunitionsNeed(a.kind)) {
      munitionsDelta -= 1;
      munitionsFreed += 1;
      if (a.unsupplied_manufactured !== 'Munitions' && a.also_unsupplied !== 'Munitions') munitionsCoveredFreed += 1;
      munitionsEntries.push({ label, count: -1, targets: target });
    }
    if (usesMachines) {
      machinesDelta -= 1;
      machinesFreed += 1;
      if (a.unsupplied_manufactured ? a.unsupplied_manufactured !== 'Machines' : !a.unsupplied_steel) {
        machinesCoveredFreed += 1;
      }
      machinesEntries.push({ label, count: -1, targets: target });
    }
  }

  // 3. Valid, affordable spend orders (`UpgradeUnit`, `UpgradeSiege`, `BuyItem`, `UpgradeAircraft`).
  for (const entry of spend.entries) {
    const { order } = entry;
    if (order.type === 'UpgradeUnit') {
      const u = units.find((x) => x.id === order.unit && x.owner === view.me);
      if (!u || !u.kind) continue;
      const plan = spend.resolvedUpgrades.get(entry.index);
      const to = plan?.to ?? u.upgrade_to ?? UNIT_STATS[u.kind]?.upgradesTo;
      const uName = itemName({ kind: 'Unit', unit: u.kind }, faction);
      const toName = to ? itemName({ kind: 'Unit', unit: to }, faction) : null;
      const label = toName ? `Upgrading ${uName} to ${toName}` : `Upgrading ${uName}`;
      const target: SupplyTarget[] = [{ kind: 'unit', id: u.id, hex: u.pos }];
      for (const r of entry.supplies) {
        add(net, r, 1);
        add(queued, r, 1);
        entries.push({ resource: r, delta: 1, label, targets: target });
      }
      if (industry && to) {
        const oldSteel = unitSteelNeed(u.kind);
        const newSteel = unitSteelNeed(to);
        if (newSteel && !oldSteel) {
          steelDemandDelta += 1;
          steelQueued += 1;
          steelEntries.push({ label, count: 1, targets: target });
        } else if (oldSteel && !newSteel) {
          steelDemandDelta -= 1;
          steelFreed += 1;
          steelEntries.push({ label, count: -1, targets: target });
        }
        if (unitMicrochipsNeed(to) && !unitMicrochipsNeed(u.kind)) {
          microchipsEntries.push({ label, count: 1, targets: target });
        }
        if (unitMachinesNeed(u.kind) && !unitMachinesNeed(to)) {
          machinesDelta -= 1;
          machinesFreed += 1;
          if (u.unsupplied_manufactured !== 'Machines') machinesCoveredFreed += 1;
          machinesEntries.push({ label, count: -1, targets: target });
        }
        const oldMun = unitMunitionsNeed(u.kind);
        const newMun = unitMunitionsNeed(to);
        if (newMun && !oldMun) {
          munitionsDelta += 1;
          munitionsQueued += 1;
          munitionsEntries.push({ label, count: 1, targets: target });
        } else if (oldMun && !newMun) {
          munitionsDelta -= 1;
          munitionsFreed += 1;
          if (u.unsupplied_manufactured !== 'Munitions' && u.also_unsupplied !== 'Munitions') munitionsCoveredFreed += 1;
          munitionsEntries.push({ label, count: -1, targets: target });
        }
        if (unitMachinesNeed(to) && !unitMachinesNeed(u.kind)) {
          machinesDelta += 1;
          machinesQueued += 1;
          machinesEntries.push({ label, count: 1, targets: target });
        }
      }
      const freedNeeds = plan ? plan.freedNeeds : (() => {
        if (!to) return [];
        const newNeeds = unitNeedsFor(view, to);
        return unitNeedsFor(view, u.kind).filter((oldNeed) => !newNeeds.includes(oldNeed));
      })();
      for (const oldNeed of freedNeeds) {
        add(net, oldNeed, -1);
        add(freed, oldNeed, 1);
        entries.push({ resource: oldNeed, delta: -1, label, targets: target });
      }
      if (u.siege && SIEGE_USES_IRON && to && builtInSiege(to)) {
        if (industry) {
          steelDemandDelta -= 1;
          steelFreed += 1;
          steelEntries.push({ label: `${label} (built-in Siege)`, count: -1, targets: target });
        } else {
          add(net, 'Iron', -1);
          add(freed, 'Iron', 1);
          entries.push({ resource: 'Iron', delta: -1, label: `${label} (built-in Siege)`, targets: target });
        }
      }
    } else if (order.type === 'UpgradeSiege') {
      const u = units.find((x) => x.id === order.unit && x.owner === view.me);
      const uName = u ? itemName({ kind: 'Unit', unit: u.kind }, faction) : 'Unit';
      if (SIEGE_USES_IRON && industry) {
        steelDemandDelta += 1;
        steelQueued += 1;
        steelEntries.push({
          label: `Equipping Siege on ${uName}`,
          count: 1,
          targets: u ? [{ kind: 'unit', id: u.id, hex: u.pos }] : [],
        });
        continue;
      }
      if (!entry.supplies.length) continue;
      for (const r of entry.supplies) {
        add(net, r, 1);
        add(queued, r, 1);
        entries.push({
          resource: r,
          delta: 1,
          label: `Equipping Siege on ${uName}`,
          targets: u ? [{ kind: 'unit', id: u.id, hex: u.pos }] : [],
        });
      }
    } else if (order.type === 'BuyItem') {
      const c = cities.find((x) => x.id === order.city && x.owner === view.me);
      const label = `Buying ${itemName(order.item, faction)}${c ? ` in ${c.name}` : ''}`;
      const targets: SupplyTarget[] = c ? [{ kind: 'city', id: c.id, hex: c.pos }] : [];
      for (const r of entry.supplies) {
        add(net, r, 1);
        add(queued, r, 1);
        entries.push({ resource: r, delta: 1, label, targets });
      }
      if (industry) {
        if (itemSteelNeed(order.item)) {
          steelDemandDelta += 1;
          steelQueued += 1;
          steelEntries.push({ label, count: 1, targets });
        }
        if (itemMicrochipsNeed(order.item)) microchipsEntries.push({ label, count: 1, targets });
        if (itemMunitionsNeed(order.item)) {
          munitionsDelta += 1;
          munitionsQueued += 1;
          munitionsEntries.push({ label, count: 1, targets });
        }
        if (itemMachinesNeed(order.item)) {
          machinesDelta += 1;
          machinesQueued += 1;
          machinesEntries.push({ label, count: 1, targets });
        }
      }
      if (industry && order.item.kind === 'Building' && order.item.building === 'Forge' && c) {
        const alreadyForge = view.industry
          ? Boolean(view.industry.forge_cities?.includes(c.id))
          : Boolean(c.detail?.buildings?.includes('Forge') || c.detail?.buildings?.includes('Factory'));
        const annexed = !c.detail?.disposition || c.detail.disposition === 'Annexed';
        if (!alreadyForge && !(c.detail?.resistance ?? 0) && annexed) {
          boughtForgeCities.add(c.id);
        }
      }
      if (industry && order.item.kind === 'Building' && order.item.building === 'MunitionsWorks' && c) {
        const alreadyMw = view.industry
          ? Boolean(view.industry.munitions_cities?.includes(c.id))
          : Boolean(c.detail?.buildings?.includes('MunitionsWorks'));
        const annexed = !c.detail?.disposition || c.detail.disposition === 'Annexed';
        if (!alreadyMw && !(c.detail?.resistance ?? 0) && annexed) {
          boughtMunitionsWorksCities.add(c.id);
        }
      }
      if (industry && order.item.kind === 'Building' && order.item.building === 'ChipFab' && c
        && !view.industry?.chip_fab_cities?.includes(c.id) && !c.detail?.resistance
        && (!c.detail?.disposition || c.detail.disposition === 'Annexed')) {
        boughtChipFabCities.add(c.id);
      }
      if (industry && order.item.kind === 'Building' && order.item.building === 'Factory' && c) {
        const alreadyFactory = view.industry
          ? Boolean(view.industry.factory_cities?.includes(c.id))
          : Boolean(c.detail?.buildings?.includes('Factory'));
        const annexed = !c.detail?.disposition || c.detail.disposition === 'Annexed';
        if (!alreadyFactory && !(c.detail?.resistance ?? 0) && annexed) {
          boughtFactoryCities.add(c.id);
        }
      }
      if (industry && isPlant(order.item) && c) {
        boughtPlantCities.add(c.id);
      }
    } else if (order.type === 'UpgradeAircraft') {
      const plane = view.aircraft?.find((a) => a.id === order.plane && a.owner === view.me);
      if (!plane) continue;
      const option = plane.upgrade_options?.find((o) => (order.to ? o.via === order.to : true));
      const oldNeeds = unitNeedsFor(view, plane.kind);
      const newNeeds = option ? unitNeedsFor(view, option.to) : [];
      const hangar = cities.find((c) => c.id === plane.city);
      const target: SupplyTarget[] = hangar ? [{ kind: 'air', id: plane.id, hex: hangar.pos }] : [];
      const pName = itemName({ kind: 'Unit', unit: plane.kind }, faction);
      const toName = option ? itemName({ kind: 'Unit', unit: option.to }, faction) : null;
      const label = toName ? `Upgrading ${pName} to ${toName}` : `Upgrading ${pName}`;
      if (entry.addsChip) {
        microchipsEntries.push({ label, count: 1, targets: target });
        machinesDelta -= 1;
        machinesFreed += 1;
        if (plane.unsupplied_manufactured !== 'Machines') machinesCoveredFreed += 1;
        machinesEntries.push({ label, count: -1, targets: target });
      }
      if (entry.addsMunitions) {
        munitionsDelta += 1;
        munitionsQueued += 1;
        munitionsEntries.push({ label, count: 1, targets: target });
      }
      for (const newNeed of newNeeds) {
        if (!oldNeeds.includes(newNeed)) {
          add(net, newNeed, 1);
          add(queued, newNeed, 1);
          entries.push({ resource: newNeed, delta: 1, label, targets: target });
        }
      }
      for (const oldNeed of oldNeeds) {
        if (!newNeeds.includes(oldNeed)) {
          add(net, oldNeed, -1);
          add(freed, oldNeed, 1);
          entries.push({ resource: oldNeed, delta: -1, label, targets: target });
        }
      }
    }
  }

  // 4. Steel supply delta across all owned cities (Forge purchases + Haber–Bosch Plant diversions).
  if (industry) {
    const forgeIds = new Set(view.industry?.forge_cities ?? view.industry?.factory_cities ?? []);
    for (const c of cities) {
      if (c.owner !== view.me || !c.detail) continue;
      const workingStart = view.industry ? forgeIds.has(c.id) : Boolean(c.detail.buildings?.includes('Forge') || c.detail.buildings?.includes('Factory'));
      const workingEnd = workingStart || boughtForgeCities.has(c.id);
      const hasBuiltPlant = Boolean(c.detail.buildings?.includes('HaberBoschPlant'));
      const startDiverted = hasBuiltPlant || isPlant(c.detail.producing);
      const endDiverted = hasBuiltPlant || boughtPlantCities.has(c.id) || isPlant(spend.effectiveProducing.get(c.id));
      const startSteel = workingStart && !startDiverted ? 1 : 0;
      const endSteel = workingEnd && !endDiverted ? 1 : 0;
      steelSupplyDelta += endSteel - startSteel;
    }
  }

  // Shared batches are charged once across builds, purchases, upgrades and disbands.
  const microchipsDelta = microchipsEntries.reduce((n, e) => n + e.count, 0) - replacedMicrochipsCities.size;
  if (view.industry && microchipsDelta) {
    const start = chipCommitments(view.industry);
    const batches = chipBatches(start + microchipsDelta) - chipBatches(start);
    machinesDelta += batches;
    machinesQueued += Math.max(0, batches);
    machinesFreed += Math.max(0, -batches);
    machinesCoveredFreed += Math.max(0, -batches);
    if (batches) {
      const label = 'Chip Fabs';
      machinesEntries.push({ label, count: batches, targets: [] });
      for (const [resource, delta] of [['Silicon', batches], ['Oil', batches * (view.industry.nuclear_fission ? 1 : 2)]] as const) {
        add(net, resource, delta);
        add(batches > 0 ? queued : freed, resource, Math.abs(delta));
        entries.push({ resource, delta, label, targets: [] });
      }
    }
  }

  const effectiveSupply = (s: SupplyView): SupplyView => {
    const delta = net.get(s.resource) ?? 0;
    const added = supplyAdded.get(s.resource) ?? 0;
    const freedCount = freed.get(s.resource) ?? 0;
    const addedParts = spend.supplyAddedParts.get(s.resource) ?? [];
    if (delta === 0 && added === 0 && freedCount === 0 && addedParts.length === 0) return s;
    const supplied = addedParts.length
      ? { total: s.supplied.total + added, parts: [...s.supplied.parts, ...addedParts] }
      : s.supplied;
    const effectiveExistingUsed = Math.max(0, s.used.total - freedCount);
    const used = freedCount ? { ...s.used, total: effectiveExistingUsed } : s.used;
    const projectedShortfall = Math.max(0, effectiveExistingUsed - supplied.total);
    const idle = s.idle && projectedShortfall < s.idle.length ? s.idle.slice(0, projectedShortfall) : s.idle;
    return { ...s, supplied, used, spare: s.spare + added - delta, ...(idle !== undefined ? { idle } : {}) };
  };

  return {
    net,
    supplyAdded,
    queued,
    freed,
    entries,
    replacedCities,
    effectiveProducing: spend.effectiveProducing,
    steelSupplyDelta,
    steelDemandDelta,
    steelQueued,
    steelFreed,
    steelEntries,
    replacedSteelCities,
    boughtForgeCities,
    munitionsDelta,
    munitionsQueued,
    munitionsFreed,
    munitionsCoveredFreed,
    munitionsEntries,
    replacedMunitionsCities,
    boughtMunitionsWorksCities,
    microchipsDelta,
    deployedChipDelta: spend.deployedChipDelta,
    microchipsIdleFreed,
    microchipsEntries,
    replacedMicrochipsCities,
    boughtChipFabCities,
    boughtFactoryCities,
    boughtPlantCities,
    machinesDelta,
    machinesQueued,
    machinesFreed,
    machinesCoveredFreed,
    machinesEntries,
    replacedMachinesCities,
    effectiveSupply,
  };
}

type SupplyCheckMode =
  | { kind: 'build' }
  | { kind: 'buy'; selectedOwnBuy: boolean; fallbackBlocker: string | null };

const PLANT_STEEL_BLOCKER = 'This city’s Steel is needed for existing or reserved Steel or Machines users';

/**
 * Shared live strategic-supply and Industry Machines/Steel availability check for both city builds
 * (`core::resources::start_check_with_supply`) and remote purchases (`buy_check_with_supply`).
 *
 * Engine reservation-credit exceptions:
 * - Builds always get `city`'s active build credit (`except = Some(city.id)`), releasing both an
 *   active Machines training slot and an unfinished Haber–Bosch Plant Steel diversion.
 * - In Industry mode, buying a Machines unit does not cancel `city.producing`, so it gets NO
 *   own-build credit for Machines, diverted Steel, or Silicon (`core::resources::buy_check_with_supply`).
 * - Buying a Haber–Bosch Plant does not replace `city.producing` (`plant_check(replacing = false)`),
 *   so it does not release an active Machines build in `city`, though it avoids double-diverting
 *   Steel if `city` is already constructing the Plant.
 * - Non-Machines buys reuse `city`'s active build reservation only when buying the exact same item.
 * - An already-selected `BuyItem` gets its own buy credit back so it remains cancellable.
 */
function liveSupplyBlocker(
  view: PlayerView,
  city: CityView,
  option: ProductionOption,
  pending: PendingSupply,
  mode: SupplyCheckMode,
): string | null {
  const baseBlocker = mode.kind === 'build' ? option.resource_blocker ?? null : mode.fallbackBlocker;
  // Unrelated / local-city blockers that queued supply orders elsewhere cannot clear.
  if (
    baseBlocker
    && (
      baseBlocker.startsWith("This city's ")
      || baseBlocker.startsWith('Needs a working Factory')
      || baseBlocker.includes('Combustion reveals Oil')
    )
  ) {
    return baseBlocker;
  }

  const industry = isIndustryMode(view);
  const startItem = city.detail?.producing ?? null;
  const curItem = pending.effectiveProducing.get(city.id) ?? null;
  const hasBuiltPlant = Boolean(city.detail?.buildings?.includes('HaberBoschPlant'));
  const ownBuyCredit = mode.kind === 'buy' && mode.selectedOwnBuy ? 1 : 0;
  const startChipCredit = mode.kind === 'build' && startItem && itemMicrochipsNeed(startItem) ? 1 : 0;
  const curChipCredit = mode.kind === 'build' && curItem && itemMicrochipsNeed(curItem) ? 1 : 0;
  const startingChips = view.industry ? chipCommitments(view.industry) : 0;
  const startingBatchCredit = chipBatches(startingChips) - chipBatches(startingChips - startChipCredit);
  const currentChips = startingChips + pending.microchipsDelta;
  const releasedBatch = chipBatches(currentChips) - chipBatches(currentChips - curChipCredit);

  // Haber–Bosch Plant conversion check (core `industry::plant_check(state, city, replacing)`).
  if (industry && isPlant(option.item)) {
    const iv = view.industry;
    if (!iv) return baseBlocker;
    const replacing = mode.kind === 'build';
    const usesSteelOrMachines = (item: ProductionItem | null) =>
      Boolean(item && (itemSteelNeed(item) || itemMachinesNeed(item)));
    const startReleased = replacing && usesSteelOrMachines(startItem) ? 1 : 0;
    const curReleased = replacing && usesSteelOrMachines(curItem) ? 1 : 0;
    const startDiverted = hasBuiltPlant || isPlant(startItem);
    const curDiverted = hasBuiltPlant || isPlant(curItem) || (pending.boughtPlantCities.has(city.id) && ownBuyCredit === 0);
    const plantChanged = pending.steelSupplyDelta !== 0
      || pending.steelDemandDelta !== 0
      || pending.machinesDelta !== 0
      || startReleased !== curReleased
      || startingBatchCredit !== releasedBatch
      || startDiverted !== curDiverted
      || ownBuyCredit > 0;
    if (!plantChanged) return baseBlocker;
    const ownBuySteelRelease = ownBuyCredit > 0 && !hasBuiltPlant && !isPlant(curItem) ? 1 : 0;
    const projectedSteelSupply = iv.steel_supply + pending.steelSupplyDelta + ownBuySteelRelease;
    const projectedSteelCommitted = (iv.steel_direct_used ?? 0)
      + (iv.steel_reserved ?? 0)
      + pending.steelDemandDelta
      + iv.machines_used
      + (iv.machines_reserved ?? 0)
      + pending.machinesDelta;
    const diverted = curDiverted ? 0 : 1;
    if (projectedSteelSupply - diverted < projectedSteelCommitted - curReleased - releasedBatch) {
      return baseBlocker ?? PLANT_STEEL_BLOCKER;
    }
    return null;
  }

  const isSteel = industry && itemSteelNeed(option.item);
  const isChip = industry && itemMicrochipsNeed(option.item);
  const isMunitions = industry && itemMunitionsNeed(option.item);
  const isMachines = industry && itemMachinesNeed(option.item);
  const newWorks = industry && option.item.kind === 'Building' && option.item.building === 'MunitionsWorks';
  const newFab = industry && option.item.kind === 'Building' && option.item.building === 'ChipFab';
  const needs = optionNeeds(view, option, option.item);
  // Under Industry, Munitions governs Niter+Coal jointly and Machines governs Steel+Oil jointly;
  // shared Chip Fab inputs are checked once per batch, independently of Munitions.
  const checkedNeeds = needs.filter((r) => !(isMachines && r === 'Oil') && !(isMunitions && (r === 'Niter' || r === 'Coal')));
  if (!newWorks && !newFab && !isSteel && !isChip && !isMunitions && !isMachines && !checkedNeeds.length) return baseBlocker;

  const buildCreditFor = (need: Resource): number => {
    if (mode.kind === 'build') return itemNeedsFor(view, curItem).includes(need) ? 1 : 0;
    if (isMachines || isMunitions || (industry && option.item.kind === 'Unit')) return 0;
    return sameItem(curItem, option.item) ? 1 : 0;
  };
  const startBuildCreditFor = (need: Resource): number => {
    if (mode.kind === 'build') return itemNeedsFor(view, startItem).includes(need) ? 1 : 0;
    if (isMachines || isMunitions || (industry && option.item.kind === 'Unit')) return 0;
    return sameItem(startItem, option.item) ? 1 : 0;
  };

  const startSteelCredit = mode.kind === 'build' && startItem && itemSteelNeed(startItem) ? 1 : 0;
  const curSteelCredit = mode.kind === 'build' && curItem && itemSteelNeed(curItem) ? 1 : 0;
  const startMunitionsCredit = mode.kind === 'build' && startItem && itemMunitionsNeed(startItem) ? 1 : 0;
  const curMunitionsCredit = mode.kind === 'build' && curItem && itemMunitionsNeed(curItem) ? 1 : 0;
  const startNiterBuildCredit = mode.kind === 'build' && itemNeedsFor(view, startItem).includes('Niter') ? 1 : 0;
  const curNiterBuildCredit = mode.kind === 'build' && itemNeedsFor(view, curItem).includes('Niter') ? 1 : 0;
  const startCoalBuildCredit = mode.kind === 'build' && itemNeedsFor(view, startItem).includes('Coal') ? 1 : 0;
  const curCoalBuildCredit = mode.kind === 'build' && itemNeedsFor(view, curItem).includes('Coal') ? 1 : 0;
  const startMachinesCredit = (mode.kind === 'build' && startItem && itemMachinesNeed(startItem) ? 1 : 0) + startingBatchCredit;
  const directMachineCredit = mode.kind === 'build' && curItem && itemMachinesNeed(curItem) ? 1 : 0;
  const curMachinesCredit = directMachineCredit + releasedBatch;
  const startSteelRelease = mode.kind === 'build' && isPlant(startItem) && !hasBuiltPlant ? 1 : 0;
  const curSteelRelease = mode.kind === 'build' && isPlant(curItem) && !hasBuiltPlant && !pending.boughtPlantCities.has(city.id) ? 1 : 0;

  const steelChanged = isSteel && (
    pending.steelSupplyDelta !== 0
    || pending.steelDemandDelta !== 0
    || pending.machinesDelta !== 0
    || startSteelCredit !== curSteelCredit
    || startMachinesCredit !== curMachinesCredit
    || startSteelRelease !== curSteelRelease
    || ownBuyCredit > 0
  );
  const munitionsChanged = (isMunitions || newWorks) && (
    pending.munitionsDelta !== 0
    || pending.boughtMunitionsWorksCities.size > 0
    || startMunitionsCredit !== curMunitionsCredit
    || startNiterBuildCredit !== curNiterBuildCredit
    || startCoalBuildCredit !== curCoalBuildCredit
    || ownBuyCredit > 0
    || (pending.net.get('Niter') ?? 0) !== 0
    || (pending.supplyAdded.get('Niter') ?? 0) !== 0
    || (pending.net.get('Coal') ?? 0) !== 0
    || (pending.supplyAdded.get('Coal') ?? 0) !== 0
  );
  const machinesChanged = (isMachines || isChip || newFab) && (
    pending.microchipsDelta !== 0
    || startChipCredit !== curChipCredit
    || ((isChip || newFab) && (pending.boughtChipFabCities.size > 0 || (pending.supplyAdded.get('Silicon') ?? 0) !== 0))
    || pending.machinesDelta !== 0
    || pending.steelSupplyDelta !== 0
    || pending.steelDemandDelta !== 0
    || pending.boughtFactoryCities.size > 0
    || startMachinesCredit !== curMachinesCredit
    || startSteelCredit !== curSteelCredit
    || startSteelRelease !== curSteelRelease
    || ownBuyCredit > 0
    || (pending.net.get('Oil') ?? 0) !== 0
    || (pending.supplyAdded.get('Oil') ?? 0) !== 0
  );
  const needsChanged = checkedNeeds.some((need) =>
    (pending.net.get(need) ?? 0) !== 0
    || (pending.supplyAdded.get(need) ?? 0) !== 0
    || startBuildCreditFor(need) !== buildCreditFor(need)
    || ownBuyCredit > 0,
  );
  const pendingProcessors = newWorks || newFab ? otherProcessors(pending.effectiveProducing, city.id, option.item) : 0;
  const processorChanged = (newWorks || newFab) && view.cities.some((c) => c.owner === view.me && c.id !== city.id
    && sameItem(c.detail?.producing ?? null, option.item) !== sameItem(pending.effectiveProducing.get(c.id) ?? null, option.item));
  if (!processorChanged && !steelChanged && !munitionsChanged && !machinesChanged && !needsChanged) return baseBlocker;

  // Once any relevant balance changes, recheck EVERY requirement (never skip an unchanged shortage).
  if (isSteel && view.industry) {
    const iv = view.industry;
    const projectedSteelSupply = iv.steel_supply + pending.steelSupplyDelta + curSteelRelease;
    const projectedSteelUsed = (iv.steel_direct_used ?? 0) + (iv.steel_reserved ?? 0) + pending.steelDemandDelta
      + iv.machines_used + (iv.machines_reserved ?? 0) + pending.machinesDelta;
    const availSteel = projectedSteelSupply - projectedSteelUsed + curSteelCredit + curMachinesCredit + ownBuyCredit;
    if (availSteel <= 0) {
      return baseBlocker?.includes('Steel')
        ? baseBlocker
        : 'No Steel to spare after your queued orders.';
    }
  }
  if ((isChip || newFab) && view.industry) {
    const iv = view.industry;
    const chips = pending.microchipsDelta - curChipCredit - (newFab ? 0 : ownBuyCredit);
    const fabs = pending.boughtChipFabCities.size + (newFab ? pendingProcessors + 1 - ownBuyCredit : 0);
    const batches = chipBatches(currentChips) - chipBatches(startingChips + chips);
    const { blocker, fabBlocker } = projectMicrochips(iv, {
      chips, deployed: pending.deployedChipDelta, machines: pending.machinesDelta - directMachineCredit - batches,
      steel: pending.steelDemandDelta - pending.steelSupplyDelta - curSteelRelease - curSteelCredit,
      factories: pending.boughtFactoryCities.size, fabs,
      oil: pending.supplyAdded.get('Oil'), silicon: pending.supplyAdded.get('Silicon'),
    });
    if (newFab) return fabBlocker;
    if (blocker) return blocker;
  }
  if ((isMunitions || newWorks) && view.industry) {
    const iv = view.industry;
    const mwCap = ((iv.munitions_cities?.length ?? 0) + pending.boughtMunitionsWorksCities.size) * MUNITIONS_PER_WORKS;
    const mwAvail = mwCap - (iv.munitions_used ?? 0) - (iv.munitions_reserved ?? 0) - pending.munitionsDelta + curMunitionsCredit + ownBuyCredit;
    const niterView = view.supply?.find((entry) => entry.resource === 'Niter');
    const coalView = view.supply?.find((entry) => entry.resource === 'Coal');
    const niterAvail = (niterView?.spare ?? 0) + (pending.supplyAdded.get('Niter') ?? 0) - (pending.net.get('Niter') ?? 0) + curNiterBuildCredit + ownBuyCredit;
    const coalAvail = (coalView?.spare ?? 0) + (pending.supplyAdded.get('Coal') ?? 0) - (pending.net.get('Coal') ?? 0) + curCoalBuildCredit + ownBuyCredit;
    if (newWorks) {
      // Both raw balances and unused Works capacity include the same Munitions orders.
      const slots = mwAvail + (pendingProcessors - ownBuyCredit) * MUNITIONS_PER_WORKS;
      if (niterAvail <= slots) return coalAvail <= slots ? 'Needs 1 spare Niter and 1 spare Coal' : 'Needs 1 spare Niter';
      return coalAvail <= slots ? 'Needs 1 spare Coal' : null;
    }
    if (mwAvail <= 0) {
      return baseBlocker?.includes('Munitions') ? baseBlocker : 'No Munitions to spare after your queued orders: build another Munitions Works.';
    }
    if (niterView && niterAvail <= 0) {
      return baseBlocker?.includes('Munitions') && baseBlocker.includes('Niter') ? baseBlocker : 'No Munitions to spare after your queued orders: no Niter to spare.';
    }
    if (coalView && coalAvail <= 0) {
      return baseBlocker?.includes('Munitions') && baseBlocker.includes('Coal') ? baseBlocker : 'No Munitions to spare after your queued orders: no Coal to spare.';
    }
  }
  if (isMachines) {
    const iv = view.industry;
    const oilView = view.supply?.find((entry) => entry.resource === 'Oil');
    const oilRevealed = Boolean(oilView?.revealed || view.research?.known?.includes('Combustion'));
    if (!oilRevealed) {
      return baseBlocker?.includes('Machines')
        ? baseBlocker
        : 'Needs Machines: Combustion reveals Oil on the map';
    }
    const oilDelta = pending.net.get('Oil') ?? 0;
    const oilAdded = pending.supplyAdded.get('Oil') ?? 0;
    const availOil = (oilView?.spare ?? 0) + oilAdded - oilDelta + curMachinesCredit + ownBuyCredit + (view.industry?.nuclear_fission ? 0 : releasedBatch);
    if (iv) {
      const baseFactories = iv.factory_cities?.length ?? 0;
      const factoryCap = baseFactories + pending.boughtFactoryCities.size;
      const projectedSteelSupply = Math.max(0, iv.steel_supply + pending.steelSupplyDelta + curSteelRelease - Math.max(0, (iv.steel_direct_used ?? 0) + (iv.steel_reserved ?? 0) + pending.steelDemandDelta - curSteelCredit));
      const projectedMachinesCommitted = iv.machines_used + (iv.machines_reserved ?? 0) + pending.machinesDelta;
      const availSteel = Math.min(factoryCap, projectedSteelSupply) - projectedMachinesCommitted + curMachinesCredit + ownBuyCredit;
      const machinesAvail = Math.min(availSteel, availOil);
      if (machinesAvail <= 0) {
        // Match core `industry::machines_shortage`: Factory/Steel checked before Oil so Oil chips are
        // blamed only when Oil (not Steel/Factory) is the binding bottleneck.
        if (availSteel <= 0) {
          return baseBlocker?.includes('Machines') && !baseBlocker.includes('Oil')
            ? baseBlocker
            : 'No Machines to spare after your queued orders: build another working Factory.';
        }
        return baseBlocker?.includes('Machines') && baseBlocker.includes('Oil')
          ? baseBlocker
          : 'No Machines to spare after your queued orders: no Oil to spare.';
      }
    } else if (oilView && availOil <= 0) {
      return baseBlocker?.includes('Machines') && baseBlocker.includes('Oil')
        ? baseBlocker
        : 'No Machines to spare after your queued orders: no Oil to spare.';
    }
  }

  for (const need of checkedNeeds) {
    const s = view.supply?.find((entry) => entry.resource === need);
    const delta = pending.net.get(need) ?? 0;
    const added = pending.supplyAdded.get(need) ?? 0;
    const avail = (s?.spare ?? 0) + added - delta + buildCreditFor(need) + ownBuyCredit;
    if (!s?.revealed || avail <= 0) {
      const resName = RESOURCE_INFO[need].name;
      if (baseBlocker && !baseBlocker.includes('Machines') && baseBlocker.includes(resName)) {
        return baseBlocker;
      }
      return `No ${resName} to spare after your queued orders.`;
    }
  }
  return null;
}

/**
 * Live strategic-resource blocker for starting `option` in `city` on this turn, accounting for
 * queued builds, purchases, upgrades, Siege, and disbands. Returns `option.resource_blocker` verbatim
 * when no queued order changes this resource's availability for `city` or when a prerequisite tier is idle.
 */
export function liveResourceBlocker(
  view: PlayerView,
  city: CityView,
  option: ProductionOption,
  pending: PendingSupply,
): string | null {
  return liveSupplyBlocker(view, city, option, pending, { kind: 'build' });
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
  const supplyState = !local ? pendingSupply(view, orders, pendingErrors) : null;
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
    if (!local && supplyState) {
      const air = o.item.kind === 'Unit' && isAircraft(o.item.unit);
      const hangarFreed = air && o.buy_block === 'no_spawn_tile' && slotFreed;
      const selectedOwnBuy = selected && spend.entries.some((e) => e.index === index && e.order.type === 'BuyItem');
      if (hangarFreed || !viewBlocker || o.buy_block === 'resource') {
        viewBlocker = liveSupplyBlocker(view, city, o, supplyState, {
          kind: 'buy',
          selectedOwnBuy,
          fallbackBlocker: o.buy_block === 'resource' ? o.buy_blocker ?? null : hangarFreed ? o.resource_blocker ?? null : null,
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
