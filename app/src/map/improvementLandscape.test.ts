import { describe, expect, it, vi } from 'vitest';
import { IMPROVEMENT_GROUND_KINDS } from './groundTerrain';
import { HEX_SIZE } from './grid';
import { improvementDetail } from './improvementArt';
import { bakesFields, FIELD_EDGE_FEATHER, improvementGroundCode, LEVELS, improvementGroundLook, TerrainCache } from './terrain';
import type { TileView } from '../types';

function tile(overrides: Partial<TileView> = {}): TileView {
  return {
    explored: true,
    visible: true,
    terrain: 'Grassland',
    ruin: false,
    owner: 0,
    ...overrides,
  };
}

describe('TerrainCache painted improvement ground', () => {
  it('lists the painted ground texture kinds for contiguous land improvements', () => {
    expect(IMPROVEMENT_GROUND_KINDS).toEqual(['farm', 'irrigated-farm', 'pasture']);
  });

  it('paints farm fields stronger than pasture ground, since a Farm has no disc on top', () => {
    const farm = improvementGroundLook('farm'), pasture = improvementGroundLook('pasture');
    expect(improvementGroundLook('irrigated-farm')).toEqual(farm);
    expect(farm.alpha).toBeGreaterThan(pasture.alpha);
    expect(farm.inner).toBeGreaterThan(pasture.inner);
    expect(farm.reach).toBeGreaterThanOrEqual(pasture.reach);
  });

  it('bakes the fields at every camera zoom where a standing Farm draws no disc, at any pixel ratio', () => {
    for (const dpr of [1, 1.5, 2, 3]) {
      for (let cam = 0.2; cam <= 4; cam += 0.0005) {
        if (improvementDetail(HEX_SIZE * cam) !== 'art') continue;
        const level = LEVELS[TerrainCache.levelFor(cam * dpr)] / dpr;
        expect(bakesFields(level), `zoom ${cam.toFixed(4)} at dpr ${dpr}`).toBe(true);
      }
    }
  });

  it('stops farm fields at the edge of non-farm neighbours, feathered across the shared edge', () => {
    expect(improvementGroundLook('farm').edge).toBe(true);
    expect(improvementGroundLook('pasture').edge).toBe(false);
    const radii = FIELD_EDGE_FEATHER.map(([r]) => r);
    expect(radii).toEqual([...radii].sort((a, b) => b - a));
    expect(radii[0]).toBeGreaterThan(1);
    // Deep inside the neighbour the spill is erased completely.
    expect(FIELD_EDGE_FEATHER.at(-1)![1]).toBe(1);
  });

  it('classifies explored standing improvements into distinct ground codes and ignores pillaged/unexplored tiles', () => {
    const none = improvementGroundCode(tile());
    const farm = improvementGroundCode(tile({ improvement: { kind: 'Farm', upgraded: false } }));
    const irrigated = improvementGroundCode(tile({ improvement: { kind: 'Farm', upgraded: true } }));
    const pasture = improvementGroundCode(tile({ improvement: { kind: 'Pasture', upgraded: false } }));
    const ranch = improvementGroundCode(tile({ improvement: { kind: 'Pasture', upgraded: true } }));
    const mill = improvementGroundCode(tile({ terrain: 'Forest', improvement: { kind: 'LumberMill', upgraded: false } }));

    expect(none).toBe(0);
    expect(new Set([farm, irrigated, pasture, ranch, mill]).size).toBe(5);
    expect(ranch).not.toBe(0);
    expect(ranch).not.toBe(pasture);

    // Pillaged or unexplored improvements never paint a thriving ground patch or clear a glade.
    expect(improvementGroundCode(tile({ improvement: { kind: 'Farm', upgraded: true, pillaged: true } }))).toBe(0);
    expect(improvementGroundCode(tile({ explored: false, improvement: { kind: 'Farm', upgraded: false } }))).toBe(0);
    expect(improvementGroundCode(tile({ terrain: 'Forest', improvement: { kind: 'LumberMill', upgraded: false, pillaged: true } }))).toBe(0);
  });

  it('gives Mine/Deep Mine on Hills and Quarry/Deep Quarry distinct ground codes so chunks re-bake on upgrade', () => {
    const mine = improvementGroundCode(tile({ terrain: 'Hills', improvement: { kind: 'Mine', upgraded: false } }));
    const deepMine = improvementGroundCode(tile({ terrain: 'Hills', improvement: { kind: 'Mine', upgraded: true } }));
    expect(mine).not.toBe(0);
    expect(deepMine).not.toBe(0);
    expect(deepMine).not.toBe(mine);
    expect(improvementGroundCode(tile({ terrain: 'Plains', improvement: { kind: 'Mine', upgraded: false } }))).toBe(0);
    expect(improvementGroundCode(tile({ terrain: 'Plains', improvement: { kind: 'Mine', upgraded: true } }))).toBe(0);
    const quarry = improvementGroundCode(tile({ terrain: 'Plains', improvement: { kind: 'Quarry', upgraded: false } }));
    const deepQuarry = improvementGroundCode(tile({ terrain: 'Plains', improvement: { kind: 'Quarry', upgraded: true } }));
    expect(quarry).not.toBe(0);
    expect(deepQuarry).not.toBe(0);
    expect(deepQuarry).not.toBe(quarry);
    const saltpetre = improvementGroundCode(tile({ terrain: 'Desert', improvement: { kind: 'SaltpetreWorks', upgraded: false } }));
    expect(saltpetre).toBe(10);
    expect(improvementGroundCode(tile({ terrain: 'Plains', improvement: { kind: 'SaltpetreWorks', upgraded: true } }))).toBe(10);
    expect(improvementGroundCode(tile({ terrain: 'Grassland', improvement: { kind: 'SaltpetreWorks', upgraded: false, pillaged: true } }))).toBe(0);
    expect(improvementGroundCode(tile({ terrain: 'Desert', improvement: { kind: 'OilWell', upgraded: false } }))).toBe(11);
    expect(improvementGroundCode(tile({ terrain: 'Tundra', improvement: { kind: 'OilWell', upgraded: true } }))).toBe(11);
    expect(improvementGroundCode(tile({ terrain: 'Plains', improvement: { kind: 'OilWell', upgraded: false, pillaged: true } }))).toBe(0);
    expect(improvementGroundCode(tile({ terrain: 'Hills', improvement: { kind: 'QuartzMine', upgraded: false } }))).toBe(12);
    expect(improvementGroundCode(tile({ terrain: 'Desert', improvement: { kind: 'QuartzMine', upgraded: true } }))).toBe(12);
    expect(improvementGroundCode(tile({ terrain: 'Hills', improvement: { kind: 'QuartzMine', upgraded: false, pillaged: true } }))).toBe(0);
  });

  it('invalidates TerrainCache chunks when a tile builds, upgrades, or loses an improvement', () => {
    const staleNear = vi.fn();
    const cache = {
      w: 2,
      h: 2,
      organic: false,
      tiles: [] as TileView[],
      cityAt: new Map(),
      wallAt: new Map(),
      unmet: new Set(), ownerEra: new Map(),
      sig: new Int32Array(4),
      impGround: new Uint8Array(4),
      hold: { towns: new Set<number>(), walls: new Set<number>(), pop: new Map(), era: new Map(), owner: new Map(), sig: '' },
      cancelJob: vi.fn(),
      rebuildRelief: vi.fn(),
      rebuildFields: vi.fn(),
      staleNear,
    };
    const makeView = (imp?: TileView['improvement']) => ({
      width: 2,
      height: 2,
      me: 0,
      players: [{ id: 0, faction: 'Athens', era: 0 }],
      tiles: [tile({ improvement: imp ?? null }), tile(), tile(), tile()],
      cities: [],
    });

    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView() as never);
    staleNear.mockClear();

    // Building a Farm dirties the chunk.
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView({ kind: 'Farm', upgraded: false }) as never);
    expect(staleNear).toHaveBeenCalledTimes(1);

    // Unchanged state does not dirty the chunk.
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView({ kind: 'Farm', upgraded: false }) as never);
    expect(staleNear).toHaveBeenCalledTimes(1);

    // Upgrading to Irrigated Farm dirties the chunk.
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView({ kind: 'Farm', upgraded: true }) as never);
    expect(staleNear).toHaveBeenCalledTimes(2);

    // Building a Pasture, upgrading it to Ranch, and reverting to Pasture each dirty the chunk.
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView({ kind: 'Pasture', upgraded: false }) as never);
    expect(staleNear).toHaveBeenCalledTimes(3);
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView({ kind: 'Pasture', upgraded: true }) as never);
    expect(staleNear).toHaveBeenCalledTimes(4);
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView({ kind: 'Pasture', upgraded: false }) as never);
    expect(staleNear).toHaveBeenCalledTimes(5);

    // Upgrading Quarry <-> Deep Quarry dirties the chunk.
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView({ kind: 'Quarry', upgraded: false }) as never);
    expect(staleNear).toHaveBeenCalledTimes(6);
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView({ kind: 'Quarry', upgraded: true }) as never);
    expect(staleNear).toHaveBeenCalledTimes(7);
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView({ kind: 'Quarry', upgraded: false }) as never);
    expect(staleNear).toHaveBeenCalledTimes(8);

    // Building and pillaging a Saltpetre Works dirty the chunk so loose pieces appear/fall back to disc cleanly.
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView({ kind: 'SaltpetreWorks', upgraded: false }) as never);
    expect(staleNear).toHaveBeenCalledTimes(9);
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView({ kind: 'SaltpetreWorks', upgraded: false, pillaged: true }) as never);
    expect(staleNear).toHaveBeenCalledTimes(10);

    // Building and pillaging an Oil Well dirty the chunk so loose pieces appear/fall back to disc cleanly.
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView({ kind: 'OilWell', upgraded: false }) as never);
    expect(staleNear).toHaveBeenCalledTimes(11);
    TerrainCache.prototype.update.call(cache as unknown as TerrainCache, makeView({ kind: 'OilWell', upgraded: false, pillaged: true }) as never);
    expect(staleNear).toHaveBeenCalledTimes(12);
  });
});
