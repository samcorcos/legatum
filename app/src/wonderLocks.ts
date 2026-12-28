// The one-per-empire builds a city cannot start, and why: the world wonders it may still build some day, and the
// Mongols' Yam Relay Station. The desktop city panel (ui/CityPanel.tsx) and the phone's city page
// (mobile/pages/CityPage.tsx) both show these. No JSX.
import { BUILDING_STATS, GREAT_WORKS, greatWorkRequirement, isGreatWork, itemName, techName, buildingRequires } from './data';
import { isIndustryMode } from './industry';
import type { BuildingKind, CityView, PlayerView, ProductionItem, ProductionOption } from './types';

/** A world wonder this city cannot start now, with its listed cost and the reason. */
export interface LockedWonder { building: BuildingKind; name: string; cost: number; blocker: string }

const madeIn = (c: CityView): (ProductionItem | null)[] => [c.detail?.producing ?? null, ...(c.detail?.production_queue ?? [])];

/** Your other city already building or queueing a world wonder (one at a time per empire), and which. */
export function otherWonderSite(view: PlayerView, city: CityView): { city: CityView; building: BuildingKind; now: boolean } | null {
  for (const c of view.cities) {
    if (c.owner !== view.me || c.id === city.id || !c.detail) continue;
    const item = madeIn(c).find((i): i is Extract<ProductionItem, { kind: 'Wonder' }> => i?.kind === 'Wonder' && isGreatWork(i.building));
    if (item) return { city: c, building: item.building, now: c.detail.producing?.kind === 'Wonder' && c.detail.producing.building === item.building };
  }
  return null;
}

/** The world wonder this empire completed (each builds only one), if any. */
export const ownWonder = (view: PlayerView): BuildingKind | null => view.great_works?.find((w) => w.player === view.me && w.completed)?.completed ?? null;

/**
 * The world wonders this city could build some day but not now, each with why. A wonder no one can build any more
 * (completed anywhere, or this empire's one is used) is left out: it is closed, not locked.
 */
export function lockedWonders(view: PlayerView, city: CityView, options: readonly ProductionOption[] = city.detail?.options ?? []): LockedWonder[] {
  const d = city.detail;
  // In a missions game a wonder is offered only where a mission under way asks for it.
  if (!d || ownWonder(view) || view.rule_experiments?.missions) return [];
  const faction = view.players.find((p) => p.id === city.owner)?.faction;
  const other = otherWonderSite(view, city);
  const blocker = (building: BuildingKind): string => {
    if (other) return `A world wonder is already being built or queued in ${other.city.name}.`;
    const tech = buildingRequires(building, isIndustryMode(view));
    if (tech && !view.research.known.includes(tech)) return `Needs ${techName(tech, isIndustryMode(view))}.`;
    const required = greatWorkRequirement(building);
    if (required) {
      const name = itemName({ kind: 'Building', building: required[0] });
      if (!d.buildings.includes(required[0])) return `Build ${name} in this city first.`;
      const count = view.cities.filter((c) => c.owner === view.me && c.detail?.buildings.includes(required[0])).length;
      if (count < required[1]) return `Needs ${required[1]} cities with ${name}; you have ${count}.`;
    }
    return 'No land tile of yours within 3 tiles can hold it.';
  };
  return GREAT_WORKS.filter((b) => !view.great_works?.some((w) => w.completed === b)
    && !options.some((o) => o.item.kind === 'Wonder' && o.item.building === b))
    .map((building) => ({ building, name: itemName({ kind: 'Building', building }, faction), cost: BUILDING_STATS[building].cost, blocker: blocker(building) }));
}

/**
 * Why a Mongol city offers no Yam Relay Station to place: it stands already (here, elsewhere, or in a rival's hands),
 * another of your cities is building it, or no tile here qualifies. Null when the city offers one, or is not Mongol.
 */
export function yamRelayHint(view: PlayerView, city: CityView): string | null {
  if (view.players.find((p) => p.id === city.owner)?.faction !== 'Mongols') return null;
  if (city.detail?.options.some((o) => o.item.kind === 'Wonder' && o.item.building === 'YamRelayStation')) return null;
  const hall = view.courier_halls?.find((h) => h.of === city.owner);
  const nameOf = (id: number, fallback: string) => view.cities.find((c) => c.id === id)?.name ?? fallback;
  if (hall) return hall.holder === city.owner ? `The Yam Relay Station already stands in ${nameOf(hall.city, 'your city')}.`
    : `The Yam Relay Station stands in ${nameOf(hall.city, 'a rival city')}; retake the city instead.`;
  const building = view.cities.find((c) => c.owner === city.owner && c.id !== city.id && c.detail && madeIn(c).some((i) => i?.kind === 'Wonder' && i.building === 'YamRelayStation'));
  return building ? `The Yam Relay Station is already being built in ${building.name}.` : 'No tile here can hold the Yam Relay Station.';
}
