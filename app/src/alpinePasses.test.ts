import { describe, expect, it } from 'vitest';
import { unitTileMoveCost } from './data';
import { fromOffset, tileIndex } from './hex';
import { reachTiles } from './map/reach';
import { planTurns, previewPath, shelterNotice, suresToClear } from './path';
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
