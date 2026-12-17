import { describe, expect, it } from 'vitest';
import { newLobby, setSlot, type Lobby } from './lobby';
import { seatLabel, seatName, sharedTeams, sheetTeams, teamCount, teamLabels, watchingAll } from './lobbySeats';

const solo = (): Lobby => newLobby('solo', '1');
const withTeams = (l: Lobby, teams: number[]): Lobby => ({ ...l, slots: l.slots.map((s, i) => ({ ...s, team: teams[i] ?? s.team })) });

describe('lobby seats', () => {
  it('a new game is everyone for themselves, played by you', () => {
    const l = solo();
    expect(sharedTeams(l)).toBe(false);
    expect(teamCount(l)).toBe(l.slots.length);
    expect(watchingAll(l)).toBe(false);
  });

  it('numbers teams 1, 2, 3 in order of first appearance, with no gaps', () => {
    const l = withTeams(solo(), [5, 2, 5, 9]);
    const label = teamLabels(l);
    expect([5, 2, 9].map(label)).toEqual([1, 2, 3]);
    expect(sharedTeams(l)).toBe(true);
  });

  it('names seats as you and opponents, or as empires while watching', () => {
    let l = solo();
    expect(seatName(l, 0)).toBe('your empire');
    expect(seatName(l, 2)).toBe('opponent 2');
    expect(seatLabel(l, 0)).toBe('Your');
    expect(seatLabel(l, 1)).toBe('Opponent 1');
    l = setSlot(l, 1, { faction: 'Sparta' });
    expect(seatName(l, 1)).toBe('Sparta');
    l = setSlot(l, 0, { kind: 'ai', faction: 'Random' });
    expect(watchingAll(l)).toBe(true);
    expect(seatName(l, 0)).toBe('empire 1');
    expect(seatLabel(l, 0)).toBe('Empire 1');
    expect(seatLabel(l, 2)).toBe('Empire 3');
  });

  it('offers a seat alone on its team only the teams in use; a shared seat also gets a new team', () => {
    const alone = solo();
    expect(sheetTeams(alone, 1).every((t) => !t.isNew)).toBe(true);
    expect(sheetTeams(alone, 1)).toHaveLength(alone.slots.length);
    const shared = withTeams(alone, alone.slots.map((_, i) => (i < 2 ? 0 : i)));
    const offered = sheetTeams(shared, 1);
    expect(offered.filter((t) => t.isNew)).toHaveLength(1);
    expect(offered.at(-1)!.isNew).toBe(true);
    expect(shared.slots.some((s) => s.team === offered.at(-1)!.team)).toBe(false);
  });
});
