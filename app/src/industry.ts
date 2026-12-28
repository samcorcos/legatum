// Industry (Beta) (#3333, #3691) view helpers shared across HUD, panels, map overlays, and tests.
import { hexEq } from './hex';
import type {
  BuildingKind,
  CityView,
  CorridorView,
  Faction,
  Hex,
  ManufacturedGood,
  PlayerView,
  ProductionItem,
  Resource,
  SupplyKind,
  UnitKind,
} from './types';

/** Units that directly consume 1 Steel in Industry (Beta) mode. */
export const STEEL_UNITS: readonly UnitKind[] = [
  'Crossbowman',
  'Knight',
  'Arquebusier',
  'Cuirassier',
  'FieldCannon',
  'Cavalry',
  'Howitzer',
  'Artillery',
];

const STEEL_SET = new Set<UnitKind>(STEEL_UNITS);

/** Units that require 1 Munitions (1 Niter + 1 Coal at a Munitions Works) in Industry (Beta) mode. */
export const MUNITIONS_UNITS: readonly UnitKind[] = [
  'Rifleman',
  'TrenchInfantry',
  'Infantry',
  'RocketArtillery',
];

const MUNITIONS_SET = new Set<UnitKind>(MUNITIONS_UNITS);

/** Units that require 1 Machines (1 Steel + 1 Oil at a Factory) and a working Factory to build/buy in Industry (Beta) mode. */
export const MACHINES_UNITS: readonly UnitKind[] = [
  'EarlyTank',
  'Tank',
  'MainBattleTank',
  'AutonomousArmour',
  'MechanisedInfantry',
  'HunterKiller',
  'Biplane',
  'Fighter',
  'Bomber',
  'JetFighter',
  'JetBomber',
  'StealthFighter',
  'StealthBomber',
];

const MACHINES_SET = new Set<UnitKind>(MACHINES_UNITS);

/** Buildings that can receive Factory-to-Factory road corridor Production support (and Egypt's stripped line). */
export const CORRIDOR_BUILDINGS: readonly BuildingKind[] = ['Workshop', 'Forge', 'Factory'];

const CORRIDOR_BUILDING_SET = new Set<BuildingKind>(CORRIDOR_BUILDINGS);

/** Plain-language summary for Egypt's 0-Production Workshop/Forge/Factory cards in Industry (Beta). */
export const EGYPT_INDUSTRY_NOTE = '0 Production (Egypt); unlocks Steel, Machines, tanks and aircraft';

export const unitSteelNeed = (unit: UnitKind): boolean => STEEL_SET.has(unit);
export const unitMunitionsNeed = (unit: UnitKind): boolean => MUNITIONS_SET.has(unit);
export const unitMachinesNeed = (unit: UnitKind): boolean => MACHINES_SET.has(unit);

export const itemSteelNeed = (item: ProductionItem): boolean =>
  item.kind === 'Unit' && unitSteelNeed(item.unit);

export const itemMunitionsNeed = (item: ProductionItem): boolean =>
  item.kind === 'Unit' && unitMunitionsNeed(item.unit);

export const itemMachinesNeed = (item: ProductionItem): boolean =>
  item.kind === 'Unit' && unitMachinesNeed(item.unit);

/** Primary manufactured good directly consumed by `unit` in Industry (Beta), if any. */
export function unitManufacturedNeed(unit: UnitKind): ManufacturedGood | null {
  if (STEEL_SET.has(unit)) return 'Steel';
  if (MUNITIONS_SET.has(unit)) return 'Munitions';
  if (MACHINES_SET.has(unit)) return 'Machines';
  return null;
}

/** Direct raw strategic resource consumed by `unit` in Industry (Beta), excluding indirect converter inputs. */
export function unitDirectRawNeed(unit: UnitKind): Resource | null {
  if (unit === 'Musketman') return 'Niter';
  if (unit === 'CombatDrone' || unit === 'AutonomousArmour' || unit === 'StealthFighter' || unit === 'StealthBomber') return 'Silicon';
  return null;
}

/** All direct strategic supply kinds consumed by `unit` in Industry (Beta). */
export function unitIndustrySupplyKinds(unit: UnitKind): SupplyKind[] {
  const out: SupplyKind[] = [];
  const mfg = unitManufacturedNeed(unit);
  if (mfg) out.push(mfg);
  const raw = unitDirectRawNeed(unit);
  if (raw) out.push(raw);
  return out;
}

