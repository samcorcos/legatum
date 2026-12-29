import { describe, expect, it } from 'vitest';
import { outcomeFor, winReason } from './gameOutcome';
import { victorySuffix } from './victoryReason';
import { teamScores } from './score';
import type { PlayerPublic, PlayerView, ScorePart } from './types';
import { buildTracks, type TeamTrack } from './vp';

const parts = (points: number): [ScorePart, number, number][] => [['Cities', points / 100, points], ['Buildings', 0, 0], ['Technologies', 0, 0], ['Citizens', 0, 0], ['Vp', 0, 0]];
const player = (id: number, points: number): PlayerPublic => ({ id, team: id, name: `P${id}`, faction: id === 0 ? 'Sparta' : 'Aztecs', alive: true, vp: 0, score: parts(points), era: 1 }) as unknown as PlayerPublic;
const players = [player(0, 1000), player(1, 1200), player(2, 300)];
const view = (winner: number) => ({
  players, team: 0, me: 0, turn: 40, turn_limit: 40, finished: true, winner,
  standings: players.map((p) => ({ team: p.team, members: [p.id], vp: 0, target: 10 })),
}) as unknown as PlayerView;
const track = (t: number, isMine = false) => ({ team: t, members: [players[t]!], label: players[t]!.faction === 'Sparta' ? 'Sparta' : 'Aztecs', vp: 0, target: 10, progress: 0, needed: 10, isMine, alive: true, rank: t + 1 }) as unknown as TeamTrack;

describe('a score game ends on the highest score', () => {
  const tracks = [track(0, true), track(1), track(2)];
  it('words the win and formats the turn-report score with a thousands separator', () => {
    const reason = 'P1 has the highest score (2660) at the turn limit';
    expect(winReason(tracks[0]!, tracks, 10, reason, false, 40)).toBe('You had the highest score after turn 40.');
    expect(winReason(tracks[1]!, tracks, 10, reason, false, 40)).toBe('The Aztecs had the highest score after turn 40.');
    expect(victorySuffix(reason)).toBe(' with the highest score (2,660) at the turn limit');
  });

  it('tells a loser where they finished and by how many points', () => {
    const v = view(1);
    const o = outcomeFor(v, tracks, { myId: 0, defeated: false, observer: false, holdTurns: 10, gameWon: 'P1 has the highest score (1200) at the turn limit', scores: teamScores(v, { tracks }) });
    expect(o.reason).toBe('The Aztecs had the highest score after turn 40.');
    expect(o.finish).toBe('You finished 2nd, 200 points short.');
  });

  it('gives no gap in points when the score did not decide it', () => {
    const v = view(1);
    const finish = (gameWon: string) => outcomeFor(v, tracks, { myId: 0, defeated: false, observer: false, holdTurns: 10, gameWon, scores: teamScores(v, { tracks }) }).finish;
    expect(finish('P1 held 10 of 10 VP for 10 turns')).toBe('You finished 2nd.');
    expect(finish('P1 holds the last capital')).toBe('You finished 2nd.');
  });

  it('says tied when two teams share a score and every tie-break', () => {
    const tied = [player(0, 500), player(1, 900), player(2, 500)];
    const v = { ...view(1), players: tied } as PlayerView;
    const tiedTracks = tracks.map((t) => ({ ...t, members: [tied[t.team]!] }));
    const o = outcomeFor(v, tiedTracks, { myId: 0, defeated: false, observer: false, holdTurns: 10, gameWon: 'P1 has the highest score (900) at the turn limit', scores: teamScores(v, { tracks: tiedTracks }) });
    expect(o.finish).toBe('You finished tied for 2nd, 400 points short.');
  });

  it('leaves a standard game on VP', () => {
    const o = outcomeFor(view(1), tracks, { myId: 0, defeated: false, observer: false, holdTurns: 10 });
    expect(o.finish).not.toMatch(/points/);
  });
});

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
