import { describe, expect, it } from 'vitest';
import { reachTiles } from './reach';
import { distance, fromOffset, tileIndex } from '../hex';
import type { PlayerView, Terrain, TileView } from '../types';

function view(w: number, h: number, fill: Terrain): PlayerView {
  const tiles: TileView[] = Array.from({ length: w * h }, () => ({ explored: true, visible: true, terrain: fill, ruin: false, owner: null }));
  return { width: w, height: h, tiles } as unknown as PlayerView;
}

describe('planning reach', () => {
  it('uses full movement even when the unit spent it all last turn', () => {
    const v = view(9, 9, 'Grassland');
    const pos = fromOffset(4, 4);
    // moves_left 0 is what the view reports after a unit spent both moves last turn.
    const reach = reachTiles(v, { pos, kind: 'Spearman', max_moves: 2, moves_left: 0 } as never);
    expect(reach.size).toBe(18); // every hex within 2 on open ground
    for (const i of reach) {
      const hx = fromOffset(i % 9, Math.floor(i / 9));
      expect(distance(hx, pos)).toBeLessThanOrEqual(2);
    }
    expect(reach.has(tileIndex(pos, 9, 9))).toBe(false);
  });

  it('follows a departing friend toward a known exit instead of unexplored land', () => {
    const v = view(9, 1, 'Grassland');
    for (const t of v.tiles.slice(1, 7)) t.owner = 1;
    for (const t of v.tiles.slice(7)) { t.explored = false; t.terrain = null; }
    Object.assign(v, {
      me: 0, team: 0,
      players: [{ id: 0, team: 0 }, { id: 1, team: 1 }],
      diplomacy: { relations: [{ a: 0, b: 1, state: 'Peace' }] },
      units: [{ id: 2, owner: 0, military: true, pos: fromOffset(4, 0), exit_path: [fromOffset(3, 0)] }],
    });
    const unit = { kind: 'Spearman' as const, pos: fromOffset(5, 0), max_moves: 1 };
    expect(reachTiles(v, unit)).toEqual(new Set([4]));
    v.units[0].exit_path = [];
    expect(reachTiles(v, unit).size).toBe(0);
    expect(reachTiles(v, unit, undefined, new Map([[2, 'move']]))).toEqual(new Set([4]));
    // Once outside the border, a friend with an active route is still moving.
    Object.assign(v.units[0], { kind: 'Spearman', goto: fromOffset(3, 0), needs_orders: false });
    expect(reachTiles(v, unit).size).toBe(0);
    v.tiles[4].owner = null;
    expect(reachTiles(v, unit)).toEqual(new Set([4]));
    expect(reachTiles(v, unit, undefined, new Map([[2, 'skip']]))).toEqual(new Set());
    v.units[0].needs_orders = true;
    expect(reachTiles(v, unit).size).toBe(0);
    v.units[0].needs_orders = false;
    v.units[0].goto = v.units[0].pos;
    expect(reachTiles(v, unit).size).toBe(0);
  });

  it('allows one costly step at full moves, then stops', () => {
    const v = view(9, 9, 'Forest');
    const reach = reachTiles(v, { pos: fromOffset(4, 4), kind: 'Spearman', max_moves: 2 });
    expect(reach.size).toBe(6); // forest costs 2: one step in each direction
  });

  it('shows none for a garrison held in a captured city: it cannot leave until Peace', () => {
    expect(reachTiles(view(9, 9, 'Grassland'), { pos: fromOffset(4, 4), kind: 'Spearman', max_moves: 2, occupation_lock: 1 }).size).toBe(0);
  });

  it('skips unexplored and impassable tiles', () => {
    const v = view(9, 9, 'Grassland');
    for (const t of v.tiles) t.explored = false;
    expect(reachTiles(v, { pos: fromOffset(4, 4), kind: 'Spearman', max_moves: 2 }).size).toBe(0);
    const m = view(9, 9, 'Mountains');
    expect(reachTiles(m, { pos: fromOffset(4, 4), kind: 'Spearman', max_moves: 2 }).size).toBe(0);
  });

  it('routes through an allied city but does not show the city as a stopping tile', () => {
    const v = view(8, 1, 'Grassland');
    const cityPos = fromOffset(2, 0);
    v.tiles[tileIndex(cityPos, 8, 1)].owner = 1;
    Object.assign(v, {
      me: 0, team: 0,
      players: [{ id: 0, team: 0 }, { id: 1, team: 1 }],
      diplomacy: { relations: [{ a: 0, b: 1, state: 'Alliance' }] },
      cities: [{ id: 1, owner: 1, name: 'Bern', pos: cityPos }],
      units: [],
    });
    const reach = reachTiles(v, { pos: fromOffset(0, 0), kind: 'Scout', max_moves: 3 });
    expect(reach.has(tileIndex(cityPos, 8, 1))).toBe(false);
    expect(reach.has(tileIndex(fromOffset(3, 0), 8, 1))).toBe(true);
  });
});
