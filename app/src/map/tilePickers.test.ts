import { describe, expect, it, vi } from 'vitest';
import { improveOverlayFor, pickerClick, placeOverlayFor, placeSitesFor } from './tilePickers';
import { useGame } from '../store';
import { drawImproveHot } from './pickerDraw';
import type { Hex, Order, PlayerView, ProductionItem } from '../types';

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

describe('improveOverlayFor + drawImproveHot', () => {
  it('highlights all Farms in the fertilizer forecast without offering them as tile builds', () => {
    const farms = Array.from({ length: 5 }, (_, q) => ({ q, r: 0 }));
    const view = bareTerrainCityView(farms[0]);
    const option = view.cities[0].detail!.options[0];
    option.item = { kind: 'Building', building: 'FertilizerWorks' };
    option.fertilizer_farms = farms;
    const overlay = improveOverlayFor(view, { kind: 'city', id: 1 }, [], { hover: farms[0], pick: null, fertilizer: true });
    expect(overlay?.candidates).toEqual([]);
    expect([overlay?.hover, ...overlay?.otherFarms ?? []]).toEqual(farms);
  });
  it('keeps the overlay alive and rings the hovered auto-selected bare-terrain tile with empty candidates', () => {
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

    // Draw-level check: drawImproveHot actually fills and strokes the hovered bare-terrain tile
    // even though `candidates` is empty.
    const ctx = {
      save: vi.fn(),
      restore: vi.fn(),
      setLineDash: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      closePath: vi.fn(),
      fill: vi.fn(),
      stroke: vi.fn(),
      fillStyle: '',
      strokeStyle: '',
      lineWidth: 0,
    } as unknown as CanvasRenderingContext2D;
    drawImproveHot(ctx, overlay!, '#c03020', 1);
    expect(ctx.fill).toHaveBeenCalledTimes(1);
    expect(ctx.stroke).toHaveBeenCalledTimes(1);

    // An unrelated hovered hex does not light up a bare-terrain-only city.
    expect(improveOverlayFor(view, selection, [], { hover: { q: 9, r: 9 }, pick: null })).toBeNull();
  });
});

describe('pickerClick on a wonder site', () => {
  const site = { q: 3, r: 2 };
  const view = {
    me: 0, finished: false, width: 10, height: 10, tiles: [], units: [], aircraft: [], players: [{ id: 0, faction: 'India' }],
    cities: [{ id: 1, owner: 0, pos: { q: 2, r: 2 }, detail: { producing: null, production_queue: [], buyable_tiles: [],
      options: [{ item: { kind: 'Wonder', building: 'MaribDam', tile: site }, wonder: { tile: site, lost: { food: 1, production: 0, gold: 0, science: 0 } } }] } }],
  } as unknown as PlayerView;
  const start = () => useGame.setState({ views: [view], seat: 0, selection: { kind: 'city', id: 1 }, orders: [[]], errors: [[]],
    place: { city: 1, building: 'MaribDam', intent: 'build', pick: null } } as never);

  it('picks the tile at once', () => {
    start();
    expect(pickerClick(site)).toBe(true);
    expect(useGame.getState().place?.pick).toEqual(site);
  });
});

describe('a tile another queued wonder has', () => {
  const wonder = (building: string, q: number) => ({ kind: 'Wonder', building, tile: { q, r: 0 } }) as ProductionItem;
  const dam = wonder('MaribDam', 1), canals = [1, 2].map((q) => wonder('GrandCanal', q));
  /** The tiles lit for the Grand Canal, and those a click takes. */
  const offered = (intent: 'build' | 'queue' | 'buy', producing: ProductionItem | null, tail: ProductionItem[], orders: Order[] = []) => {
    const view = { me: 0, finished: false, width: 10, height: 10, tiles: [], units: [], aircraft: [], players: [{ id: 0, faction: 'India' }],
      cities: [{ id: 1, owner: 0, pos: { q: 0, r: 0 }, detail: { producing, production_queue: tail, buyable_tiles: [], options: canals.map((item) => ({ item })) } }] } as unknown as PlayerView;
    const place = { city: 1, building: 'GrandCanal' as const, intent, pick: null };
    const lit = placeOverlayFor(placeSitesFor(view, { kind: 'city', id: 1 }, place, orders, []), null)!.candidates.map((t) => t.q);
    const taken = [1, 2].filter((q) => {
      useGame.setState({ views: [view], seat: 0, selection: { kind: 'city', id: 1 }, orders: [orders], errors: [[]], place } as never);
      pickerClick({ q, r: 0 });
      return !!useGame.getState().place?.pick;
    });
    expect(taken).toEqual(lit);
    return lit;
  };

  it('is neither lit nor taken by a click', () => {
    expect(offered('queue', dam, [])).toEqual([2]);
    expect(offered('queue', null, [], [{ type: 'SetProductionQueue', city: 1, queue: [dam] }])).toEqual([2]);
    expect(offered('buy', dam, [])).toEqual([2]);
    expect(offered('build', { kind: 'Unit', unit: 'Spearman' }, [dam])).toEqual([2]);
  });

  it('is free when Build puts the new wonder in place of that one, or the wonder is the same', () => {
    expect(offered('build', dam, [])).toEqual([1, 2]);
    expect(offered('build', { kind: 'Unit', unit: 'Spearman' }, [canals[0]!])).toEqual([1, 2]);
    expect(offered('queue', null, [])).toEqual([1, 2]);
  });
});

