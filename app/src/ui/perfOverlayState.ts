// Opt-in performance overlay toggle, kept separate from PerfOverlay.tsx so the Title screen
// and Settings dialog do not pull the 2D map renderer (map/render.ts) into the initial bundle.
import { create } from 'zustand';
import { localGet, localSet } from '../platform/storage';

const KEY = 'legatum.perf';

function initial(): boolean {
  try {
    if (new URLSearchParams(globalThis.location?.search ?? '').get('perf') === '1') return true;
  } catch {
    // Ignore malformed query strings.
  }
  return localGet(KEY) === '1';
}

export const usePerfOverlay = create<{ on: boolean; setOn(on: boolean): void }>((set) => ({
  on: initial(),
  setOn: (on) => {
    localSet(KEY, on ? '1' : '0');
    set({ on });
  },
}));
