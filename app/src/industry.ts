// Industry (Beta) (#3333, #3691) view helpers shared across HUD, panels, map overlays, and tests.
import { hexEq } from './hex';
import rules from './rules.generated.json' with { type: 'json' };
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
  TechId,
  UnitKind,
} from './types';

/** What each unit costs in Industry, as exported by core industry::unit_supply_kinds. */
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

/** The strategic resources behind each good, through every step (core `stockpile::recipe`). */
export const INDUSTRY_INPUTS: Partial<Record<SupplyKind, readonly Resource[]>> = {
  Steel: ['Iron'],
  Munitions: ['Niter', 'Coal'],
  Machines: ['Iron', 'Oil'],
  Microchips: ['Iron', 'Oil', 'Silicon'],
};

/** What a Factory, Munitions Works or Chip Fab uses in a turn when nothing runs short, and the Steel a Haber–Bosch Plant being built stops (core `stockpile::works_take`). */
export function worksTake(item: ProductionItem | null, known: readonly TechId[], industry: boolean): Partial<Record<SupplyKind, number>> {
  if (!industry || item?.kind !== 'Building') return {};
  switch (item.building) {
    case 'Factory': return { Steel: 1, Oil: 1 };
    case 'MunitionsWorks': return { Niter: rules.industry.munitionsPerWorks, Coal: rules.industry.munitionsPerWorks };
    case 'ChipFab': return { Machines: 1, Silicon: 1, ...(known.includes('NuclearFission') ? {} : { Oil: 1 }) };
    case 'HaberBoschPlant': return { Steel: 1 };
    default: return {};
  }
}

/** The inputs a new Factory, Munitions Works or Chip Fab may not start without (core `stockpile::works_inputs`). A Factory waits only for Steel. */
export const worksInputs = (item: ProductionItem | null, known: readonly TechId[], industry: boolean): readonly SupplyKind[] =>
  item?.kind === 'Building' && item.building === 'HaberBoschPlant' ? [] : (Object.keys(worksTake(item, known, industry)) as SupplyKind[])
    .filter((kind) => kind === 'Steel' || item?.kind !== 'Building' || item.building !== 'Factory');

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
      return '1 Iron → 1 Steel each turn';
    case 'ChipFab':
      return `1 Machines + ${nuclearFission ? '' : '1 Oil + '}1 Silicon → ${MICROCHIPS_PER_FAB} Microchips each turn`;
    case 'MunitionsWorks':
      return `1 Niter + 1 Coal → 1 Munitions, up to ${MUNITIONS_PER_WORKS} times each turn`;
    case 'Factory':
      return hasCombustion
        ? `Keeps ${forgeName} · 1 Steel + 1 Oil → 1 Machines each turn`
        : `Keeps ${forgeName} · 1 Steel + 1 Oil → 1 Machines each turn (from Combustion)`;
    case 'HaberBoschPlant':
      return 'Makes 2 Niter each turn instead of 1 Steel';
    case 'FertilizerWorks':
      return '+2 Food per working Farm';
    default:
      return null;
  }
}

export function ammoniaPlant(city: CityView): 'working' | 'building' | null {
  const d = city.detail;
  if (d?.buildings.includes('HaberBoschPlant')) return 'working';
  return d?.producing?.kind === 'Building' && d.producing.building === 'HaberBoschPlant' ? 'building' : null;
}

/** What a working Factory turns into what each turn. Its Steel stops when work on a Haber–Bosch Plant starts (core `industry::steel_diverted`). */
export function factoryNote(plant: 'working' | 'building' | null): string {
  const machines = '1 Steel + 1 Oil → 1 Machines';
  if (plant === 'working') return `${machines}, plus 2 Niter each turn`;
  if (plant === 'building') return `${machines} each turn. It makes no Steel while the plant is being built`;
  return `1 Iron → 1 Steel, then ${machines} each turn`;
}

/** Working Forges (including those upgraded into Factories) making Steel. */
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
