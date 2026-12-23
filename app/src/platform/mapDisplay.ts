import { localGet, localSet } from './storage';
import { create } from 'zustand';

const key = 'legatum.map-view.v1';
export const previewEnabled = import.meta.env.VITE_LEGATUM_MAP_PREVIEW === '1';
export const gpuSupported = previewEnabled && typeof navigator !== 'undefined' && !!navigator.gpu;

function initialMode() {
  if (!previewEnabled || typeof window === 'undefined') return false;
  if (new URLSearchParams(window.location.search).get('map3d') === '1') return true;
  return gpuSupported && localGet(key) === '3d';
}

export const useMapDisplay = create(() => ({ enabled: initialMode(), failed: false, desktop: false }));

// The internal event can exercise the surface without changing the player's choice.
export function chooseMap(mode: '2d' | '3d' | 'failed', persist = true) {
  if (!previewEnabled) return;
  useMapDisplay.setState({ enabled: mode === '3d', failed: mode === 'failed' });
  if (persist) localSet(key, mode === '3d' ? '3d' : '2d');
}
