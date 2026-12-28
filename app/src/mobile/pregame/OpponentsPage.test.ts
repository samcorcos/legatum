import { describe, expect, it } from 'vitest';
import { newLobby, setMapSize, setSlot, addSlot, removeSlot } from '../../lobby';
import { opponentsSummary, resolveOpponentModal } from './OpponentsPage';

describe('opponentsSummary', () => {
  it('formats all-random lobbies at 1, 5, and 7 opponents', () => {
    let lobby = newLobby('solo', '12345');
    // default solo lobby is 6 empires (5 opponents)
    expect(opponentsSummary(lobby)).toBe('5 random peoples');

    // trim down to 1 opponent (2 empires)
    while (lobby.slots.length > 2) lobby = removeSlot(lobby, lobby.slots.length - 1);
    expect(opponentsSummary(lobby)).toBe('1 random people');

    // grow to 7 opponents (8 empires)
    while (lobby.slots.length < 8) lobby = addSlot(lobby);
    expect(opponentsSummary(lobby)).toBe('7 random peoples');
  });

  it('formats mixed and all-named opponent lobbies', () => {
    let lobby = newLobby('solo', '12345');
    lobby = setSlot(lobby, 1, { faction: 'Sparta' });
    expect(opponentsSummary(lobby)).toBe('Sparta and 4 random');

    lobby = setSlot(lobby, 2, { faction: 'Rome' });
    expect(opponentsSummary(lobby)).toBe('Sparta, Rome and 3 random');

    while (lobby.slots.length > 3) lobby = removeSlot(lobby, lobby.slots.length - 1);
    expect(opponentsSummary(lobby)).toBe('Sparta and Rome');

    lobby = removeSlot(lobby, 2);
    expect(opponentsSummary(lobby)).toBe('Sparta');
  });

  it('appends team count when teams are shared and follows map size snapping', () => {
    let lobby = newLobby('solo', '12345');
    lobby = setSlot(lobby, 1, { faction: 'Sparta', team: 0 });
    expect(opponentsSummary(lobby)).toBe('Sparta and 4 random · 5 teams');

    lobby = setMapSize(lobby, 'Small');
    // Small snaps 6 empires down to 4 empires (3 opponents: Sparta + 2 random), 3 teams (you+Sparta, opp2, opp3)
    expect(opponentsSummary(lobby)).toBe('Sparta and 2 random · 3 teams');
  });
});

describe('resolveOpponentModal', () => {
  it('guards teamFor and faction seat indices against out-of-bounds slots and disabled teams', () => {
    expect(resolveOpponentModal({ kind: 'team', seat: 2 }, 4, true)).toEqual({ kind: 'team', seat: 2 });
    expect(resolveOpponentModal({ kind: 'team', seat: 4 }, 4, true)).toEqual({ kind: 'none' });
    expect(resolveOpponentModal({ kind: 'team', seat: -1 }, 4, true)).toEqual({ kind: 'none' });
    expect(resolveOpponentModal({ kind: 'team', seat: 1 }, 4, false)).toEqual({ kind: 'none' });
    expect(resolveOpponentModal({ kind: 'faction', seat: 3 }, 4, false)).toEqual({ kind: 'faction', seat: 3 });
    expect(resolveOpponentModal({ kind: 'faction', seat: 4 }, 4, false)).toEqual({ kind: 'none' });
  });
});
