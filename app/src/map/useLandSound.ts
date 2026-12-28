// The land or sea under the middle of the view has a quiet sound of its own (birds, wind, waves); unexplored map is
// silent. It reads the map's registered camera (map/camera.ts).
import { useEffect } from 'react';
import { useGame } from '../store';
import { mapViewport } from './camera';
import { HEX_SIZE } from './render';
import { pixelToHex, tileIndex } from '../hex';
import { ambienceFor, setAmbience, type Ambience } from '../feel/sound';

/**
 * It is the most common answer over the middle tile and its neighbours, and after the first it changes only when two
 * readings in a row agree, so one hill in a meadow or a pan along a coast does not flip it back and forth.
 */
export function useLandSound(): void {
  const client = useGame((s) => s.client);
  const seat = useGame((s) => s.seat);
  useEffect(() => () => setAmbience(null), []);
  useEffect(() => {
    let seen: Ambience | null | undefined;
    const listen = () => {
      const state = useGame.getState();
      const v = state.views?.[state.seat];
      const vp = mapViewport();
      if (!vp) return;
      const mid = pixelToHex(vp.x, vp.y, HEX_SIZE);
      const counts = new Map<Ambience | null, number>();
      for (const [dq, dr] of [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1], [1, -1], [-1, 1]]) {
        const tile = v?.tiles[tileIndex({ q: mid.q + dq, r: mid.r + dr }, v.width, v.height)];
        const a = tile?.explored ? ambienceFor(tile.terrain) : null;
        counts.set(a, (counts.get(a) ?? 0) + 1);
      }
      const now = [...counts].sort((x, y) => y[1] - x[1])[0][0];
      // The first reading counts at once, so a new map or seat does not start silent or lag behind hysteresis.
      if (seen === undefined || now === seen) setAmbience(now);
      seen = now;
    };
    listen();
    const id = setInterval(listen, 1500);
    return () => { clearInterval(id); };
  }, [client, seat]);
}
