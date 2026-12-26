// The live main-map camera, shared with the minimap (and anything else that needs to pan the map
// or show where it looks). MapCanvas owns the camera; it registers here and reports changes after
// each drawn frame, so listeners hear about pans and zooms without polling.
import { panned, type Camera, type Point, type Size } from './view';

/** What the main map shows: camera center and zoom (world px) and canvas size (CSS px). */
export interface MapViewport extends Camera, Size {}

interface Host {
  viewport(): MapViewport;
  /** Move the camera center to a world point (`smooth`: brief ease-out glide when motion is on; false snaps 1:1). */
  center(x: number, y: number, smooth?: boolean): void;
}

let host: Host | null = null;
const listeners = new Set<() => void>();
/** MapCanvas only. Returns the unregister function. */
export function registerMapCamera(h: Host): () => void {
  host = h;
  return () => {
    if (host !== h) return;
    host = null;
  };
}

/** MapCanvas only: the camera or canvas size changed this frame. */
export function notifyMapCamera(): void {
  for (const fn of listeners) fn();
}

export function mapViewport(): MapViewport | null {
  return host?.viewport() ?? null;
}

export function onMapCamera(fn: () => void): () => void {
  listeners.add(fn);
  return () => { listeners.delete(fn); };
}

/** Move the main map to a world point (world px). Set `smooth` for a short ease-out glide on click. */
export function centerOnWorld(x: number, y: number, smooth = false): void {
  host?.center(x, y, smooth);
}

/** Slide the main map so that what is at `from` on it comes to `to` (screen px). */
export function slideMap(from: Point, to: Point): void {
  const v = mapViewport();
  if (!v) return;
  const c = panned(v, v, from, to);
  centerOnWorld(c.x, c.y, true);
}
