// The live main-map camera, shared with the minimap (and anything else that needs to pan the map
// or show where it looks). MapCanvas owns the camera; it registers here and reports changes after
// each drawn frame, so listeners hear about pans and zooms without polling.
/** What the main map shows: camera center and zoom (world px) and canvas size (CSS px). */
export interface MapViewport {
  x: number;
  y: number;
  zoom: number;
  w: number;
  h: number;
}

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
