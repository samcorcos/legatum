import { describe, expect, it } from 'vitest';
import { HEX_SIZE } from './grid';
import { improvementDetail } from './improvementArt';
import { worksStand, improvementGroundCode } from './terrain';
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

describe('the works standing on a tile', () => {
  it('stands the works in loose pieces at every zoom where their discs would be detailed', () => {
    for (let zoom = 0.2; zoom < 6; zoom += 0.01) if (improvementDetail(HEX_SIZE * zoom) === 'art') expect(worksStand(zoom), `${zoom}`).toBe(true);
  });

  it('classifies explored standing improvements into distinct ground codes and ignores pillaged/unexplored tiles', () => {
    const none = improvementGroundCode(tile());
    const pasture = improvementGroundCode(tile({ improvement: { kind: 'Pasture', upgraded: false } }));
    const ranch = improvementGroundCode(tile({ improvement: { kind: 'Pasture', upgraded: true } }));
    const mill = improvementGroundCode(tile({ terrain: 'Forest', improvement: { kind: 'LumberMill', upgraded: false } }));

    expect(none).toBe(0);
    expect(new Set([none, pasture, ranch, mill]).size).toBe(4);
    expect(ranch).not.toBe(0);
    expect(ranch).not.toBe(pasture);

    // Pillaged or unexplored improvements never stand as a thriving work.
    expect(improvementGroundCode(tile({ improvement: { kind: 'Pasture', upgraded: true, pillaged: true } }))).toBe(0);
    expect(improvementGroundCode(tile({ explored: false, improvement: { kind: 'Pasture', upgraded: false } }))).toBe(0);
    expect(improvementGroundCode(tile({ terrain: 'Forest', improvement: { kind: 'LumberMill', upgraded: false, pillaged: true } }))).toBe(0);
  });

  it('gives Mine/Deep Mine on Hills and Quarry/Deep Quarry distinct ground codes', () => {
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
});
