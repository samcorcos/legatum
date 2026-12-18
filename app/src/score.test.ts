import { describe, expect, it } from 'vitest';
import { RULES } from './data';
import { blitzRuleLines, isScoreGame, myScoreRow, ordinal, partLabel, playerScore, scoreChip, scoreLines, teamScores } from './score';
import type { PlayerPublic, ScorePart } from './types';

const parts = (c: number, b: number, t: number, z: number, v: number): [ScorePart, number, number][] => {
  const s = RULES.blitz.score;
  return [['Cities', c, c * s.Cities], ['Buildings', b, b * s.Buildings], ['Technologies', t, t * s.Technologies], ['Citizens', z, z * s.Citizens], ['Vp', v, v * s.Vp]];
};
const player = (id: number, team: number, score: PlayerPublic['score'], over: Partial<PlayerPublic> = {}) =>
  ({ id, team, name: `P${id}`, faction: 'Sparta', alive: true, vp: score?.find((x) => x[0] === 'Vp')?.[1] ?? 0, score, ...over }) as PlayerPublic;
const view = (players: PlayerPublic[], me = 0) => ({
  players, team: players[me]!.team,
  standings: [...new Set(players.map((p) => p.team))].map((team) => ({ team, members: players.filter((p) => p.team === team).map((p) => p.id), vp: players.filter((p) => p.team === team).reduce((n, p) => n + p.vp, 0), target: 10 })),
}) as never;

describe('score helpers', () => {
  it('knows a score game from a standard one', () => {
    expect(isScoreGame({ players: [player(0, 0, undefined)] })).toBe(false);
    expect(isScoreGame({ players: [player(0, 0, [])] })).toBe(false);
    expect(isScoreGame({ players: [player(0, 0, parts(1, 0, 0, 0, 0))] })).toBe(true);
  });

  it('sums an empire from its points and a team from its members', () => {
    expect(playerScore(player(0, 0, parts(4, 9, 14, 19, 1)))).toBe(400 + 450 + 560 + 190 + 100);
    expect(playerScore(player(0, 0, undefined))).toBe(0);
    const lines = scoreLines([player(0, 0, parts(1, 2, 3, 4, 0)), player(1, 0, parts(1, 0, 0, 1, 1))]);
    expect(lines.map((l) => l.count)).toEqual([2, 2, 3, 5, 1]);
    expect(lines.map((l) => l.label)).toEqual(['2 cities', '2 buildings', '3 technologies', '5 citizens', '1 VP']);
  });

  it('ranks teams best first with the engine tie-break, a dead team last, and finds mine', () => {
    const players = [
      player(0, 0, parts(2, 0, 0, 0, 0)),
      player(1, 1, parts(1, 0, 0, 0, 1)),
      player(2, 2, parts(5, 5, 5, 5, 0), { alive: false }),
      player(3, 3, parts(3, 0, 0, 0, 0)),
      player(4, 4, parts(0, 0, 0, 0, 0)),
    ];
    const rows = teamScores(view(players));
    expect(rows.map((r) => r.team)).toEqual([3, 1, 0, 4, 2]);
    expect(rows.map((r) => r.rank)).toEqual([1, 2, 3, 4, 5]);
    expect(myScoreRow(rows)?.team).toBe(0);
    expect(rows.at(-1)?.alive).toBe(false);
  });

  it('shares a rank only when every tie-break matches', () => {
    const rows = teamScores(view([player(0, 0, parts(1, 0, 0, 0, 0)), player(1, 1, parts(1, 0, 0, 0, 0))]));
    expect(rows.map((r) => r.rank)).toEqual([1, 1]);
  });

  it('words', () => {
    expect(partLabel('Cities', 1)).toBe('1 city');
    expect(ordinal(2)).toBe('2nd');
    expect(ordinal(11)).toBe('11th');
    expect(scoreChip({ score: 1240, rank: 2 })).toBe('1,240 · 2nd');
  });

  it('writes the four Blitz sentences from the rules file', () => {
    const lines = blitzRuleLines();
    expect(lines).toHaveLength(4);
    expect(lines[0]).toContain(`turn ${RULES.blitz.turnLimit}`);
    expect(lines[2]).toContain(`${RULES.blitz.startSettlers} extra Settlers`);
  });
});
