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

/** `failed` is how 3D last failed: before its first picture ('start') or after it ('running'). */
export const useMapDisplay = create<{ enabled: boolean; failed?: 'start' | 'running'; desktop: boolean }>(
  () => ({ enabled: initialMode(), desktop: false }));

// Only the player's own choice is remembered. The internal event can exercise the surface without changing what is saved.
export function chooseMap(mode: '2d' | '3d', persist = true) {
  if (!previewEnabled) return;
  useMapDisplay.setState({ enabled: mode === '3d', failed: undefined });
  if (persist) localSet(key, mode);
}

/** Back to 2D until a view is chosen again or the page reloads. */
export function mapFailed(failed: 'start' | 'running') {
  useMapDisplay.setState({ enabled: false, failed });
}
