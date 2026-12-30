import { describe, expect, it } from 'vitest';
import { outcomeFor } from './gameOutcome';
import type { PlayerPublic, PlayerView } from './types';
import { buildTracks, type TeamTrack } from './vp';

const player = (id: number): PlayerPublic => ({ id, team: id, name: `P${id}`, faction: id === 0 ? 'Sparta' : 'Aztecs', alive: true, vp: 0, era: 1 }) as unknown as PlayerPublic;
const players = [player(0), player(1), player(2)];
const view = (winner: number) => ({
  players, team: 0, me: 0, turn: 40, turn_limit: 40, finished: true, winner,
  standings: players.map((p) => ({ team: p.team, members: [p.id], vp: 0, target: 10 })),
}) as unknown as PlayerView;
const track = (t: number, isMine = false) => ({ team: t, members: [players[t]!], label: players[t]!.faction === 'Sparta' ? 'Sparta' : 'Aztecs', vp: 0, target: 10, progress: 0, needed: 10, isMine, alive: true, rank: t + 1 }) as unknown as TeamTrack;

describe('where you finished', () => {
  const finish = (mine: [number, number], winner: [number, number], other: [number, number], gameWon = 'P1 held 10 of 10 VP for 10 turns') => {
    const v = { ...view(1), standings: [mine, winner, other].map(([vp, target], t) => ({ team: t, members: [t], vp, target })) } as unknown as PlayerView;
    return outcomeFor(v, buildTracks(v), { myId: 0, defeated: false, observer: false, holdTurns: 10, gameWon }).finish;
  };
  const capital = 'P1 holds the last capital';
  it('is behind the winner, however the winner won', () => {
    expect(finish([8, 10], [3, 10], [2, 10], capital)).toBe('You finished 2nd.');
    expect(finish([5, 10], [5, 10], [2, 10], capital)).toBe('You finished 2nd.');
  });
  it('is a tie only at the same place, not at the same VP toward another target', () => {
    expect(finish([5, 10], [12, 10], [5, 20])).toBe('You finished 2nd, 7 VP short.');
    expect(finish([5, 10], [12, 10], [5, 10])).toBe('You finished tied for 2nd, 7 VP short.');
    expect(finish([11, 20], [12, 10], [6, 10])).toBe('You finished 3rd.');
  });
  it('gives the gap only when VP toward the same target decided the game', () => {
    expect(finish([5, 10], [12, 10], [2, 10])).toBe('You finished 2nd, 7 VP short.');
    expect(finish([5, 10], [12, 10], [2, 10], capital)).toBe('You finished 2nd.');
    expect(finish([5, 20], [12, 10], [2, 10])).toBe('You finished 2nd.');
  });
});

describe('a team that never fought a rival', () => {
  // [vp, alive, fought] for you, P1 and P2.
  const end = (teams: [number, boolean, boolean][], winner: number | null) => {
    const v = { ...view(winner as number), winner,
      players: players.map((p, t) => ({ ...p, faction: (['Sparta', 'Mongols', 'Aztecs'] as const)[t]!, alive: teams[t]![1] })),
      standings: teams.map(([vp, , fought], t) => ({ team: t, members: [t], vp, target: 10, fought })) } as unknown as PlayerView;
    const o = outcomeFor(v, buildTracks(v), { myId: 0, defeated: false, observer: false, holdTurns: 10, gameWon: winner === null ? undefined : 'P1 has the most VP (4) at the turn limit among teams that fought a rival' });
    return [o.title, o.reason, o.finish];
  };
  it('explains a loss with more VP than the winner', () => {
    expect(end([[7, true, false], [4, true, true], [2, true, true]], 1)).toEqual(['Defeat',
      'The Mongols had the most VP at the turn limit among teams that had fought a rival.', 'You finished 2nd. You never fought a rival, so you could not win.']);
    expect(end([[3, true, true], [4, true, true], [2, true, false]], 1)).toEqual(['Defeat', 'The Mongols had the most VP at the turn limit.', 'You finished 2nd, 1 VP short.']);
  });
  it('explains a draw', () => {
    expect(end([[7, true, false], [4, true, false], [2, false, true]], null)).toEqual(['Draw', 'No surviving team had fought a rival by the turn limit, so nobody wins.', 'You had 7 VP but never fought a rival, so you could not win.']);
    expect(end([[7, true, false], [4, false, true], [2, false, true]], null)).toEqual(['Draw', 'The last empire standing never fought a rival, so nobody wins.', 'You had 7 VP but never fought a rival, so you could not win.']);
    const tied = 'The leaders among teams that had fought a rival tied, so nobody wins.';
    expect(end([[4, true, true], [4, true, true], [7, true, false]], null)).toEqual(['Draw', tied, null]);
    expect(end([[7, true, false], [4, true, true], [4, true, true]], null)).toEqual(['Draw', tied, 'You had 7 VP but never fought a rival, so you could not win.']);
    expect(end([[1, true, false], [4, true, true], [4, true, true]], null)).toEqual(['Draw', 'No team prevailed.', null]);
  });
});

describe('a game the players ended themselves', () => {
  const tracks = [track(0, true), track(1), track(2)];
  const ended = (winner: number | null, observer = false) => outcomeFor({ ...view(winner as number), ended_early: true } as PlayerView, tracks,
    { myId: observer ? null : 0, defeated: false, observer, holdTurns: 10 });
  it('is neither won, lost nor drawn', () => {
    expect(ended(null)).toMatchObject({ title: 'Game ended', tone: 'draw', reason: 'The game was ended before anyone won.', finish: null });
  });
  it('says who had won it before One more turn', () => {
    expect(ended(0)).toMatchObject({ title: 'Game ended', reason: 'You won this game, then played on.' });
    expect(ended(1).reason).toBe('The Aztecs won this game, then play went on.');
  });
});
