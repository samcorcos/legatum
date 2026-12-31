// The Empire map (an experiment, off unless the page is opened with `?empirezoom=1`): the 3D map, zoomed out far enough, turns
// into a flat map of empires. One number drives all of it, how far the zoom has gone from `NEAR` to `far`, so that it follows the
// player's fingers, stops where they stop and looks the same both ways. Every stage is a part of that number, and all are here.
import { create } from 'zustand';
import { knownBounds } from './knownBounds';
import type { PlayerView } from '../types';
import type { Size } from './view';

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
/** The zoom at which the change is complete: all known land fits beside the panel. A very large map stops where its marks still read. */
export function farZoom(view: PlayerView, { w, h }: Size): number {
  const land = knownLand(view);
  return Math.max(0.25, Math.min(0.41, (w - PANEL_W - 2 * ROOM) / land.w, (h - TOP - 2 * ROOM) / land.h));
}

export { NEAR, risen, shareAt, stage, STAGES } from './empireStages';

/** Which of the two maps the player is nearer to, for the buttons. `ready`: the 3D map is up. */
export const useEmpire = create<{ ready: boolean; empire: boolean }>(() => ({ ready: false, empire: false }));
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
export function shareShown(e: number) {
  if (e === now) return;
  now = e;
  for (const fn of listeners) fn(e);
  const empire = e >= 0.5;
  if (useEmpire.getState().empire !== empire) useEmpire.setState({ empire });
}
