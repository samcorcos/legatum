import { localGet, localSet } from './storage';
import { create } from 'zustand';

const key = 'legatum.map-view.v1';
const qualityKey = 'legatum.map-quality.v1';
const squadsKey = 'legatum.map-squads.v1';
export type MapQuality = 'high' | 'low';
export const previewEnabled = import.meta.env.VITE_LEGATUM_MAP_PREVIEW === '1';
export const gpuSupported = previewEnabled && typeof navigator !== 'undefined' && !!navigator.gpu;

/** 3D wherever the build and the browser have it, unless the player chose 2D. */
function initialMode() {
  if (!previewEnabled || typeof window === 'undefined') return false;
  if (new URLSearchParams(window.location.search).get('map3d') === '1') return true;
  return gpuSupported && localGet(key) !== '2d';
}

/**
 * `failed` is how 3D last failed: before its first picture ('start') or after it ('running').
 * `untold` is the same until the map has said so (map/MapStopped.tsx).
 * `solid` while the 3D map is the one on the screen, which sets the pace of a turn (map/combatFx.ts, `SOLID_PACE`).
 * `starting` from the choice of 3D until its first whole picture is on the screen.
 * `slow` while that start takes long because the browser has yet to get the map's shaders ready.
 */
export const useMapDisplay = create<{
  enabled: boolean;
  quality: MapQuality;
  unitSquads: boolean;
  failed?: 'start' | 'running';
  untold?: 'start' | 'running';
  starting: boolean;
  slow?: boolean;
  solid?: boolean;
}>(() => ({
  enabled: initialMode(),
  starting: false,
  quality: gpuSupported && localGet(qualityKey) === 'low' ? 'low' : 'high',
  unitSquads: gpuSupported && localGet(squadsKey) === 'on',
}));

export function chooseQuality(quality: MapQuality) {
  if (!gpuSupported) return;
  useMapDisplay.setState({ quality });
  localSet(qualityKey, quality);
}

export function chooseUnitSquads(unitSquads: boolean) {
  if (!gpuSupported) return;
  useMapDisplay.setState({ unitSquads });
  localSet(squadsKey, unitSquads ? 'on' : 'off');
}

// Only the player's own choice is remembered. The internal event can exercise the surface without changing what is saved.
export function chooseMap(mode: '2d' | '3d', persist = true) {
  if (!previewEnabled) return;
  useMapDisplay.setState({ enabled: mode === '3d', failed: undefined, untold: undefined });
  if (persist) localSet(key, mode);
}

/** Back to 2D until a view is chosen again or the page reloads. */
export function mapFailed(failed: 'start' | 'running') {
  useMapDisplay.setState({ enabled: false, failed, untold: failed });
}
