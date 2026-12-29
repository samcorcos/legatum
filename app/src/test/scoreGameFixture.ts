// A finished Blitz game of four turns over any fixture view: seat 0 wins on score without ever holding a VP, and
// seat 2 falls on turn 2.
import type { Chronicle, PlayerView, ScorePart } from '../types';

export const SCORE_WIN = 'Ada has the highest score (900) at the turn limit';

/**
 * `drop`: this seat's score series misses its last turn (null: no seat has one). `reason`: how seat 0 won
 * (null: a draw).
 */
export function scoreGame(base: PlayerView, { drop, reason = SCORE_WIN }: { drop?: number | null; reason?: string | null } = {}): PlayerView {
  const scores = (id: number) => id === 0 ? [100, 300, 550, 900] : id === 2 ? [120, 0, 0, 0] : [200, 350, 500, 600 - id];
  const chronicle: Chronicle[] = [
    { kind: 'Eliminated', turn: 2, player: 2 },
    reason === null ? { kind: 'Drawn', turn: 4 } : { kind: 'Won', turn: 4, team: base.players[0]!.team, reason },
  ];
  return {
    ...base, turn: 5, turn_limit: 4, finished: true, winner: reason === null ? null : base.players[0]!.team,
    players: base.players.map((p) => ({ ...p, alive: p.id !== 2, score: [['Cities', 1, scores(p.id).at(-1)!]] as [ScorePart, number, number][] })),
    history: {
      first_turn: 1,
      empires: base.players.map((p) => ({
        vp: p.id === 0 ? [0, 0, 0, 0] : [0, 1, 1, 1], cities: [1, 1, 2, 2], population: [1, 2, 3, 4], science: [1, 2, 3, 4], gold: [10, 20, 30, 40],
        army: [5, 6, 7, 8], techs: [0, 1, 1, 2], era: [1, 1, 1, 1],
        ...(drop === null ? {} : { score: p.id === drop ? scores(p.id).slice(0, -1) : scores(p.id) }),
      })),
      chronicle,
    },
  };
}
