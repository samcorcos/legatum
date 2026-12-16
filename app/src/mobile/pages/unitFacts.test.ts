import { describe, expect, it } from 'vitest';
import { STRENGTH_PERCENT } from '../../promotion';
import { classWords, rankLine, statTiles } from './unitFacts';

const base = { hp: 100, max_moves: 2, military: true, strength: 30, ranged: 0, range: 0, sight: 2, unsupplied: null };

describe('statTiles', () => {
  it('gives each stat an icon, a figure and one word, in a fixed order, and only where it applies', () => {
    const tiles = statTiles({ ...base, ranged: 40, range: 2 }, { moves: 1, fullStrength: 33, idleLoss: 0, level: 1, mine: true });
    expect(tiles.map((t) => [t.key, t.value, t.word])).toEqual([
      ['strength', '33', 'strength'], ['ranged', '44', 'range 2'], ['moves', '1/2', 'moves'], ['health', '100', 'health'], ['sight', '2', 'sight']]);
    expect(tiles.every((t) => t.icon && t.tip)).toBe(true);
    // A civilian has no strength tile; a rival's unit shows no sight.
    expect(statTiles({ ...base, military: false, strength: 0 }, { moves: 2, fullStrength: 0, idleLoss: 0, level: 0, mine: false }).map((t) => t.key)).toEqual(['moves', 'health']);
  });

  it('shows strength short of supply in red, and a badly hurt unit in red', () => {
    const [strength] = statTiles({ ...base, unsupplied: 'Iron' as never }, { moves: 2, fullStrength: 30, idleLoss: 15, level: 0, mine: true });
    expect(strength).toMatchObject({ value: '15', bad: true });
    expect(strength!.tip).toContain('No Iron supply');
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