/** Direct strategic supply kinds newly required when upgrading from `from` to `to` in Industry (Beta). */
export function upgradeIndustrySupplyNeeds(from: UnitKind, to: UnitKind): SupplyKind[] {
  const have = new Set<SupplyKind>(unitIndustrySupplyKinds(from));
  return unitIndustrySupplyKinds(to).filter((k) => !have.has(k));
}

/** Format one or two direct supply kinds as "Uses 1 Machines" or "Uses 1 Machines · 1 Silicon". */
export function formatSupplyNeeds(needs: readonly SupplyKind[]): string | null {
  if (!needs.length) return null;
  return `Uses ${needs.map((k) => `1 ${k}`).join(' · ')}`;
}

export const isCorridorBuilding = (building: BuildingKind): boolean => CORRIDOR_BUILDING_SET.has(building);

export const isIndustryMode = (view: Pick<PlayerView, 'industry' | 'rule_experiments'> | null | undefined): boolean =>
  Boolean(view?.industry || view?.rule_experiments?.industry);

export const isEgyptStrippedBuilding = (faction: Faction | undefined, item: ProductionItem, industry: boolean): boolean =>
  industry && faction === 'Egypt' && item.kind === 'Building' && isCorridorBuilding(item.building);

/**
 * Plain-language converter recipe shown on Industry (Beta) building cards, parsed by `<Amounts>`
 * so each material renders with its painted brass medallion.
 */
export function industryBuildingRecipe(
  building: BuildingKind,
  faction?: Faction,
  hasCombustion = true,
): string | null {
  const forgeName = faction === 'Germany' ? 'Ruhr Foundry' : 'Forge';
  switch (building) {
    case 'Forge':
      return '1 Iron → 1 Steel';
    case 'MunitionsWorks':
      return '1 Niter + 1 Coal → 1 Munitions';
    case 'Factory':
      return hasCombustion
        ? `Keeps ${forgeName} · 1 Steel + 1 Oil → 1 Machines`
        : `Keeps ${forgeName} · 1 Steel + 1 Oil → 1 Machines (from Combustion)`;
    case 'HaberBoschPlant':
      return '1 Steel → 2 Niter at a working Factory';
    case 'FertilizerWorks':
      return '1 Niter → +2 Food per working Farm';
    default:
      return null;
  }
}

/** Independent progressive reveal for the Steel header chip (appears once a Forge is built/building, or Steel supply/demand exists). */
export function showSteelChip(view: Pick<PlayerView, 'industry' | 'cities' | 'me' | 'research'>): boolean {
  const iv = view.industry;
  if (!iv) return false;
  const ownCities = view.cities.filter((c) => c.owner === view.me);
  if (!ownCities.length) return false;
  return (
    iv.steel_supply > 0 ||
    iv.steel_used > 0 ||
    (iv.steel_direct_used ?? 0) > 0 ||
    (iv.steel_reserved ?? 0) > 0 ||
    (iv.steel_idle ?? 0) > 0 ||
    (iv.forge_cities?.length ?? 0) > 0 ||
    Boolean(iv.building_forge) ||
    ownCities.some(
      (c) =>
        c.detail?.buildings.includes('Forge') ||
        c.detail?.buildings.includes('Factory') ||
        (c.detail?.producing?.kind === 'Building' && c.detail.producing.building === 'Forge') ||
        c.detail?.options.some((o) => itemSteelNeed(o.item) || Boolean(o.resource_blocker?.includes('Steel'))),
    )
  );
}

/** Independent progressive reveal for the Munitions header chip (appears once a Munitions Works is built/building, or Munitions supply/demand exists). */
export function showMunitionsChip(view: Pick<PlayerView, 'industry' | 'cities' | 'me' | 'research'>): boolean {
  const iv = view.industry;
  if (!iv) return false;
  const ownCities = view.cities.filter((c) => c.owner === view.me);
  if (!ownCities.length) return false;
  return (
    (iv.munitions_supply ?? 0) > 0 ||
    (iv.munitions_used ?? 0) > 0 ||
    (iv.munitions_reserved ?? 0) > 0 ||
    (iv.munitions_idle ?? 0) > 0 ||
    (iv.munitions_cities?.length ?? 0) > 0 ||
    Boolean(iv.building_munitions_works) ||
    ownCities.some(
      (c) =>
        c.detail?.buildings.includes('MunitionsWorks') ||
        (c.detail?.producing?.kind === 'Building' && c.detail.producing.building === 'MunitionsWorks') ||
        c.detail?.options.some((o) => itemMunitionsNeed(o.item) || Boolean(o.resource_blocker?.includes('Munitions'))),
    )
  );
}

