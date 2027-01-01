import { useEffect } from 'react';
import { useMapDisplay } from '../platform/mapDisplay';

/** The title's painting takes 2.4 s to arrive (`title-art-in` in styles.css). */
const ARRIVED_MS = 3000;

/**
 * While the title offers a saved game: get the 3D map's shaders ready, so that Continue finds them done (#5058). It waits until the
 * title has arrived and the page is idle. Leaving before then calls it off; once it has begun, the map takes the work over.
 */
export function useMapWarmUp(wanted: boolean): void {
  useEffect(() => {
    if (!wanted || import.meta.env.VITE_LEGATUM_MAP_PREVIEW !== '1' || !useMapDisplay.getState().enabled) return;
    const ctrl = new AbortController();
    const begin = () => {
      if (ctrl.signal.aborted) return;
      void import('../map/mapSurface').then((m) => m.warmMapSurface(ctrl.signal)).catch(() => {});
    };
    const timer = setTimeout(() => {
      if ('requestIdleCallback' in window) window.requestIdleCallback(begin);
      else begin();
    }, ARRIVED_MS);
    return () => {
      clearTimeout(timer);
      ctrl.abort();
    };
  }, [wanted]);
}
