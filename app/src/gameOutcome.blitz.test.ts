import { describe, expect, it } from 'vitest';
import { canKeepPlaying, outcomeFor, winReason } from './gameOutcome';
import { victorySuffix } from './victoryReason';
import { teamScores } from './score';
import type { PlayerPublic, PlayerView, ScorePart } from './types';
import type { TeamTrack } from './vp';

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
    expect(winReason(tracks[1]!, tracks, 10, reason, false, 40)).toBe('Aztecs had the highest score after turn 40.');
    expect(victorySuffix(reason)).toBe(' with the highest score (2,660) at the turn limit');
  });

  it('tells a loser where they finished and by how many points', () => {
    const v = view(1);
    const o = outcomeFor(v, tracks, { myId: 0, defeated: false, observer: false, holdTurns: 10, gameWon: 'P1 has the highest score (1200) at the turn limit', scores: teamScores(v, { tracks }) });
    expect(o.reason).toBe('Aztecs had the highest score after turn 40.');
    expect(o.finish).toBe('You finished 2nd, 200 points short.');
  });

  it('says tied when two teams share a score and every tie-break', () => {
    const tied = [player(0, 500), player(1, 500), player(2, 100)];
    const v = { ...view(1), players: tied } as PlayerView;
    const tiedTracks = tracks.map((t) => ({ ...t, members: [tied[t.team]!] }));
    const o = outcomeFor(v, tiedTracks, { myId: 0, defeated: false, observer: false, holdTurns: 10, gameWon: 'P1 has the highest score (500) at the turn limit', scores: teamScores(v, { tracks: tiedTracks }) });
    expect(o.finish).toBe('You finished tied for 1st.');
  });

  it('leaves a standard game on VP', () => {
    const o = outcomeFor(view(1), tracks, { myId: 0, defeated: false, observer: false, holdTurns: 10 });
    expect(o.finish).not.toMatch(/points/);
  });
});

describe('Blitz ends on VP', () => {
  const tracks = [track(0, true), track(1), track(2)].map((t) => ({ ...t, vp: t.team === 1 ? 4 : 2, target: 4 }));
  it('words reaching the target and a tie broken by score', () => {
    expect(winReason(tracks[1]!, tracks, 1, 'P1 reached 4 of 4 VP', false, 30)).toBe('Aztecs reached 4 VP first.');
    expect(winReason(tracks[0]!, tracks, 1, 'P0 wins the tie on 2 VP with a score of 1840', false, 30)).toBe('You won the tie on 2 VP with the higher score: 1,840.');
    expect(winReason(tracks[1]!, tracks, 1, 'P1 has the most VP (3) at the turn limit', false, 30)).toBe('Aztecs had the most VP at the turn limit.');
  });

  it('offers One more turn after a loss or a draw, in Blitz only', () => {
    const client = { kind: 'wasm', continueAfterVictory: () => {} };
    const at = { observer: false, won: false, eliminated: false, hosting: false };
    const human = players.map((p, i) => ({ ...p, is_human: i === 0 }));
    const lost = { ...view(1), players: human } as PlayerView;
    const blitz = { ...lost, rule_experiments: { city_vp: true } } as PlayerView;
    expect(canKeepPlaying(blitz, client, at)).toBe(true);
    expect(canKeepPlaying({ ...blitz, winner: null }, client, at)).toBe(true);
    expect(canKeepPlaying(lost, client, at)).toBe(false);
    expect(canKeepPlaying(blitz, client, { ...at, eliminated: true })).toBe(false);
  });
});