/** Independent progressive reveal for the Machines header chip (appears once a Factory is built/building with Combustion, or Machines supply/demand exists). */
export function showMachinesChip(view: Pick<PlayerView, 'industry' | 'cities' | 'me' | 'research'>): boolean {
  const iv = view.industry;
  if (!iv) return false;
  const ownCities = view.cities.filter((c) => c.owner === view.me);
  if (!ownCities.length) return false;
  const hasCombustion = view.research.known.includes('Combustion');
  return (
    iv.machines_supply > 0 ||
    iv.machines_used > 0 ||
    (iv.machines_reserved ?? 0) > 0 ||
    (iv.machines_idle ?? 0) > 0 ||
    (hasCombustion && ((iv.factory_cities?.length ?? 0) > 0 || Boolean(iv.building_factory))) ||
    ownCities.some(
      (c) =>
        (hasCombustion && c.detail?.buildings.includes('Factory')) ||
        c.detail?.options.some((o) => itemMachinesNeed(o.item) || Boolean(o.resource_blocker?.includes('Machines'))),
    )
  );
}

/** Whether at least one Industry manufactured supply chip should appear in the header / phone rail. */
export function showIndustryChips(view: Pick<PlayerView, 'industry' | 'cities' | 'me' | 'research'>): boolean {
  return showSteelChip(view) || showMunitionsChip(view) || showMachinesChip(view);
}

export function ammoniaPlant(city: CityView): 'working' | 'building' | null {
  const d = city.detail;
  if (d?.buildings.includes('HaberBoschPlant')) return 'working';
  return d?.producing?.kind === 'Building' && d.producing.building === 'HaberBoschPlant' ? 'building' : null;
}

/** Working Forges (including those upgraded into Factories) supplying Steel. */
export const cityHasWorkingForge = (view: Pick<PlayerView, 'industry'>, cityId: number): boolean =>
  Boolean(view.industry?.forge_cities?.includes(cityId));

/** Working Factories include those devoted to ammonia. */
export const cityHasWorkingFactory = (view: Pick<PlayerView, 'industry'>, cityId: number): boolean =>
  Boolean(view.industry?.factory_cities?.includes(cityId));

/** Corridors where `cityId` is donor (`outgoing`) or recipient (`incoming`). */
export function cityCorridors(view: Pick<PlayerView, 'industry'>, cityId: number): { incoming: CorridorView[]; outgoing: CorridorView[] } {
  const all = view.industry?.active_corridors ?? [];
  return {
    incoming: all.filter((c) => c.to === cityId),
    outgoing: all.filter((c) => c.from === cityId),
  };
}

/** Interrupted corridors whose `blocked_at` pass lies on `hex`. */
export function blockedCorridorsAt(view: Pick<PlayerView, 'industry'>, hex: Hex): CorridorView[] {
  return (view.industry?.active_corridors ?? []).filter((c) => c.blocked_at && hexEq(c.blocked_at, hex));
}

export const corridorCityName = (view: Pick<PlayerView, 'cities'>, cityId: number): string =>
  view.cities.find((c) => c.id === cityId)?.name ?? 'another city';

/** Manufactured good (Steel, Munitions, Machines) a unit or aircraft is short of, with legacy fallback for `unsupplied_steel`. */
export function unsuppliedManufacturedGood(u: { unsupplied_manufactured?: ManufacturedGood | null; unsupplied_siege_steel?: boolean; unsupplied_steel?: boolean }): ManufacturedGood | null {
  return u.unsupplied_manufactured ?? (u.unsupplied_siege_steel || u.unsupplied_steel ? 'Steel' : null);
}

/** Converter building phrase for a missing manufactured good. */
export function unsuppliedConverterHint(good: ManufacturedGood): string {
  switch (good) {
    case 'Steel': return 'needs a working Forge and Iron';
    case 'Munitions': return 'needs a working Munitions Works, Niter and Coal';
    case 'Machines': return 'needs a working Factory, Steel and Oil';
  }
}

/** Combined shortage label ("Silicon and Machines", "Machines", "Iron", or null) for unit/aircraft stat tooltips. */
export function unsuppliedShortageName(u: { unsupplied?: Resource | null; unsupplied_manufactured?: ManufacturedGood | null; unsupplied_siege_steel?: boolean; unsupplied_steel?: boolean }): string | null {
  const mfg = unsuppliedManufacturedGood(u);
  if (u.unsupplied && mfg) return `${u.unsupplied} and ${mfg}`;
  return u.unsupplied ?? mfg;
}
