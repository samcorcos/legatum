import { describe, expect, it } from 'vitest';
import { STRENGTH_PERCENT, strengthBonus } from '../../promotion';
import { blockedImprovements, classWords, rankLine, statTiles } from './unitFacts';
import type { Terrain } from '../../types';

const base = { hp: 100, max_moves: 2, military: true, strength: 30, ranged: 0, range: 0, sight: 2, unsupplied: null };

describe('statTiles', () => {
  it('gives each stat an icon, a figure and one word, in a fixed order, and only where it applies', () => {
    const tiles = statTiles({ ...base, ranged: 40, range: 2 }, { moves: 2, fullStrength: 33, idleLoss: 0, level: 1, mine: true });
    expect(tiles.map((t) => [t.key, t.value, t.word])).toEqual([
      ['strength', '33', 'strength'], ['ranged', '44', 'range 2'], ['moves', '2', 'moves'], ['health', '100', 'health'], ['sight', '2', 'sight']]);
    expect(tiles.every((t) => t.icon && t.tip)).toBe(true);
    // A level bonus is the real number, never a share of the total.
    expect(tiles[0]!.tip).toBe(`Strength 33 in attack and defence: +${strengthBonus(30, 1)} from level 1.`);
    expect(tiles.at(-1)!.tip).toBe('Sees 2 tiles. Hills add 1.');
    // A civilian has no strength tile; a rival's unit shows no sight.
    expect(statTiles({ ...base, military: false, strength: 0 }, { moves: 2, fullStrength: 0, idleLoss: 0, level: 0, mine: false }).map((t) => t.key)).toEqual(['moves', 'health']);
  });

  it('counts the extra moves of a unit starting on a road, and names them', () => {
    const moves = (n: number, moveBonus: 'road' | null) => statTiles(base, { moves: n, moveBonus, fullStrength: 30, idleLoss: 0, level: 0, mine: true }).find((t) => t.key === 'moves')!;
    expect(moves(3, 'road')).toMatchObject({ value: '3', tip: 'Moves this turn: 3, including 1 from starting on a road.' });
    expect(moves(2, null)).toMatchObject({ value: '2', tip: 'Moves this turn: 2.' });
  });

  it('says when the sight figure already counts the Hills or Mountain under the unit', () => {
    const tip = (ground: Terrain, sight: number) => statTiles({ ...base, sight }, { moves: 2, fullStrength: 30, idleLoss: 0, level: 0, mine: true, ground }).at(-1)!.tip;
    expect(tip('Hills', 3)).toBe('Sees 3 tiles, counting 1 for Hills.');
    expect(tip('Mountains', 4)).toBe('Sees 4 tiles, counting 2 for the Mountain.');
    expect(tip('Plains', 2)).toBe('Sees 2 tiles. Hills add 1.');
  });

  it('shows strength short of supply in red, and a badly hurt unit in red', () => {
    const [strength] = statTiles({ ...base, unsupplied: 'Iron' as never }, { moves: 2, fullStrength: 30, idleLoss: 15, level: 0, mine: true });
    expect(strength).toMatchObject({ value: '15', bad: true });
    expect(strength!.tip).toBe('Strength 15 in attack and defence. Short of Iron: 30 once supplied.');
    expect(statTiles({ ...base, hp: 20 }, { moves: 2, fullStrength: 30, idleLoss: 0, level: 0, mine: true }).find((t) => t.key === 'health')!.bad).toBe(true);
  });
});

describe('rankLine', () => {
  it('says nothing for a unit that has not earned anything yet, never "Not promoted"', () => {
    expect(rankLine({ level: 0, xp: null, xp_next: null })).toEqual({ rank: null, next: null });
    expect(rankLine({ level: 0, xp: 4, xp_next: 15 })).toEqual({ rank: null, next: '11 more experience to level 1' });
  });

  it('names the level and its bonus, and what the next level needs', () => {
    expect(rankLine({ level: 2, xp: 30, xp_next: 45 }, 'Rome')).toEqual({ rank: `Level 2 · +${2 * STRENGTH_PERCENT}% strength`, next: '15 more experience to level 3' });
    expect(rankLine({ level: 5, xp: 90, xp_next: null }, 'Rome')).toEqual({ rank: `Veteran · +${5 * STRENGTH_PERCENT}% strength`, next: 'Highest level' });
    // A rival's level is public, its experience is not.
    expect(rankLine({ level: 1, xp: null, xp_next: null }, 'Rome').next).toBeNull();
  });
});

describe('classWords', () => {
  it('names the class and era in words, with no tracked label', () => {
    expect(classWords('Archer', true)).toMatch(/^Ranged · \w+ era$/);
    expect(classWords('Settler', false)).toBe('Civilian');
  });
});

describe('blockedImprovements', () => {
  it('says one reason that blocks the upgrade and Siege once', () => {
    const queued = 'No Iron to spare after your queued orders.';
    expect(blockedImprovements('Phalangite', queued, queued)).toEqual(['Siege and the upgrade to Phalangite: no Iron to spare after your queued orders.']);
    expect(blockedImprovements('Phalangite', 'Units upgrade only in your territory', 'Siege is equipped only in your own territory')).toEqual(['Siege and the upgrade to Phalangite: only in your territory.']);
  });
  it('keeps two different reasons apart', () => {
    expect(blockedImprovements('Phalangite', 'Needs Iron Working', 'Siege: needs 40 Gold')).toEqual(['Upgrades to Phalangite: needs Iron Working.', 'Siege: needs 40 Gold.']);
    expect(blockedImprovements('', null, null)).toEqual([]);
  });
});
