import { ERA_COUNT, FACTIONS } from '../data';
import { unmetSeats } from '../empires';
import type { CityView, Faction, PlayerView } from '../types';
import { ownerColor } from './unitModel';
import { CITY_TIERS, cityTier, ringEraOf, type CityTier } from './cityArt';

export type CityRow = [tile: number, id: number, tier: number, era: number, faction: Faction | null, walls: number, approaches: number, burnt: number, color: [number, number, number], people: number];

/**
 * One town as the renderer reads it (legatum_render::board::packets), in sight or remembered. The view holds the size last seen; the rules
 * make the owner and the Walls public through the fog. An empire not met yet has no people, nor a bastion that would name it.
 * The Walls of Constantinople are drawn when the view has them: `hideUnmetLandmarks` takes them out, except once you queue War.
 *
 * Walls: 0 none, 1 to 4 standing, 5 being built with none standing. The Walls of Constantinople: 6 to 8 the stage they are
 * built to with no others standing, 9 standing, 10 to 12 the stage with ordinary Walls standing.
 *
 * Burnt: 0 unhurt, 1 smoke alone, 2 to 4 one to three fires, as the board draws them. The view holds the health last seen, so a
 * remembered town stays as black as it was left.
 *
 * Color: what the flags over the town wear, its owner's colour on the map.
 *
 * People: its population, also the one last seen. A village adds houses with each.
 */
export function cityRow(view: PlayerView, c: CityView, i: number): CityRow | undefined {
  const tile = view.tiles[i];
  if (!tile?.explored) return;
  const owner = view.players.find(p => p.id === c.owner);
  if (!owner || !Number.isInteger(owner.era) || owner.era < 1 || owner.era > ERA_COUNT ||
      !FACTIONS.includes(owner.faction)) return;
  const met = !unmetSeats(view).has(c.owner), stage = c.constantinople_walls_stage ?? 0;
  // Swiss bastions use the Renaissance ring. Later levels share its geometry.
  const walls = stage ? 5 + stage + (c.walls ? 4 : 0)
    : !c.walls ? (c.walls_building ? 5 : 0)
    : c.constantinople_walls ? 9
    : met && owner.faction === 'Switzerland' ? 4 : Math.min(4, ringEraOf(c.walls_level ?? 1) + 1);
  // Bit six marks a road node, not an entrance through the walls.
  const approaches = walls ? (tile.road ?? 0) & 63 : 0;
  const { age, size } = townLook(view, c);
  return [i, c.id, CITY_TIERS.indexOf(size), age + 1, met ? owner.faction : null, walls, approaches, burntBy(c.hp, c.max_hp), ownerColor(view, c.owner), Math.min(255, c.population)];
}

/** Whether a town has a ring round it, standing or being built. */
const ringed = (c: CityView) => !!(c.walls || c.walls_building || c.constantinople_walls_stage);

/** What a solid town's room follows from: its owner's age (0 is Ancient), its size, and whether a ring goes round it. */
export interface TownLook { age: number; size: CityTier; walled: boolean }

/** The look the renderer is sent (`cityRow`), for the marks that keep clear of the town. */
export const townLook = (view: Pick<PlayerView, 'players'>, c: CityView): TownLook =>
  ({ age: (view.players.find((p) => p.id === c.owner)?.era ?? 1) - 1, size: cityTier(c.population), walled: ringed(c) });

/** How far a town with this health left has burnt, as `CityRow` counts it. The worst look comes before the town falls, not with it. */
export function burntBy(hp: number, max: number): number {
  const hurt = (max - hp) / max;
  return [.02, .35, .65, .9].filter((from) => hurt > from).length;
}
