// What the desktop negotiating table shows on the live map: who each city under discussion would belong to. The table
// sets it while it is open and draws those cities' labels itself. Everything here comes from the player's own view.
import { create } from 'zustand';
import type { CityId, CityView, PlayerId, PlayerView } from '../types';
import { distance, hexAt, tileIndex } from '../hex';

export type CityOwners = ReadonlyMap<CityId, PlayerId>;
export const useTreatyMap = create<{ owners: CityOwners | null }>(() => ({ owners: null }));

/** The tiles of a city: exact for your own, else its owner's land nearest to it. */
export function cityLand(view: PlayerView, city: CityView): Set<number> {
  const { width: W, height: H } = view;
  if (city.detail) return new Set(city.detail.territory.map((h) => tileIndex(h, W, H)).filter((i) => i >= 0));
  const siblings = view.cities.filter((c) => c.owner === city.owner && c.id !== city.id);
  const land = new Set<number>();
  view.tiles.forEach((t, i) => {
    if (t.owner !== city.owner) return;
    const at = hexAt(i, W), near = distance(city.pos, at);
    if (near <= 5 && siblings.every((c) => distance(c.pos, at) >= near)) land.add(i);
  });
  return land;
}

/** The view with each city, and its land, in the hands the treaty puts it in. A city that changes empire wears the
 *  occupied stripes, in the colour of the empire it belonged to; one that goes home loses them. */
export function settledView(view: PlayerView, owners: CityOwners): PlayerView {
  const moved = view.cities.filter((c) => owners.has(c.id) && owners.get(c.id) !== c.owner);
  if (!moved.length) return view;
  const tiles = [...view.tiles];
  for (const c of moved) for (const i of cityLand(view, c)) tiles[i] = { ...tiles[i]!, owner: owners.get(c.id)! };
  const cities = view.cities.map((c) => {
    if (!moved.includes(c)) return c;
    const legal = c.occupied_from ?? c.owner, owner = owners.get(c.id)!;
    return { ...c, owner, occupied_from: owner === legal ? undefined : legal };
  });
  return { ...view, tiles, cities };
}
