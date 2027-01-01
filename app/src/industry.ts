// Industry (Beta) (#3333, #3691) view helpers shared across HUD, panels, map overlays, and tests.
import { hexEq } from './hex';
import { amountOf } from './stockpile';
import rules from './rules.generated.json' with { type: 'json' };
import type {
  BuildingKind,
  CityView,
  CorridorView,
  Cost,
  Faction,
  Hex,
  ManufacturedGood,
  PlayerView,
  ProductionItem,
  SupplyKind,
  UnitKind,
} from './types';

/** What each unit and building costs in materials in Industry (core `industry::item_costs`). */
const UNIT_COSTS = rules.industry.unitCosts as unknown as Record<UnitKind, Cost[]>;
const BUILDING_COSTS = rules.industry.buildingCosts as unknown as Partial<Record<BuildingKind, Cost[]>>;
export const unitIndustryCosts = (unit: UnitKind): readonly Cost[] => UNIT_COSTS[unit] ?? [];
export const buildingIndustryCosts = (building: BuildingKind): readonly Cost[] => BUILDING_COSTS[building] ?? [];
export const RECIPES = rules.industry.recipes as unknown as Record<ManufacturedGood | 'Niter', { uses: Cost[]; makes: number }>;
/** "2 Iron and 1 Coal": what one works uses up for a turn of work (core `industry::recipe`). */
export const recipeUses = (made: ManufacturedGood | 'Niter'): string => RECIPES[made].uses.map((c) => `${c.amount} ${c.kind}`).join(' and ');
/** "3 Steel": what that turn of work makes. */
export const recipeMakes = (made: ManufacturedGood | 'Niter'): string => `${RECIPES[made].makes} ${made}`;
const turns = (made: ManufacturedGood | 'Niter') => `${recipeUses(made)} into ${recipeMakes(made)}`;

/** Show upgrades in the same order in material answers and in their raw ingredient answers. */
export const INDUSTRY_UNITS_BY_ERA: readonly UnitKind[] = (rules.unitOrder as UnitKind[]).slice()
  .sort((a, b) => rules.unitStats[a].eraTier - rules.unitStats[b].eraTier);
const users = (good: ManufacturedGood): readonly UnitKind[] =>
  INDUSTRY_UNITS_BY_ERA.filter((u) => unitIndustryCosts(u).some((c) => c.kind === good));
/** "10 to 30 Munitions": what the units that need `good` cost, from the least to the most. */
export function costRange(good: ManufacturedGood): string {
  const amounts = users(good).map((u) => amountOf(unitIndustryCosts(u), good));
  const least = Math.min(...amounts), most = Math.max(...amounts);
  return `${least === most ? least : `${least} to ${most}`} ${good}`;
}
export const STEEL_UNITS = users('Steel');
export const MUNITIONS_UNITS = users('Munitions');
export const MICROCHIP_UNITS = users('Microchips');
export const MACHINES_UNITS = users('Machines');

/** Buildings that can receive Factory-to-Factory road corridor Production support (and Egypt's stripped line). */
export const CORRIDOR_BUILDINGS: readonly BuildingKind[] = ['Workshop', 'Forge', 'Factory'];

const CORRIDOR_BUILDING_SET = new Set<BuildingKind>(CORRIDOR_BUILDINGS);

export const isCorridorBuilding = (building: BuildingKind): boolean => CORRIDOR_BUILDING_SET.has(building);

export const isIndustryMode = (view: Pick<PlayerView, 'industry' | 'rule_experiments'> | null | undefined): boolean =>
  Boolean(view?.industry || view?.rule_experiments?.industry);

export const isEgyptStrippedBuilding = (faction: Faction | undefined, item: ProductionItem, industry: boolean): boolean =>
  industry && faction === 'Egypt' && item.kind === 'Building' && isCorridorBuilding(item.building);

/** What a building makes, as its card says it, parsed by `<Amounts>` so each material shows its picture. */
export function industryBuildingRecipe(building: BuildingKind): string | null {
  switch (building) {
    case 'Forge':
      return `Turns ${turns('Steel')} each turn`;
    case 'ChipFab':
      return `Turns ${turns('Microchips')} each turn`;
    case 'MunitionsWorks':
      return `Turns ${turns('Munitions')} each turn`;
    case 'Factory':
      return `Turns ${turns('Machines')} each turn`;
    case 'HaberBoschPlant':
      return `Turns ${turns('Niter')} each turn. The city makes no Steel`;
    case 'FertilizerWorks':
      return '+2 Food per working Farm';
    default:
      return null;
  }
}

/** The city's Haber–Bosch Plant. `producing` is what the city builds once this turn's orders count. */
export function ammoniaPlant(city: CityView, producing: ProductionItem | null): 'working' | 'building' | null {
  if (city.detail?.buildings.includes('HaberBoschPlant')) return 'working';
  return producing?.kind === 'Building' && producing.building === 'HaberBoschPlant' ? 'building' : null;
}

/** What a Factory does each turn. Its Steel stops when work on a Haber–Bosch Plant starts (core `industry::steel_diverted`). */
export function factoryNote(plant: 'working' | 'building' | null): string {
  const machines = `Turns ${turns('Machines')} each turn`;
  if (plant === 'working') return `${machines}, and ${turns('Niter')}`;
  if (plant === 'building') return `${machines}. It makes no Steel while the plant is being built`;
  return `${machines}, and ${turns('Steel')}`;
}

/** The building that makes each good (core `stockpile::works_that_make`). */
export const WORKS_OF: Partial<Record<SupplyKind, BuildingKind>> = { Niter: 'HaberBoschPlant', Steel: 'Forge', Munitions: 'MunitionsWorks', Machines: 'Factory', Microchips: 'ChipFab' };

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
