// The button beside the minimap that shows the whole known map, and goes back (issue 4798). MapCanvas moves the camera;
// this file only remembers what the button and the game's own camera moves need to know.
import { create } from 'zustand';
import type { Point, Size } from './view';

export interface Place extends Point { zoom: number }
interface WholeMap {
  /** The whole map is up as the button left it, so the next press goes back. */
  on: boolean;
  /** Where the player was. */
  home: Place | null;
  /** The zoom they were playing at, for when the game itself moves the view next. */
  zoom: number | null;
  /** From this zoom inward the player is close enough to play: halfway from the whole map to `zoom`. Any zoom, where little land is known and the whole map is as close. */
  near: number;
}
const CLOSE_IN: WholeMap = { on: false, home: null, zoom: null, near: 0 };
export const useWholeMap = create<WholeMap>()(() => CLOSE_IN);

/** A new map, or the view is close in again. */
export const forgetWholeMap = () => useWholeMap.setState(CLOSE_IN);

/** The game itself takes the view somewhere: the place left behind no longer counts. Its zoom does until `forgetWholeMap`, when the view is there. */
export const leaveWholeMap = () => { if (useWholeMap.getState().zoom !== null) useWholeMap.setState({ on: false, home: null }); };

/** The whole map comes up, at `fitted` zoom. A player who only looked round from there still goes back to the place they left first. */
export function wholeMapShown(from: Place, fitted: number): void {
  const s = useWholeMap.getState(), zoom = s.zoom ?? from.zoom;
  useWholeMap.setState({ on: true, home: s.home ?? from, zoom, near: fitted < zoom ? Math.sqrt(fitted * zoom) : 0 });
}

/** The player moved the map by hand, to this zoom. Once they are close enough to play there, that is their place. */
export function movedFromWholeMap(zoom: number, zoomed: boolean): void {
  const s = useWholeMap.getState();
  if (s.zoom === null) return;
  if (zoom < s.near) useWholeMap.setState({ on: false });
  else useWholeMap.setState(zoomed ? CLOSE_IN : { on: false, home: null });
}

export interface Area { left: number; top: number; right: number; bottom: number }

/** The part of the screen clear of `boxes` where something as wide and high as `shape` shows largest. All of it if none is clear. */
export function clearArea(size: Size, boxes: readonly Area[], shape: Size): Area {
  const all = { left: 0, top: 0, right: size.w, bottom: size.h };
  const inside = (v: number, most: number) => v >= 0 && v <= most;
  const lefts = [0, ...boxes.map((b) => b.right)].filter((v) => inside(v, size.w)), rights = [size.w, ...boxes.map((b) => b.left)].filter((v) => inside(v, size.w));
  const tops = [0, ...boxes.map((b) => b.bottom)].filter((v) => inside(v, size.h)), bottoms = [size.h, ...boxes.map((b) => b.top)].filter((v) => inside(v, size.h));
  let best = all, most = 0;
  for (const left of lefts) for (const right of rights) for (const top of tops) for (const bottom of bottoms) {
    const scale = Math.min((right - left) / shape.w, (bottom - top) / shape.h);
    if (scale <= most || boxes.some((b) => b.left < right && b.right > left && b.top < bottom && b.bottom > top)) continue;
    best = { left, top, right, bottom };
    most = scale;
  }
  return best;
}
