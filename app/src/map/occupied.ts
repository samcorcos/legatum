// Limited wars (Beta): the land of cities held by an army that does not own them, for the map's stripes.
import type { CityView, PlayerId, PlayerView } from '../types';
import { distance, hexAt, tileIndex } from '../hex';

/** Each occupied city's tiles with its legal owner: exact for your own city, else the holder's land nearest to it. */
export function occupiedLand(view: PlayerView, W: number, H: number): { legal: PlayerId; tiles: Set<number> }[] {
  const occupied = view.cities.filter((c) => c.occupied_from != null);
  if (!occupied.length) return [];
  const land = new Map<number, Set<number>>(occupied.map((c) => [c.id, new Set(c.detail?.territory.map((h) => tileIndex(h, W, H)).filter((i) => i >= 0) ?? [])]));
  const holders = new Map<PlayerId, CityView[]>();
  for (const c of occupied) if (!c.detail) holders.set(c.owner, view.cities.filter((x) => x.owner === c.owner));
  view.tiles.forEach((t, i) => {
    const cities = t.owner == null ? undefined : holders.get(t.owner);
    if (!cities) return;
    const at = hexAt(i, W);
    let best: CityView | null = null, near = Infinity;
    for (const c of cities) {
      const n = distance(c.pos, at);
      if (n < near) { best = c; near = n; }
    }
    if (best && near <= 5) land.get(best.id)?.add(i);
  });
  return occupied.map((c) => ({ legal: c.occupied_from!, tiles: land.get(c.id)! })).filter((o) => o.tiles.size > 0);
}