describe('what a wonder\'s tile gives up', () => {
  it('is what the tile makes for its people: Egypt loses Food, never Production', () => {
    const tile = { q: 1, r: 0 };
    const options = [{ item: { kind: 'Wonder', building: 'MaribDam', tile }, wonder: { tile, lost: { food: 2, production: 1, gold: 0, science: 0 } } }];
    const lost = (faction: string) => placeSitesFor(
      { me: 0, finished: false, players: [{ id: 0, faction }], cities: [{ id: 1, owner: 0, pos: { q: 0, r: 0 }, detail: { producing: null, options } }] } as unknown as PlayerView,
      { kind: 'city', id: 1 }, { city: 1, building: 'MaribDam', intent: 'build', pick: null } as never, [], [])!.sites[0]!.lost;
    expect(lost('India')).toEqual({ food: 2, production: 1, gold: 0, science: 0 });
    expect(lost('Egypt')).toEqual({ food: 3, production: 0, gold: 0, science: 0 });
  });
});

describe('the tile that holds a wonder\'s progress', () => {
  const at = (q: number, building = 'MaribDam', banked = 0) => ({ item: { kind: 'Wonder', building, tile: { q, r: 0 } }, cost: 360, production_stored: banked, production_banked: banked });
  const overlay = (options: unknown[], faction = 'India', hover: Hex | null = null) => {
    const view = { me: 0, finished: false, players: [{ id: 0, faction }], cities: [{ id: 1, owner: 0, pos: { q: 0, r: 0 }, detail: { producing: null, options } }] } as unknown as PlayerView;
    const place = { city: 1, building: 'MaribDam', intent: 'build', pick: null } as never;
    return placeOverlayFor(placeSitesFor(view, { kind: 'city', id: 1 }, place, [], []), hover);
  };

  it('wears its progress on the map while the tile is chosen, whichever tile is hovered', () => {
    const options = [at(1), at(2, 'MaribDam', 60), at(3, 'GreatLibrary', 90)];
    expect(overlay(options)!.kept).toEqual({ tile: { q: 2, r: 0 }, text: '60/360' });
    expect(overlay(options, 'India', { q: 1, r: 0 })).toMatchObject({ hover: { q: 1, r: 0 }, kept: { tile: { q: 2, r: 0 } } });
  });

  it('marks no tile when none holds progress', () => {
    expect(overlay([at(1), at(2), at(3, 'GreatLibrary', 90)])!.kept).toBeUndefined();
  });
});

