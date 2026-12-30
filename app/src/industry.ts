// Industry (Beta) (#3333, #3691) view helpers shared across HUD, panels, map overlays, and tests.
import { hexEq } from './hex';
import rules from './rules.generated.json' with { type: 'json' };
import type {
  BuildingKind,
  CityView,
  CorridorView,
  Faction,
  Hex,
  IndustryView,
  ManufacturedGood,
  PlayerView,
  ProductionItem,
  Resource,
  SupplyKind,
  UnitKind,
} from './types';

/** Direct supply on the unit card, as exported by core industry::unit_supply_kinds. */
const unitNeeds = rules.industry.unitNeeds as Record<UnitKind, SupplyKind[]>;
export const unitIndustrySupplyKinds = (unit: UnitKind): readonly SupplyKind[] => unitNeeds[unit] ?? [];
export const MICROCHIPS_PER_FAB = rules.industry.microchipsPerFab;
export const MUNITIONS_PER_WORKS = rules.industry.munitionsPerWorks;

/** Show upgrades in the same order in material answers and in their raw ingredient answers. */
export const INDUSTRY_UNITS_BY_ERA: readonly UnitKind[] = (rules.unitOrder as UnitKind[]).slice()
  .sort((a, b) => rules.unitStats[a].eraTier - rules.unitStats[b].eraTier);
const users = (good: ManufacturedGood): readonly UnitKind[] =>
  INDUSTRY_UNITS_BY_ERA.filter((u) => unitIndustrySupplyKinds(u).includes(good));
export const STEEL_UNITS = users('Steel');
export const MUNITIONS_UNITS = users('Munitions');
export const MICROCHIP_UNITS = users('Microchips');
export const MACHINES_UNITS = users('Machines');

/** Buildings that can receive Factory-to-Factory road corridor Production support (and Egypt's stripped line). */
export const CORRIDOR_BUILDINGS: readonly BuildingKind[] = ['Workshop', 'Forge', 'Factory'];

const CORRIDOR_BUILDING_SET = new Set<BuildingKind>(CORRIDOR_BUILDINGS);

/** Plain-language summary for Egypt's 0-Production Workshop/Forge/Factory cards in Industry (Beta). */
export const EGYPT_INDUSTRY_NOTE = '0 Production (Egypt); unlocks Steel, Machines, tanks and aircraft';

export const unitSteelNeed = (unit: UnitKind): boolean => unitIndustrySupplyKinds(unit).includes('Steel');
export const unitMunitionsNeed = (unit: UnitKind): boolean => unitIndustrySupplyKinds(unit).includes('Munitions');
export const unitMachinesNeed = (unit: UnitKind): boolean => unitIndustrySupplyKinds(unit).includes('Machines');

export const itemSteelNeed = (item: ProductionItem): boolean =>
  item.kind === 'Unit' && unitSteelNeed(item.unit);

export const itemMunitionsNeed = (item: ProductionItem): boolean =>
  item.kind === 'Unit' && unitMunitionsNeed(item.unit);

export const itemMachinesNeed = (item: ProductionItem): boolean =>
  item.kind === 'Unit' && unitMachinesNeed(item.unit);

export const unitMicrochipsNeed = (unit: UnitKind): boolean => unitIndustrySupplyKinds(unit).includes('Microchips');
export const itemMicrochipsNeed = (item: ProductionItem): boolean => item.kind === 'Unit' && unitMicrochipsNeed(item.unit);

export const chipBatches = (chips: number) => Math.ceil(Math.max(0, chips) / MICROCHIPS_PER_FAB);
export const chipCommitments = (iv: IndustryView) => (iv.microchips_used ?? 0) + (iv.microchips_reserved ?? 0);

/** Project core's FabInputs for pending orders. Machines include committed batches,
 * Steel counts only direct users and Oil starts net of the original batches' extra fuel. */
export function projectMicrochips(iv: IndustryView, delta: {
  chips?: number; deployed?: number; machines?: number; steel?: number; factories?: number; fabs?: number; oil?: number; silicon?: number;
} = {}) {
  const committed = chipCommitments(iv) + (delta.chips ?? 0);
  const direct = Math.max(0, iv.machines_used + (iv.machines_reserved ?? 0) + (delta.machines ?? 0) - chipBatches(committed));
  const fabs = (iv.chip_fab_cities?.length ?? 0) + (delta.fabs ?? 0);
  const silicon = (iv.silicon_available ?? 0) + (delta.silicon ?? 0);
  const factories = (iv.factory_cities?.length ?? 0) + (delta.factories ?? 0) - direct;
  const steel = iv.steel_supply - (iv.steel_direct_used ?? 0) - (iv.steel_reserved ?? 0) - (delta.steel ?? 0) - direct;
  const extra = iv.nuclear_fission ? 0 : 1;
  const oil = (iv.oil_available ?? 0) + chipBatches(chipCommitments(iv)) * extra + (delta.oil ?? 0) - direct;
  // An idle Tank cannot take the second chip from an older, running batch.
  // Only fielded units keep priority. A queued Drone cannot take a disbanded Jet's place.
  const used = iv.microchips_used ?? 0;
  const covered = Math.min(iv.microchips_supply ?? 0, used - (iv.microchips_idle ?? 0), used + (delta.deployed ?? 0), committed);
  const batches = Math.max(chipBatches(covered), Math.min(factories, steel, Math.floor(oil / (1 + extra))));
  const supply = Math.max(0, Math.min(fabs, silicon, batches)) * MICROCHIPS_PER_FAB;
  const required = chipBatches(committed + 1);
  const reason = supply > committed ? null
    : fabs < required ? 'build a Chip Fab'
    : silicon < required ? 'each Chip Fab needs 1 Silicon'
    : factories < required ? 'a working Factory must supply Machines'
    : steel < required ? 'Machines need Steel from a working Forge'
    : iv.nuclear_fission ? 'Machines need 1 Oil'
    : 'each batch needs 1 Oil for Machines and 1 extra Oil until Nuclear Fission';
  const fabBlocker = silicon < fabs ? 'Needs 1 spare Silicon'
    : Math.min(factories, steel) < fabs ? 'Needs spare Machines from a working Factory with Steel'
    : oil >= fabs * (1 + extra) ? null
    : iv.nuclear_fission ? 'Needs 1 spare Oil for Machines' : 'Needs 2 spare Oil, 1 for Machines and 1 for the Chip Fab';
  return { supply, committed, fabBlocker, blocker: reason ? `Needs 1 Microchip: ${reason}.` : null };
}

