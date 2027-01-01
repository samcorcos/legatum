// The Empire map: the 3D map, zoomed out far enough, turns into a flat map of empires.
// One number drives all of it, how far the zoom has gone from `nearZoom` to `farZoom`, so that it follows the
// player's fingers, stops where they stop and looks the same both ways. Every stage is a part of that number, and all are here.
import { create } from 'zustand';
import { FIT_MIN_ZOOM } from './gestures';
import { centerX, centerY, HEX_SIZE } from './grid';
import { empireOpen } from '../empireUnlock';
import type { PlayerView } from '../types';
import { nearZoom, shareAt, stage } from './empireStages';
import type { Point, Size } from './view';

/** Whether zooming out turns the 3D map into the Empire map: the one rule for when the view is open (`empireUnlock.ts`). */
export function empireZoomOn(): boolean {
  return empireOpen();
}

/** How wide the side panel is, in px, and with every column of the Cities table. */
export const PANEL_W = 352, WIDE_W = 560;
let panelW = PANEL_W, refit: ((change: () => void) => void) | null = null;
export const panelWidth = () => panelW;
/** The map that fits its land beside the panel. */
export function onRefit(fn: typeof refit) { refit = fn; }
/** Makes the panel `w` wide, and the Empire map at rest stands in the middle of what is left open. */
export function setPanelWidth(w: number) {
  const change = () => { panelW = w; };
  if (refit) refit(change); else change();
}
/** Room at the top for the resource bar, and round the land. */
const TOP = 72, ROOM = 28;

const edges = new WeakMap<PlayerView, Point[]>();
/** Along the screen and down it, as a map turned by `turn` degrees shows a place, and back. */
export function turned({ x, y }: Point, turn: number): Point {
  const a = turn * Math.PI / 180, cos = Math.cos(a), sin = Math.sin(a);
  return { x: x * cos + y * sin, y: y * cos - x * sin };
}
/** The land the player knows, as a map turned so shows it: its middle in world px, and how wide and high it lies on the screen. */
export function knownLand(view: PlayerView, turn = 0) {
  let ends = edges.get(view);
  if (!ends) {
    // The first and last known hex of every row reach as far as all of them do.
    ends = [];
    for (let r = 0; r < view.height; r++) {
      const row = view.tiles.slice(r * view.width, (r + 1) * view.width), known = (t: PlayerView['tiles'][number]) => t.explored || !!view.finished;
      const first = row.findIndex(known);
      if (first >= 0) for (const c of new Set([first, row.findLastIndex(known)])) ends.push({ x: centerX(r * view.width + c, view.width), y: centerY(r * view.width + c, view.width) });
    }
    if (!ends.length) ends.push({ x: 0, y: 0 });
    edges.set(view, ends);
  }
  const at = ends.map((p) => turned(p, turn)), xs = at.map((p) => p.x), ys = at.map((p) => p.y);
  const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  return { ...turned({ x: (left + right) / 2, y: (top + bottom) / 2 }, -turn), w: right - left + 2 * HEX_SIZE, h: bottom - top + 2 * HEX_SIZE };
}
/** The middle of the map that the side panel and the resource bar leave open. */
export const openMiddle = ({ w, h }: Size) => ({ x: (w - panelW) / 2, y: (h + TOP) / 2 });
/** The zoom at which the change is complete: all known land fits beside the panel. Never closer than its marks need to be small, and never past the smallest zoom of the map. */
export function farZoom(view: PlayerView, { w, h }: Size, turn = 0): number {
  const land = knownLand(view, turn);
  return Math.max(FIT_MIN_ZOOM, Math.min(0.45, (w - panelW - 2 * ROOM) / land.w, (h - TOP - 2 * ROOM) / land.h));
}

/** The zoom `far` at which the change is complete in use, which is not always the one that fits the land (`want`). */
export interface Range { far: number; want: number; /** It may not be closer than this. */ cap: number; /** `want` changed on the way between the two maps. */ held?: boolean; /** The land outgrew the Empire map, which goes on out to show it all. */ grown?: boolean }
/** The range while the view is locked. When it opens, a player who is zoomed out stays on the 3D map: only their own zoom takes them over. */
export const SHUT: Range = { far: 1e-9, want: 0, cap: Infinity };
/**
 * The range once the land is to fit at `want`, with the map at `zoom`. A turned map, another window or newly found land fits at another
 * zoom, but none of them is a zoom by the player: a 3D map stays one, and a map on its way goes on as it began.
 */
export function rangeFor(was: Range | null, want: number, zoom: number): Range {
  if (!was) return { far: want, want, cap: Infinity };
  const e = shareAt(zoom, was.far);
  if (e > 0 && e < 1) return want === was.want || was.held ? was : { ...was, held: true };
  if (e === 0) {
    const clear = zoom >= nearZoom(want);
    if (want === was.want && !was.held && !(clear && was.cap < Infinity)) return was;
    // A hair farther off, so that rounding never puts the map inside it.
    const cap = clear ? Infinity : zoom / 1.6 * (1 - 1e-9);
    return { far: Math.min(want, cap), want, cap };
  }
  if (want === was.want && !was.held) return was.grown ? { ...was, grown: false } : was;
  const cap = was.held ? was.far : was.cap, far = Math.min(want, cap);
  return { far, want, cap, grown: far < was.far };
}

/** `p`, where a zoom would take the view with the ground held under the pointer, brought evenly to where the known land stands in
 *  the middle of the open map. All of the way out from the share `began` takes part in it, so that no frame moves far. From the zoom
 *  alone, so the way back is the same. */
export function kept(p: Point, home: Point, view: PlayerView, { w, h }: Size, e: number, began: number, far: number, turn = 0): Point {
  if (e <= began) return p;
  const land = knownLand(view, turn), left = 1 - stage(e, began, 1);
  // Land too large for the open map may stand off its middle, as long as it fills it.
  const x = Math.max(0, land.w - (w - panelW) / far) / 2, y = Math.max(0, land.h - (h - TOP) / far) / 2;
  const ease = (off: number, room: number) => { const end = Math.max(-room, Math.min(room, off)); return end + (off - end) * left; };
  const off = turned({ x: p.x - home.x, y: p.y - home.y }, turn), to = turned({ x: ease(off.x, x), y: ease(off.y, y) }, -turn);
  return { x: home.x + to.x, y: home.y + to.y };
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
