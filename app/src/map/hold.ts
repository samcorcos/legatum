/** A mark's place on its tile, and the hex radius on the screen it was chosen at. */
export interface Held { at: unknown; r: number }
/** Gives a tile's mark its place: `choose`s one, or keeps the one it had, `scaled` to the hexes' size now. */
export type Hold = <T>(tile: number, r: number, choose: () => T, scaled?: (at: T, by: number) => T) => T;
export const afresh: Hold = (_tile, _r, choose) => choose();
/** While the view moves, a mark that has a place keeps it, whatever comes over it; at rest each chooses again. */
export const holding = (places: Map<string, Held>, mark: string, moves: boolean): Hold => (tile, r, choose, scaled) => {
  const key = `${mark}${tile}`, had = moves ? places.get(key) as { at: ReturnType<typeof choose>; r: number } | undefined : undefined;
  if (had) return scaled && had.r !== r ? scaled(had.at, r / had.r) : had.at;
  const at = choose();
  places.set(key, { at, r });
  return at;
};
