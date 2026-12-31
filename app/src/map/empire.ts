// The Empire map (an experiment, off unless the page is opened with `?empirezoom=1`): the 3D map, zoomed out far enough, turns
// into a flat map of empires. One number drives all of it, how far the zoom has gone from `nearZoom` to `farZoom`, so that it follows the
// player's fingers, stops where they stop and looks the same both ways. Every stage is a part of that number, and all are here.
import { create } from 'zustand';
import { FIT_MIN_ZOOM } from './gestures';
import { knownBounds } from './knownBounds';
import type { PlayerView } from '../types';
import { stage } from './empireStages';
import type { Point, Size } from './view';

let asked: boolean | undefined;
/** Whether this page was opened with the experiment on. Read once. */
export function empireZoomOn(): boolean {
  return asked ??= typeof window !== 'undefined' && new URLSearchParams(window.location.search).get('empirezoom') === '1';
}

/** How wide the side panel is, in px. */
export const PANEL_W = 352;
/** Room at the top for the resource bar, and round the land. */
const TOP = 72, ROOM = 28;

const middles = new WeakMap<PlayerView, { x: number; y: number; w: number; h: number }>();
/** The land the player knows: its middle and its size, in world px. */
export function knownLand(view: PlayerView) {
  let land = middles.get(view);
  if (!land) {
    const b = knownBounds(view, false), pad = 13 * 36;
    middles.set(view, land = { x: (b.minX + b.maxX) / 2, y: (b.minY + b.maxY) / 2, w: b.maxX - b.minX - 2 * pad, h: b.maxY - b.minY - 2 * pad });
  }
  return land;
}
/** The middle of the map that the side panel and the resource bar leave open. */
export const openMiddle = ({ w, h }: Size) => ({ x: (w - PANEL_W) / 2, y: (h + TOP) / 2 });
/** The zoom at which the change is complete: all known land fits beside the panel. Never closer than its marks need to be small, and never past the smallest zoom of the map. */
export function farZoom(view: PlayerView, { w, h }: Size): number {
  const land = knownLand(view);
  return Math.max(FIT_MIN_ZOOM, Math.min(0.45, (w - PANEL_W - 2 * ROOM) / land.w, (h - TOP - 2 * ROOM) / land.h));
}

/** Where a zoom began: its share, and how far from the Empire map's own place the view stood, across and down, in world px. */
export interface Began { e: number; x: number; y: number }
/** `p`, or the nearest place to it from which the way out ends with the known land in the middle of the open map. It comes in
 *  evenly from where the zoom began. */
export function kept(p: Point, home: Point, view: PlayerView, { w, h }: Size, e: number, from: Began): Point {
  if (e <= from.e) return p;
  const land = knownLand(view), far = farZoom(view, { w, h }), left = 1 - stage(e, from.e, 1);
  // It ends in the middle of the open map, but for land too large for it.
  const x = Math.max(0, land.w - (w - PANEL_W) / far) / 2, y = Math.max(0, land.h - (h - TOP) / far) / 2;
  const hold = (at: number, middle: number, end: number, began: number) => {
    const most = end + Math.max(0, began - end) * left;
    return Math.max(middle - most, Math.min(middle + most, at));
  };
  return { x: hold(p.x, home.x, x, from.x), y: hold(p.y, home.y, y, from.y) };
}

export { nearZoom, risen, shareAt, stage, STAGES } from './empireStages';

/** Which of the two maps the player is nearer to, for the buttons. `ready`: the 3D map is up. `under`: it has begun to change, or the zoom is on its way: no card on the tile under the pointer. */
export const useEmpire = create<{ ready: boolean; empire: boolean; under: boolean }>(() => ({ ready: false, empire: false, under: false }));
let go: ((empire: boolean) => void) | null = null;
export const goTo = (empire: boolean) => go?.(empire);
export function onGo(fn: typeof go) { go = fn; }

const listeners = new Set<(e: number) => void>();
let now = 0;
/** Follows the share of the frame on the screen, without a render of the page's parts in between. */
export function followShare(fn: (e: number) => void): () => void {
  listeners.add(fn);
  fn(now);
  return () => { listeners.delete(fn); };
}
/** Every frame, drawn or not: whether the zoom is on its way. The card comes back once it is not, and the pointer has `moved` over the map. */
export function zoomOnItsWay(zooming: boolean, moved: boolean) {
  const under = zooming || now > 0.01 || useEmpire.getState().under && !moved;
  if (useEmpire.getState().under !== under) useEmpire.setState({ under });
}
export function shareShown(e: number) {
  if (e === now) return;
  now = e;
  for (const fn of listeners) fn(e);
  const empire = e >= 0.5;
  if (useEmpire.getState().empire !== empire) useEmpire.setState({ empire });
}
