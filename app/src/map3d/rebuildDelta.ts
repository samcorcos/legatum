import type { Hex, PlayerView } from '../types';
import { fromOffset, toOffset } from '../hex';
import type { World } from './world';

export interface ViewDelta {
  fogTiles: number[];
  revealedTiles: number[];
  ownersChanged: boolean;
  ownerTiles: number[];
  roadsChanged: boolean;
  improvementsChanged: boolean;
  improvementPresenceTiles: number[];
  citiesChanged: boolean;
  cityPositionsChanged: boolean;
  staticChanged: boolean;
}

export interface StaticRebuildPlan {
  grid: boolean;
  borders: boolean;
  flora: boolean;
  roads: boolean;
  cities: boolean;
  improvements: boolean;
}

function hexDist(a: Hex, b: Hex): number {
  const dq = a.q - b.q, dr = a.r - b.r;
  return Math.max(Math.abs(dq), Math.abs(dr), Math.abs(dq + dr));
}

function tileIndexOf(h: Hex, w: number, hgt: number): number {
  const [c, r] = toOffset(h);
  return c < 0 || r < 0 || c >= w || r >= hgt ? -1 : r * w + c;
}

function tileNearAnyCity(tile: number, cities: readonly PlayerView['cities'][number][], w: number): boolean {
  if (!cities.length) return false;
  const h = fromOffset(tile % w, Math.floor(tile / w));
  return cities.some((c) => hexDist(h, c.pos) <= 2);
}

/** Compare only properties consumed by the static 3D layers. The fogged view is the sole input. */
export function viewDelta(before: PlayerView, after: PlayerView, a: World, b: World): ViewDelta {
  const fogTiles: number[] = [];
  const revealedTiles: number[] = [];
  const ownerTiles: number[] = [];
  const improvementPresenceTiles: number[] = [];
  let roadsChanged = false;
  let improvementsChanged = false;
  let citiesChanged = before.cities.length !== after.cities.length;
  let cityPositionsChanged = citiesChanged;

  for (let i = 0; i < b.fog.length; i++) {
    if (a.fog[i] !== b.fog[i]) {
      fogTiles.push(i);
      if (!a.fog[i] !== !b.fog[i]) revealedTiles.push(i);
    }
    if (a.owner[i] !== b.owner[i]) ownerTiles.push(i);
    const bt = before.tiles[i], at = after.tiles[i];
    if (!roadsChanged && (bt?.road ?? 0) !== (at?.road ?? 0)) roadsChanged = true;
    const bi = bt?.improvement, ai = at?.improvement;
    if (bi?.kind !== ai?.kind || bi?.pillaged !== ai?.pillaged) {
      improvementsChanged = true;
      if (Boolean(bi) !== Boolean(ai)) improvementPresenceTiles.push(i);
    }
  }
  if (!citiesChanged) {
    for (let i = 0; i < after.cities.length; i++) {
      const x = before.cities[i], y = after.cities[i];
      if (x.pos.q !== y.pos.q || x.pos.r !== y.pos.r) {
        cityPositionsChanged = true;
        citiesChanged = true;
        break;
      }
      if (x.id !== y.id || x.population !== y.population || x.owner !== y.owner || x.walls !== y.walls || x.is_capital !== y.is_capital
        || JSON.stringify(x.detail?.territory) !== JSON.stringify(y.detail?.territory)
        || JSON.stringify(x.detail?.yields.worked) !== JSON.stringify(y.detail?.yields.worked)) {
        citiesChanged = true;
      }
    }
  }
  const ownersChanged = ownerTiles.length > 0;
  const staticChanged = roadsChanged || improvementsChanged || citiesChanged;
  return {
    fogTiles,
    revealedTiles,
    ownersChanged,
    ownerTiles,
    roadsChanged,
    improvementsChanged,
    improvementPresenceTiles,
    citiesChanged,
    cityPositionsChanged,
    staticChanged,
  };
}

/** Decide the minimal subset of static 3D layers that must rebuild for an incremental view update. */
export function staticRebuildPlan(
  view: PlayerView,
  previous: World,
  next: World,
  delta: ViewDelta,
  changedTerrainCount: number,
): StaticRebuildPlan {
  if (changedTerrainCount > 0) {
    return { grid: true, borders: true, flora: true, roads: true, cities: true, improvements: true };
  }
  const revealed = delta.revealedTiles;
  const anyRevealed = revealed.length > 0;
  const cityAt = anyRevealed ? new Set(view.cities.map((c) => tileIndexOf(c.pos, next.w, next.h))) : null;

  const grid = anyRevealed;
  const borders = delta.ownersChanged || revealed.some((i) => next.owner[i] >= 0 || previous.owner[i] >= 0);
  const flora = anyRevealed || delta.cityPositionsChanged;
  const roads = delta.roadsChanged || delta.cityPositionsChanged
    || revealed.some((i) => (view.tiles[i]?.road ?? 0) > 0 || cityAt!.has(i));
  const improvements = delta.improvementsChanged
    || revealed.some((i) => Boolean(view.tiles[i]?.improvement));
  const cities = delta.citiesChanged
    || delta.improvementPresenceTiles.some((i) => tileNearAnyCity(i, view.cities, next.w))
    || delta.ownerTiles.some((i) => tileNearAnyCity(i, view.cities, next.w))
    || revealed.some((i) => cityAt!.has(i) || tileNearAnyCity(i, view.cities, next.w));

  return { grid, borders, flora, roads, cities, improvements };
}

export function anyStaticRebuild(plan: StaticRebuildPlan): boolean {
  return plan.grid || plan.borders || plan.flora || plan.roads || plan.cities || plan.improvements;
}
