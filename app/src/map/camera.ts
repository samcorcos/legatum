// The live main-map camera, shared with the minimap (and anything else that needs to pan the map
// or show where it looks). MapCanvas owns the camera; it registers here and reports changes after
// each drawn frame, so listeners hear about pans and zooms without polling.
import { panned, type Camera, type Point, type Size } from './view';

/** What the main map shows: camera center and zoom (world px) and canvas size (CSS px). */
export interface MapViewport extends Camera, Size {}

export type GlideSource = 'focus' | 'center' | 'queue' | 'reveal' | 'celebration' | 'touch';

/**
 * Exclusive owner of MapCanvas camera motion. Entering any driver cancels the previous driver's
 * animation frame, keyboard loop, or pending selection-reveal timer so two writers never fight.
 */
export type CameraDriver =
  | { kind: 'idle' }
  | { kind: 'glide'; source: GlideSource; raf: number; token: number }
  | { kind: 'zoom'; raf: number; from: Camera; target: Camera; started: number; token: number }
  | { kind: 'keyboard'; raf: number; stop: () => void; token: number }
  | { kind: 'pointer'; stop: () => void; token: number };

export interface CameraDriverController {
  readonly state: CameraDriver;
  /** Monotonic counter advanced on every explicit navigation (driver entry or snap/cancel). */
  readonly generation: number;
  /** True while `token` is still the active camera driver. */
  is(token: number): boolean;
  /** Active smooth-zoom target, or null when no zoom animation owns the camera. */
  zoomTarget(): Camera | null;
  /** Whether a glide, a zoom or a held key moves the view, or did and its last step is not on the screen yet. */
  readonly moving: boolean;
  /** The map has drawn the camera as it is. */
  shown(): void;
  /** Cancel any active driver AND any pending selection-reveal timer, returning to `idle`. */
  cancel(): void;
  /** Cancel only if `token` is still the active driver (safe for effect cleanups and interruptions). */
  cancelIf(token: number): void;
  /** Release ownership on normal completion of `token` (without running interruption `stop`). */
  complete(token: number): void;
  /** Cancel only the pending selection-reveal timer, leaving any active driver untouched. */
  cancelRevealTimer(): void;
  /** Start an animated glide (cancels prior driver and any pending selection-reveal timer). */
  enterGlide(
    source: GlideSource,
    run: (token: number, setRaf: (raf: number) => void, done: () => void) => void,
    blockRevealMs?: number,
  ): number;
  /** Start a smooth wheel zoom (cancels prior driver and any pending selection-reveal timer). */
  enterZoom(
    from: Camera,
    target: Camera,
    started: number,
    run: (token: number, setRaf: (raf: number) => void, done: () => void) => void,
  ): number;
  /** Start keyboard panning (cancels prior driver and any pending selection-reveal timer). */
  enterKeyboard(
    stop: () => void,
    run: (token: number, setRaf: (raf: number) => void, done: () => void) => void,
  ): number;
  /** Claim camera ownership for an active pointer gesture (cancels prior driver and pending reveal). */
  enterPointer(stop?: () => void): number;
  /**
   * Schedule a deferred selection-reveal callback without cancelling a concurrent focus glide in the
   * same render. Any later explicit camera driver or `cancel()` clears the timer automatically.
   */
  scheduleReveal(delayMs: number, fn: () => void): () => void;
}

/** `interrupted` runs when something else takes over from a view that is `moving`, before that starts. */
export function createCameraDriver(interrupted: () => void = () => {}): CameraDriverController {
  let current: CameraDriver = { kind: 'idle' };
  let nextToken = 1;
  let navGeneration = 0;
  let revealTimer: ReturnType<typeof setTimeout> | null = null;
  let revealToken = 0;
  let movingUntil = 0;
  // A movement has ended, and no frame has shown where.
  let landing = false;
  const moves = () => current.kind === 'glide' || current.kind === 'zoom' || current.kind === 'keyboard';

  const cancelRevealTimer = () => {
    revealToken++;
    if (revealTimer !== null) {
      clearTimeout(revealTimer);
      revealTimer = null;
    }
  };

  const stopCurrent = () => {
    const prev = current, moving = moves() || landing;
    current = { kind: 'idle' };
    landing = false;
    if (prev.kind === 'glide' || prev.kind === 'zoom') {
      if (prev.raf) cancelAnimationFrame(prev.raf);
    } else if (prev.kind === 'keyboard') {
      if (prev.raf) cancelAnimationFrame(prev.raf);
      prev.stop();
    } else if (prev.kind === 'pointer') {
      prev.stop();
    }
    if (moving) interrupted();
  };

  const setRaf = (token: number, raf: number) => {
    if ((current.kind === 'glide' || current.kind === 'zoom' || current.kind === 'keyboard') && current.token === token) {
      current.raf = raf;
    }
  };

  const finish = (token: number) => {
    if (current.kind === 'idle' || current.token !== token) return;
    landing = moves();
    current = { kind: 'idle' };
  };

  return {
    get state() { return current; },
    get moving() { return moves() || landing; },
    shown: () => { landing = false; },
    get generation() { return navGeneration; },
    is: (token) => current.kind !== 'idle' && current.token === token,
    zoomTarget: () => (current.kind === 'zoom' ? current.target : null),
    cancel: () => {
      navGeneration++;
      cancelRevealTimer();
      stopCurrent();
    },
    cancelIf: (token) => {
      if (current.kind !== 'idle' && current.token === token) stopCurrent();
    },
    complete: finish,
    cancelRevealTimer,
    enterGlide: (source, run, blockRevealMs = 0) => {
      navGeneration++;
      cancelRevealTimer();
      stopCurrent();
      const token = nextToken++;
      current = { kind: 'glide', source, raf: 0, token };
      if (blockRevealMs > 0) movingUntil = Math.max(movingUntil, performance.now() + blockRevealMs);
      run(token, (raf) => setRaf(token, raf), () => finish(token));
      return token;
    },
    enterZoom: (from, target, started, run) => {
      navGeneration++;
      cancelRevealTimer();
      stopCurrent();
      const token = nextToken++;
      current = { kind: 'zoom', raf: 0, from, target, started, token };
      run(token, (raf) => setRaf(token, raf), () => finish(token));
      return token;
    },
    enterKeyboard: (stop, run) => {
      navGeneration++;
      cancelRevealTimer();
      stopCurrent();
      const token = nextToken++;
      current = { kind: 'keyboard', raf: 0, stop, token };
      run(token, (raf) => setRaf(token, raf), () => finish(token));
      return token;
    },
    enterPointer: (stop = () => {}) => {
      navGeneration++;
      cancelRevealTimer();
      stopCurrent();
      const token = nextToken++;
      current = { kind: 'pointer', stop, token };
      return token;
    },
    scheduleReveal: (delayMs, fn) => {
      cancelRevealTimer();
      const myToken = revealToken;
      revealTimer = setTimeout(() => {
        if (revealToken !== myToken) return;
        revealTimer = null;
        if (current.kind !== 'idle' || performance.now() < movingUntil) return;
        fn();
      }, delayMs);
      return () => {
        if (revealToken === myToken) cancelRevealTimer();
      };
    },
  };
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

/** Slide the main map so that what is at `from` on it comes to `to` (screen px). */
export function slideMap(from: Point, to: Point): void {
  const v = mapViewport();
  if (!v) return;
  const c = panned(v, v, from, to);
  centerOnWorld(c.x, c.y, true);
}