describe('water wonder site suggestion (#4542)', () => {
  const makeView = (options: unknown[], setup?: (tiles: { terrain: string; river?: number }[]) => void) => {
    const tiles = Array.from({ length: 6 * 6 }, () => ({ terrain: 'Plains' as string, river: 0 }));
    setup?.(tiles);
    return {
      me: 0, finished: false, width: 6, height: 6, tiles,
      players: [{ id: 0, faction: 'India' }],
      cities: [{ id: 1, owner: 0, pos: { q: 2, r: 2 }, detail: { producing: null, production_queue: [], options } }],
    } as unknown as PlayerView;
  };
  const opt = (building: string, tile: Hex, lostFood = 0, banked = 0) => ({
    item: { kind: 'Wonder', building, tile },
    wonder: { tile, lost: { food: lostFood, production: 0, gold: 0, science: 0 } },
    cost: 360, production_stored: banked, production_banked: banked,
  });

  it.each(['MaribDam', 'GrandCanal'] as const)('orders river and coast tiles first and suggests one for %s without forbidding inland tiles', (building) => {
    const dry = { q: 1, r: 2 };
    const river = { q: 3, r: 2 };
    const view = makeView([opt(building, dry, 0), opt(building, river, 2)], (tiles) => {
      // offset (3, 2) -> axial (2, 2) is center, axial (3, 2) is offset (4, 2) => index 2*6+4 = 16
      tiles[2 * 6 + 4]!.river = 1;
    });
    const place = { city: 1, building, intent: 'build' as const, pick: null };
    const sites = placeSitesFor(view, { kind: 'city', id: 1 }, place, [], []);
    const overlay = placeOverlayFor(sites, null)!;
    // Water-adjacent tile comes first and is suggested, while the inland tile remains legal.
    expect(overlay.candidates).toEqual([river, dry]);
    expect(overlay.suggested).toEqual(river);

    // Coast adjacency works the same way.
    const coastView = makeView([opt(building, dry, 0), opt(building, river, 1)], (tiles) => {
      // East neighbour of offset (4, 2) is offset (5, 2) => index 2*6+5 = 17
      tiles[2 * 6 + 5]!.terrain = 'Coast';
    });
    const coastOverlay = placeOverlayFor(placeSitesFor(coastView, { kind: 'city', id: 1 }, place, [], []), null)!;
    expect(coastOverlay.candidates).toEqual([river, dry]);
    expect(coastOverlay.suggested).toEqual(river);

    // Banked progress on an inland tile keeps its progress chip and suppresses the water suggestion.
    const bankedView = makeView([opt(building, dry, 0, 60), opt(building, river, 0)], (tiles) => {
      tiles[2 * 6 + 4]!.river = 1;
    });
    const bankedOverlay = placeOverlayFor(placeSitesFor(bankedView, { kind: 'city', id: 1 }, place, [], []), null)!;
    expect(bankedOverlay.kept).toEqual({ tile: dry, text: '60/360' });
    expect(bankedOverlay.suggested).toBeUndefined();

    // Inland fallback: when no tile borders water, all tiles remain legal with no water suggestion.
    const dryView = makeView([opt(building, dry, 0), opt(building, river, 1)]);
    const dryOverlay = placeOverlayFor(placeSitesFor(dryView, { kind: 'city', id: 1 }, place, [], []), null)!;
    expect(dryOverlay.candidates).toEqual([dry, river]);
    expect(dryOverlay.suggested).toBeUndefined();
  });

  it('does not reorder or tag water sites for non-water wonders', () => {
    const dry = { q: 1, r: 2 };
    const river = { q: 3, r: 2 };
    const view = makeView([opt('GreatLibrary', dry, 0), opt('GreatLibrary', river, 0)], (tiles) => {
      tiles[2 * 6 + 4]!.river = 1;
    });
    const place = { city: 1, building: 'GreatLibrary' as const, intent: 'build' as const, pick: null };
    const overlay = placeOverlayFor(placeSitesFor(view, { kind: 'city', id: 1 }, place, [], []), null)!;
    expect(overlay.candidates).toEqual([dry, river]);
    expect(overlay.suggested).toBeUndefined();
  });
});

describe('pickerClick off-candidate dismissal', () => {
  it('clears an open air picker when clicking off-candidate tiles, matching place dismissal', () => {
    const view = {
      me: 0,
      team: 0,
      finished: false,
      width: 10,
      height: 10,
      tiles: [],
      players: [
        { id: 0, team: 0, alive: true, faction: 'India', name: 'A' },
        { id: 1, team: 1, alive: true, faction: 'Rome', name: 'B' },
      ],
      units: [{ id: 50, owner: 1, kind: 'Warrior', pos: { q: 3, r: 2 }, hp: 100 }],
      aircraft: [{ id: 9, owner: 0, kind: 'Bomber', city: 1, hp: 100 }],
      cities: [{ id: 1, owner: 0, pos: { q: 2, r: 2 }, detail: { producing: null, production_queue: [], buyable_tiles: [], options: [] } }],
      diplomacy: { relations: [{ a: 0, b: 1, state: 'War' }], proposals: [] },
    } as unknown as PlayerView;

    useGame.setState({
      views: [view],
      seat: 0,
      selection: { kind: 'air', id: 9 },
      orders: [[]],
      errors: [[]],
      place: null,
      air: { plane: 9, what: 'strike', hover: { q: 3, r: 2 } },
    } as never);

    // Clicking a tile that is not a strike candidate closes the air picker and lets the map handle the click.
    expect(pickerClick({ q: 8, r: 8 })).toBe(false);
    expect(useGame.getState().air).toEqual({ plane: null, what: null, hover: null });
  });

  it('clears a stale air picker even when selection is no longer a city or aircraft', () => {
    const view = {
      me: 0,
      team: 0,
      finished: false,
      width: 10,
      height: 10,
      tiles: [],
      players: [{ id: 0, team: 0, alive: true, faction: 'India', name: 'A' }],
      units: [],
      aircraft: [],
      cities: [],
    } as unknown as PlayerView;

    useGame.setState({
      views: [view],
      seat: 0,
      selection: null,
      orders: [[]],
      errors: [[]],
      place: null,
      air: { plane: 9, what: 'recon', hover: null },
    } as never);

    expect(pickerClick({ q: 4, r: 4 })).toBe(false);
    expect(useGame.getState().air).toEqual({ plane: null, what: null, hover: null });
  });
});
