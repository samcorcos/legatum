import { useEffect } from 'react';
import { useMapDisplay } from '../platform/mapDisplay';
import { useGame } from '../store';

/** The title's painting takes 2.4 s to arrive (`title-art-in` in styles.css). */
const ARRIVED_MS = 3000;

/** Whether this browser draws the 3D map and does not ask pages to save data. */
function wants3d(): boolean {
  return useMapDisplay.getState().enabled && !(navigator as { connection?: { saveData?: boolean } }).connection?.saveData;
}

/**
 * While the title offers a saved game: get the 3D map's shaders ready, so that Continue finds them done (#5058). It waits until the
 * title has arrived and the page is idle. Once begun, a game that opens takes the work over, unless it opens on its film. Any other way
 * off the title calls it off: the setup screens begin it again once that film has loaded.
 */
export function useMapWarmUp(wanted: boolean): void {
  useEffect(() => {
    // Checked here, beside the import, so that a build without the 3D map leaves its files out.
    if (import.meta.env.VITE_LEGATUM_MAP_PREVIEW !== '1' || !wanted) return;
    const ctrl = new AbortController();
    let begun = false;
    const begin = () => {
      if (ctrl.signal.aborted || !wants3d()) return;
      begun = true;
      void import('../map/mapSurface').then((m) => m.warmMapSurface(ctrl.signal)).catch(() => {});
    };
    const timer = setTimeout(() => {
      if ('requestIdleCallback' in window) window.requestIdleCallback(begin);
      else begin();
    }, ARRIVED_MS);
    return () => {
      clearTimeout(timer);
      const { views, introSeats } = useGame.getState();
      if (!begun || !views || introSeats.length) ctrl.abort();
    };
  }, [wanted]);
}
