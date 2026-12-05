// Opt-in performance overlay toggle, kept separate from PerfOverlay.tsx so the Title screen
// and Settings dialog do not pull the 2D map renderer (map/render.ts) into the initial bundle.
import { create } from 'zustand';
import { localSet } from '../platform/storage';

const KEY = 'legatum.perf';

/**
 * Only `?perf=1` in the address turns the readout on. The Settings toggle that once stored it is gone, so a
 * stored `legatum.perf=1` is cleared rather than read: nothing in the game could switch it off again.
 */
export function initial(): boolean {
  localSet(KEY, '0');
  try {
    return new URLSearchParams(globalThis.location?.search ?? '').get('perf') === '1';
  } catch {
    // Ignore malformed query strings.
    return false;
  }
}

export const usePerfOverlay = create<{ on: boolean; setOn(on: boolean): void }>((set) => ({
  on: initial(),
  setOn: (on) => {
    localSet(KEY, on ? '1' : '0');
    set({ on });
  },
}));
