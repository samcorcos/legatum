// One world scale for every painted building on the map (worldScale.json): towns set it (cityScale.json), and
// improvements and world wonders are drawn so their houses, doors and people match the towns' instead of each
// painting filling its hex at whatever scale it was painted.
import data from './worldScale.json';

/** How much an improvement painting is shrunk from its hex-filling size so its buildings match the towns. */
export function improvementWorldScale(stem: string): number {
  return (data.improvements as Record<string, { drawScale: number }>)[stem]?.drawScale ?? 1;
}

/** How much a world wonder's painting is shrunk from the old 3-hex-radius box so its buildings match the towns. */
export function landmarkWorldScale(slug: string | null | undefined): number {
  const s = slug ? (data.landmarks as Record<string, { drawScale: number }>)[slug]?.drawScale : undefined;
  return Math.max(data.minimumPaintingSpan, s ?? data.defaultLandmarkScale);
}
