// A unit's moves for the coming turn in words, shared by the desktop unit panel and the phone's tray and unit page.

import { RAILWAY_MOVES, ROAD_MOVES } from './data';

/** Where a unit's start-of-turn bonus moves come from (`moveBonusSource` in path.ts). `maybeRailway`: a rival's unit on a
 * road, when some empires know Railways and the viewer can't tell whether this one does. */
export type MoveBonus = 'road' | 'railway' | 'maybeRailway' | 'coast' | null;

/** "from starting on a road" and the like: the source of the bonus moves, in words. */
export function bonusWords(bonus: Exclude<MoveBonus, null>): string {
  return bonus === 'coast' ? 'from starting on the coast' : `from starting on a ${bonus === 'maybeRailway' ? 'road' : bonus}`;
}

/** "1 move", "3 moves". */
export const moveCount = (moves: number) => `${moves} ${moves === 1 ? 'move' : 'moves'}`;

/** "or 4 if its empire knows Railways": a rival on a road whose Railways the viewer can't tell. */
export const maybeRailwayWords = (moves: number) => `or ${moves + RAILWAY_MOVES - ROAD_MOVES} if its empire knows Railways`;

/** "Moves this turn: 4, including 2 from starting on a railway." / "Moves this turn: 2." / "Moves this turn: 3, or 4 if its empire knows Railways." */
export function movesSentence(moves: number, max: number, bonus: MoveBonus): string {
  if (bonus === 'maybeRailway') return `Moves this turn: ${moves}, ${maybeRailwayWords(moves)}.`;
  const extra = Math.max(0, moves - max);
  return extra && bonus ? `Moves this turn: ${moves}, including ${extra} ${bonusWords(bonus)}.` : `Moves this turn: ${moves}.`;
}

/** The phone's moves tip: "1 of 2 moves this turn.", or the sentence naming the bonus when a unit has more than its own moves. */
export function movesTip(moves: number, max: number, bonus: MoveBonus): string {
  return moves > max ? movesSentence(moves, max, bonus) : `${moves} of ${max} moves this turn.`;
}
