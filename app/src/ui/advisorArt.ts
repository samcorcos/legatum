// Each people's painted advisor (#4350): speaking and pointing, and the face alone for small places.
const files = import.meta.glob<string>('../assets/art/advisors/*.webp', { eager: true, query: '?url', import: 'default' });
const file = (name: string) => files[`../assets/art/advisors/${name}.webp`];

export type Pose = 'speak' | 'point';
export const POSES: readonly Pose[] = ['speak', 'point'];
/** Drawn from 116 to 300 px wide: the browser picks by the size drawn and the screen's density. */
export function advisorArt(faction: string, pose: Pose): { src: string; srcSet: string } | null {
  const name = `${faction.toLowerCase()}-${pose}`, small = file(`${name}-320`), large = file(`${name}-640`);
  return small && large ? { src: large, srcSet: `${small} 320w, ${large} 640w` } : null;
}
export const advisorFace = (faction: string): string | null => file(`${faction.toLowerCase()}-face`) ?? null;
/** What his first words and his first gesture need, so neither trickles in. */
export const advisorArtUrls = (faction: string): string[] =>
  [advisorFace(faction), ...POSES.map((pose) => advisorArt(faction, pose)?.src)].filter((url): url is string => !!url);
