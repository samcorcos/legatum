import { tileIndex } from '../hex';
import { scholarsOf } from '../scholars';
import type { BuildingKind, ImprovementKind, PlayerView } from '../types';
import { constructionStage, sitesOf } from './constructionSites';
import { neighborIndex } from './grid';
import { landmarksOf } from './landmarks';
import { tombPieces } from './tombLandmark';

/** Matches legatum_render::board::packets::Improvement. */
export interface ImprovementSite {
  tile: number;
  kind: ImprovementKind;
  upgraded: boolean;
  /** Burnt, as this seat sees it now or last saw it. */
  pillaged: boolean;
}

/** Matches legatum_render::board::packets::Site. */
export interface Site { tile: number; kind: 'Camp' | 'Ruin' | (typeof TOMB)[number] }

const TOMB = ['TombStage1', 'TombStage2', 'TombStage3', 'Tomb'] as const;
/** Each Royal Tomb begun or standing, by the tile the 2D map paints it on. */
const tombs = (view: PlayerView) => new Map(tombPieces(view).flatMap(({ tile, k }) => { const kind = TOMB[constructionStage(k) - 1]; return kind ? [[tile, kind] as const] : []; }));

/**
 * The wonders this seat is told of, by tile: a finished one, or one being built with its stage, 1 to 3. Both are public also on land he has
 * not explored, so this says nothing else.
 */
export function landmarkPacket(view: PlayerView): [number, BuildingKind, number?][] {
  const rows = new Map<number, [number, BuildingKind, number?]>();
  for (const s of sitesOf(view)) if (!s.walls && s.stage) rows.set(s.tile, [s.tile, s.building, Math.min(s.stage, 3)]);
  for (const l of landmarksOf(view)) rows.set(l.tile, [l.tile, l.building]);
  return [...rows.values()].sort((a, b) => a[0] - b[0]);
}

/** The camps, ruins and Royal Tombs this seat knows of, by tile, as the 2D map shows them. */
export function sitePacket(view: PlayerView): Site[] {
  const { width, height, tiles, barbarian_camps } = view, tomb = tombs(view);
  const camps = new Set((barbarian_camps ?? []).map((c) => tileIndex(c.pos, width, height)));
  return tiles.flatMap((t, tile): Site[] => {
    const kind = camps.has(tile) ? 'Camp' : t.ruin ? 'Ruin' : tomb.get(tile);
    return t.explored && kind ? [{ tile, kind }] : [];
  });
}

/** The hexes in sight where this seat sees Fish, in order. The board shows none on remembered water. */
export const fishPacket = (view: PlayerView): number[] => view.tiles.flatMap((t, tile) => t.explored && t.visible && t.resource === 'Fish' ? [tile] : []);

/** Matches legatum_render::board::caravans::Route. */
export type CaravanRoute = NonNullable<PlayerView['caravans']>[number];

/** Road traffic this seat can see (Food, Production, and tech diffusion), merged into one stream per road and era. While a turn plays back, a road may not be there yet, and then nothing goes along it. */
export function caravanPacket(view: PlayerView): CaravanRoute[] {
  const { tiles, width, height } = view;
  const linked = (a: number, b: number) => [0, 1, 2, 3, 4, 5].some((side) => neighborIndex(a, side, width, height) === b && (tiles[a]!.road ?? 0) >> (6 - side) % 6 & 1);
  const merged = new Map<string, CaravanRoute>();
  const add = (path: number[], load: number, era: number) => {
    const key = `${era}:${path.join(',')}`;
    const existing = merged.get(key);
    if (existing) existing.load += load;
    else merged.set(key, { path, load, era });
  };
  for (const { path, load, era } of view.caravans ?? []) add(path, load, era);
  for (const { path, era } of scholarsOf(view)) add(path, 1, era);
  return [...merged.values()].filter(({ path }) => path.every((tile, k) => tiles[tile]?.explored && (!k || linked(path[k - 1]!, tile))));
}

/** The works standing on the land this seat knows, by tile. */
export function improvementPacket(view: PlayerView): ImprovementSite[] {
  const { width, height, tiles, me } = view;
  const tomb = tombs(view), blocked = new Set([...view.cities, ...view.barbarian_camps ?? []].filter((c) => c.visible).map((c) => tileIndex(c.pos, width, height)));
  return tiles.flatMap((t, tile) => {
    const work = t.explored && !blocked.has(tile) && !tomb.has(tile) ? t.improvement : undefined;
    // A foreign upgrade is private. Do not even inspect its value.
    // Remembered land shows the works last seen there, which the renderer fades.
    return work ? [{ tile, kind: work.kind, upgraded: t.visible && t.owner === me && work.upgraded === true, pillaged: work.pillaged === true }] : [];
  });
}
