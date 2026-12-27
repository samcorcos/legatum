import { describe, expect, it } from 'vitest';
import { unitTileMoveCost } from './data';
import { fromOffset, tileIndex } from './hex';
import { reachTiles } from './map/reach';
import { peakAttackCost, planTurns, previewPath, shelterNotice, suresToClear } from './path';
import { addUnit, arenaView } from './test/arenaView';

describe('Alpine Passes', () => {
  const start = fromOffset(4, 4), peak = fromOffset(5, 4), beyond = fromOffset(6, 4);
  it('lets Swiss Settlers cross a ridge at Hills cost, then use its road', async () => {
    const v = await arenaView('Switzerland');
    const u = addUnit(v, 0, 'Settler', start);
    const i = tileIndex(peak, v.width, v.height);
    for (let r = 0; r < v.height; r++) v.tiles[r * v.width + 5].terrain = 'Mountains';
    expect(previewPath(v, start, beyond, [], u.id)).toEqual([peak, beyond]);
    expect(planTurns(v, [peak, beyond], start, 2, undefined, u).map((s) => s.turn)).toEqual([1, 2]);
    v.tiles[i].road = 64;
    expect(planTurns(v, [peak, beyond], start, 2, undefined, u).map((s) => s.turn)).toEqual([1, 1]);
    v.rule_experiments = { ...v.rule_experiments, faction_rules_off: ['swiss_alpine_passes'] };
    expect(unitTileMoveCost(v, 'Mountains', 64)).toBeNull();
    expect(previewPath(v, start, beyond, [], u.id)).toBeNull();
  });

  it('prices a hostile attack from the attacker’s perspective, including rough ground and disembarkation', async () => {
    const v = await arenaView('Switzerland');
    const foe = v.players.find((p) => p.id === 2)!;
    foe.faction = 'Egypt';
    const u = addUnit(v, 2, 'Archer', start);
    addUnit(v, 0, 'Spearman', peak);
    const origin = v.tiles[tileIndex(start, v.width, v.height)];
    const tile = v.tiles[tileIndex(peak, v.width, v.height)];
    tile.terrain = 'Mountains';
    tile.river = origin.river = 0;
    expect(peakAttackCost(v, u, peak, start)).toBe(u.max_moves + 1);
    origin.terrain = 'Coast';
    expect(peakAttackCost(v, u, peak, start)).toBe(1);
    origin.terrain = 'Plains';
    foe.faction = 'Inca';
    expect(peakAttackCost(v, u, peak, start)).toBe(1);
    foe.faction = 'Germany';
    expect(peakAttackCost(v, u, peak, start)).toBe(2);
    foe.faction = 'Switzerland';
    expect(peakAttackCost(v, u, peak, start)).toBeNull();
  });

  it('uses the core full-moves exception for a Chariot Archer attacking across a river', async () => {
    const v = await arenaView('Egypt');
    const u = addUnit(v, 0, 'Archer', start);
    addUnit(v, 2, 'Spearman', peak);
    const origin = v.tiles[tileIndex(start, v.width, v.height)];
    const i = tileIndex(peak, v.width, v.height);
    v.tiles[i].terrain = 'Mountains';
    origin.road = 64;
    origin.river = 63;
    expect(peakAttackCost(v, u, peak, start)).toBe(u.max_moves + 2);
    // can_step grants the exception at exactly max_moves, not at max_moves + 1.
    expect(reachTiles(v, u, u.max_moves + 1).has(i)).toBe(false);
    expect(reachTiles(v, u, u.max_moves).has(i)).toBe(true);
  });

  it('offers an attack on the escort without promising an advance or capturing the Settler', async () => {
    const v = await arenaView('Germany');
    const u = addUnit(v, 0, 'Horseman', start);
    const i = tileIndex(peak, v.width, v.height);
    for (let r = 0; r < v.height; r++) v.tiles[r * v.width + 5].terrain = 'Mountains';
    v.tiles[i].road = 64;
    addUnit(v, 2, 'Settler', peak);
    expect(shelterNotice(v, peak)).toContain('sheltered');
    expect(previewPath(v, start, peak, [], u.id)).toBeNull();
    addUnit(v, 2, 'Archer', peak, { hp: 1 });
    expect(shelterNotice(v, peak)).toBeNull();
    expect(previewPath(v, start, peak, [], u.id)).toEqual([peak]);
    expect(previewPath(v, start, beyond, [], u.id)).toBeNull();
    const reach = reachTiles(v, u);
    expect(reach.has(i)).toBe(true);
    expect(reach.has(tileIndex(beyond, v.width, v.height))).toBe(false);
    expect(suresToClear(v, () => { throw Error('unexpected forecast'); })(u, peak)).toBe(false);
  });
});