const manufactured = (k: SupplyKind): k is ManufacturedGood =>
  k === 'Steel' || k === 'Munitions' || k === 'Machines' || k === 'Microchips';

export const unitManufacturedNeed = (unit: UnitKind): ManufacturedGood | null =>
  unitIndustrySupplyKinds(unit).find(manufactured) ?? null;

/** Excludes the raw inputs used by converters. */
export const unitDirectRawNeed = (unit: UnitKind): Resource | null =>
  unitIndustrySupplyKinds(unit).find((k): k is Resource => !manufactured(k)) ?? null;

/** Direct strategic supply kinds newly required when upgrading from `from` to `to` in Industry (Beta). */
export function upgradeIndustrySupplyNeeds(from: UnitKind, to: UnitKind): SupplyKind[] {
  const have = new Set<SupplyKind>(unitIndustrySupplyKinds(from));
  return unitIndustrySupplyKinds(to).filter((k) => !have.has(k));
}

/** Format direct supply kinds as "Uses 1 Machines" or "Uses 1 Microchip · 1 Munitions". */
export function formatSupplyNeeds(needs: readonly SupplyKind[]): string | null {
  if (!needs.length) return null;
  return `Uses ${needs.map((k) => `1 ${k === 'Microchips' ? 'Microchip' : k}`).join(' · ')}`;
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
  nuclearFission = false,
): string | null {
  const forgeName = faction === 'Germany' ? 'Ruhr Foundry' : 'Forge';
  switch (building) {
    case 'Forge':
      return '1 Iron → 1 Steel';
    case 'ChipFab':
      return `1 Machines + ${nuclearFission ? '' : '1 Oil + '}1 Silicon → ${MICROCHIPS_PER_FAB} Microchips`;
    case 'MunitionsWorks':
      return `1 Niter + 1 Coal → 1 Munitions · up to ${MUNITIONS_PER_WORKS} per Works`;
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

/** Independent progressive reveal for the Machines header chip (show the recipe at Combustion, or earlier for existing demand). */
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
    hasCombustion ||
    ownCities.some(
      (c) =>
        c.detail?.options.some((o) => itemMachinesNeed(o.item) || Boolean(o.resource_blocker?.includes('Machines'))),
    )
  );
}

export function showMicrochipsChip(view: Pick<PlayerView, 'industry' | 'research' | 'cities' | 'me'>): boolean {
  const iv = view.industry;
  return !!iv && view.cities.some((c) => c.owner === view.me) && Boolean(
    view.research.known.includes('Semiconductors') || iv.microchips_used || iv.microchips_reserved
    || iv.microchips_supply || iv.chip_fab_cities?.length || iv.building_chip_fab,
  );
}

/** Whether at least one Industry manufactured supply chip should appear in the header / phone rail. */
export function showIndustryChips(view: Pick<PlayerView, 'industry' | 'cities' | 'me' | 'research'>): boolean {
  return showSteelChip(view) || showMunitionsChip(view) || showMachinesChip(view) || showMicrochipsChip(view);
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

/** Manufactured good a unit or aircraft is short of, with legacy fallback for `unsupplied_steel`. */
export function unsuppliedManufacturedGood(u: { unsupplied_manufactured?: ManufacturedGood | null; unsupplied_siege_steel?: boolean; unsupplied_steel?: boolean }): ManufacturedGood | null {
  return u.unsupplied_manufactured ?? (u.unsupplied_siege_steel || u.unsupplied_steel ? 'Steel' : null);
}

/** Converter building phrase for a missing manufactured good. */
export function unsuppliedConverterHint(good: ManufacturedGood): string {
  switch (good) {
    case 'Steel': return 'needs a working Forge and Iron';
    case 'Munitions': return 'needs a working Munitions Works, Niter and Coal';
    case 'Microchips': return 'needs a working Chip Fab, Machines and Silicon';
    case 'Machines': return 'Working Factories make Machines from Steel and Oil';
  }
}

/** Combined shortage label ("Microchips and Munitions", "Machines", "Iron", or null) for unit/aircraft stat tooltips. */
export function unsuppliedShortageName(u: { unsupplied?: Resource | null; also_unsupplied?: ManufacturedGood | null; unsupplied_manufactured?: ManufacturedGood | null; unsupplied_siege_steel?: boolean; unsupplied_steel?: boolean }): string | null {
  const mfg = unsuppliedManufacturedGood(u);
  if (u.also_unsupplied && mfg) return [u.unsupplied, mfg, u.also_unsupplied].filter(Boolean).join(' and ');
  if (u.unsupplied && mfg) return `${u.unsupplied} and ${mfg}`;
  return u.unsupplied ?? mfg;
}
