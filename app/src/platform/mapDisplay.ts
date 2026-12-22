import { localGet, localSet } from './storage';
import { create } from 'zustand';

const key = 'legatum.map-view.v1';
export const previewEnabled = import.meta.env.VITE_LEGATUM_MAP_PREVIEW === '1';
export const gpuSupported = typeof navigator !== 'undefined' && !!navigator.gpu;

function initialMode() {
  if (typeof window === 'undefined') return false;
  if (new URLSearchParams(window.location.search).get('map3d') === '1') return true;
  return previewEnabled && gpuSupported && localGet(key) === '3d';
}

export const useMapDisplay = create(() => ({ enabled: initialMode(), failed: false, desktop: false }));

export function chooseMap(enabled: boolean, failed = false, persist = true) {
  useMapDisplay.setState({enabled, failed});
  if (!persist || !previewEnabled) return;
  localSet(key, enabled ? '3d' : '2d');
}
