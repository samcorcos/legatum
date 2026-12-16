// Target tags (issue 2112): what a tap would attack is what gets a tag, and each tag reads the shared forecast model.
import { describe, expect, it, vi } from 'vitest';
import { addCity, addUnit, arenaView } from '../test/arenaView';
import type { BattleForecast } from '../types';
import { landTargets, MAX_TAGS, unitTags } from './targetTags';

const at = (q: number, r: number) => ({ q, r });
const hit = (dealt: number, win = 0): BattleForecast => ({
  attacker_strength: { total: 40, parts: [] }, defender_strength: { total: 30, parts: [] }, win_chance: win, loss_chance: 0,
  expected_damage_to_attacker: 0, expected_damage_to_defender: dealt, attacker_hp: 100, defender_hp: 100, ranged: true,
});

describe('target tags', () => {
  it('a unit that fights at range tags what it can shoot in range, cities included, never a friend or what is out of range', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', at(6, 5));
    const near = addUnit(v, 2, 'Spearman', at(8, 5));
    addUnit(v, 2, 'Spearman', at(12, 5));
    addUnit(v, 1, 'Spearman', at(7, 5));
    const city = addCity(v, 2, 'Nicaea', at(6, 7));
    const targets = landTargets(v, archer);
    expect(targets.map((t) => t.at)).toEqual(expect.arrayContaining([near.pos, city.pos]));
    expect(targets).toHaveLength(2);
    expect(targets.every((t) => t.mode === 'Ranged')).toBe(true);
  });

  it('a melee unit tags what it can reach this turn; a unit of someone else, or a locked garrison, tags nothing', async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', at(6, 5));
    const near = addUnit(v, 2, 'Archer', at(7, 5));
    addUnit(v, 2, 'Archer', at(14, 5));
    expect(landTargets(v, spear)).toEqual([{ at: near.pos, mode: 'Melee' }]);
    expect(landTargets(v, { ...spear, owner: 2 })).toEqual([]);
    expect(landTargets(v, { ...spear, occupation_lock: 3 } as typeof spear)).toEqual([]);
  });

  it('each tag is the forecast in a few characters, nearest first, capped, and a target core cannot forecast has none', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', at(6, 5));
    const a = addUnit(v, 2, 'Spearman', at(7, 5));
    const b = addUnit(v, 2, 'Spearman', at(8, 5));
    addUnit(v, 2, 'Spearman', at(6, 6));
    const forecast = vi.fn((_u: number, h: { q: number; r: number }) => (h.q === 7 ? hit(100, 100) : h.q === 8 ? hit(30) : null));
    const tags = unitTags(v, archer, [], forecast);
    expect(tags).toEqual([{ hex: a.pos, text: '−100 ✕', tone: 'kill' }, { hex: b.pos, text: '−30', tone: 'hit' }]);
    expect(forecast).toHaveBeenCalledTimes(3);
    expect(MAX_TAGS).toBeLessThanOrEqual(12);
  });
});
