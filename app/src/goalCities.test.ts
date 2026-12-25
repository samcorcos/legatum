// A goal city's lines before and after you meet its empire (#2805): the kind of goal is public, the empire's name is not.
import { describe, expect, it } from 'vitest';
import { unseated } from './capitalMark';
import { goalCityCaptureLine, goalCityLine, goalCityName, tombSiteLine, type GoalCity } from './goalCities';
import type { PlayerView } from './types';

const players = [
  { id: 0, team: 0, faction: 'Celts' },
  { id: 1, team: 1, faction: 'Egypt' },
  { id: 2, team: 2, faction: 'Rome' },
];
const view = (met: number[], relations: unknown[] = []) => ({ me: 0, team: 0, players, diplomacy: { met, relations } }) as unknown as PlayerView;
const tomb: GoalCity = { kind: 'tomb', of: 1, holder: 1, city: 7, at: { q: 0, r: 0 } as GoalCity['at'], name: 'Memphis' };

describe('a goal city of an empire you have not met', () => {
  it('names nobody on the hover line, the planned tomb or the capture forecast', () => {
    const v = view([0]);
    expect(goalCityName(v, tomb)).toBe("An unknown empire's Royal Tomb");
    expect(goalCityLine(v, tomb)).toBe("An unknown empire's Royal Tomb: the empire holding it scores 2 VP. Take the city to take the points.");
    expect(tombSiteLine(v, tomb)).toBe("An unknown empire's Royal Tomb will stand here: 2 VP to whoever holds the city.");
    expect(goalCityCaptureLine(v, tomb, 2)).toBe("+2 VP while you hold Memphis: an unknown empire's Royal Tomb");
    for (const line of [goalCityLine(v, tomb), tombSiteLine(v, tomb), goalCityCaptureLine(v, tomb, 2)]) expect(line).not.toContain('Egypt');
  });

  it('hides an unmet holder of a goal whose empire you know', () => {
    const line = goalCityLine(view([0, 1]), { ...tomb, holder: 2 });
    expect(line).toBe("Egypt's Royal Tomb: the empire holding it scores 2 VP. Take the city to take the points.");
    expect(line).not.toContain('Rome');
  });

  it('names the empire once you have met it, are at War with it, or only watch', () => {
    const named = "Egypt's Royal Tomb: Egypt scores 2 VP while holding it. Take the city to take the points.";
    expect(goalCityLine(view([0, 1]), tomb)).toBe(named);
    expect(goalCityLine(view([0], [{ a: 0, b: 1, state: 'War', guarantee_until: 0 }]), tomb)).toBe(named);
    expect(goalCityLine(unseated(view([0])), tomb)).toBe("Egypt's Royal Tomb: Egypt scores 2 VP while holding it.");
  });

  it('gives a plural people its "the" when it holds the city (#2883)', () => {
    const v = { ...view([0, 1, 2]), players: players.map((p) => (p.id === 2 ? { ...p, faction: 'Mongols' } : p)) } as unknown as PlayerView;
    expect(goalCityLine(v, { ...tomb, holder: 2 })).toBe("Egypt's Royal Tomb: the Mongols score 2 VP while holding it. Take the city to take the points.");
  });
});
