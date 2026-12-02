import { describe, expect, it } from 'vitest';
import { improveOverlayFor } from './tilePickers';
import type { Hex, PlayerView } from '../types';

function bareTerrainCityView(farmTile: Hex): PlayerView {
  return {
    me: 0,
    finished: false,
    cities: [
      {
        id: 1,
        owner: 0,
        pos: { q: 2, r: 2 },
        detail: {
          producing: null,
          production_queue: [],
          options: [
            {
              item: { kind: 'Improvement', tile: farmTile },
              improvement: { kind: 'Farm', resource: null, repair: false, upgraded: false },
            },
          ],
        },
      },
    ],
  } as unknown as PlayerView;
}

describe('improveOverlayFor', () => {
  it('keeps the overlay alive when hovering an auto-selected bare-terrain tile with no orders or resource candidates', () => {
    const farmTile = { q: 3, r: 2 };
    const view = bareTerrainCityView(farmTile);
    const selection = { kind: 'city' as const, id: 1 };

    // Idle without hover: no passive ring for bare terrain.
    expect(improveOverlayFor(view, selection, [], { hover: null, pick: null })).toBeNull();

    // Hovering the grouped Farm card highlights the auto-selected tile on the map even with empty orders.
    const overlay = improveOverlayFor(view, selection, [], { hover: farmTile, pick: null });
    expect(overlay).toEqual({
      candidates: [],
      building: [],
      sites: [],
      hover: farmTile,
      pick: null,
    });

    // An unrelated hovered hex does not light up a bare-terrain-only city.
    expect(improveOverlayFor(view, selection, [], { hover: { q: 9, r: 9 }, pick: null })).toBeNull();
  });
});
