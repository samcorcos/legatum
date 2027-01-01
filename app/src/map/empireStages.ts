// How the 3D map turns into the Empire map (`empire.ts`), stage by stage. Everything here is worked out from one share, 0 to 1,
// and that from the zoom alone.
import type { Stance } from './view';

/** The zoom at which the 3D map begins to change, for a map that is complete at the zoom `far`. That one fits the land to the window, so the
 *  beginning goes with it: in a small window the player plays from farther off. Closer than the first number it never begins. */
export const nearZoom = (far: number) => Math.min(0.7, far * 1.6);
/** The part of the way from `from` to `to`, starting and ending softly. */
export function stage(e: number, from: number, to: number): number {
  const k = Math.max(0, Math.min(1, (e - from) / (to - from)));
  return k * k * (3 - 2 * k);
}

/** How far the map has gone over at this zoom: 0 the 3D map, 1 the Empire map. By the logarithm, as zooming feels. */
export function shareAt(zoom: number, far: number): number {
  return Math.max(0, Math.min(1, Math.log(nearZoom(far) / zoom) / Math.log(nearZoom(far) / far)));
}

/** The stages, each a part of the one share. They overlap, so that something is always under way and never everything. */
export const STAGES = {
  rise: [0, 0.72],
  /** The page's own marks of the 3D map: signs, yields, names of wonders. */
  marks: [0.02, 0.16],
  units: [0.08, 0.5],
  cities: [0.1, 0.5],
  sunk: [0.16, 0.6],
  flat: [0.12, 0.68],
  paper: [0.32, 0.86],
  names: [0.55, 0.9],
  panel: [0.78, 1],
} as const satisfies Record<string, readonly [number, number]>;
export const at = (e: number, name: keyof typeof STAGES) => stage(e, STAGES[name][0], STAGES[name][1]);

/** How the table stands at this share for a player who keeps it at `base`: it rises until it looks straight down, and keeps its heading. */
export function risen(base: Stance, e: number): Stance {
  return e <= 0 ? base : { lean: base.lean + (90 - base.lean) * at(e, 'rise'), turn: base.turn };
}

/** What the renderer is told, in the order of its `set_empire`. */
export const boardStages = (e: number): [flat: number, sunk: number, paper: number, units: number] => [at(e, 'flat'), at(e, 'sunk'), at(e, 'paper'), at(e, 'units')];

