// Industry (Beta) (#3333) view helpers shared across HUD, panels, map overlays, and tests.
import { hexEq } from './hex';
import type { BuildingKind, CorridorView, Faction, Hex, PlayerView, ProductionItem, UnitKind } from './types';

/** Armour and aircraft that require 1 Machines supply and a working Factory in Industry (Beta) mode. */
export const MACHINES_UNITS: readonly UnitKind[] = [
  'EarlyTank',
  'Tank',
  'MainBattleTank',
  'AutonomousArmour',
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

export const unitMachinesNeed = (unit: UnitKind): boolean => MACHINES_SET.has(unit);

export const itemMachinesNeed = (item: ProductionItem): boolean =>
  item.kind === 'Unit' && unitMachinesNeed(item.unit);

export const isCorridorBuilding = (building: BuildingKind): boolean => CORRIDOR_BUILDING_SET.has(building);

export const isIndustryMode = (view: Pick<PlayerView, 'industry' | 'rule_experiments'> | null | undefined): boolean =>
  Boolean(view?.industry || view?.rule_experiments?.industry);

export const isEgyptStrippedBuilding = (faction: Faction | undefined, item: ProductionItem, industry: boolean): boolean =>
  industry && faction === 'Egypt' && item.kind === 'Building' && isCorridorBuilding(item.building);

/**
 * Whether the TopBar / phone supply rail should show Steel and Machines chips: only in Industry (Beta),
 * once the player has a city and Industrialization/Combustion, a Factory, or active Machines demand exists.
 */
export function showIndustryChips(view: Pick<PlayerView, 'industry' | 'cities' | 'me' | 'research'>): boolean {
  const iv = view.industry;
  if (!iv) return false;
  if (!view.cities.some((c) => c.owner === view.me)) return false;
  return (
    iv.steel_supply > 0 ||
    iv.steel_used > 0 ||
    iv.machines_used > 0 ||
    (iv.machines_reserved ?? 0) > 0 ||
    (iv.factory_cities?.length ?? 0) > 0 ||
    view.research.era >= 4 ||
    view.research.known.includes('Industrialization') ||
    view.research.known.includes('Combustion')
  );
}

/** Whether `cityId` currently supplies 1 Steel via a working Factory. */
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
