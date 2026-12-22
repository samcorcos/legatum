// A unit's moves for the coming turn in words, shared by the desktop unit panel and the phone's tray and unit page.

/** Where a unit's start-of-turn bonus moves come from (`moveBonusSource` in path.ts). */
export type MoveBonus = 'road' | 'railway' | 'coast' | null;

/** "from starting on a road" and the like: the source of the bonus moves, in words. */
export function bonusWords(bonus: Exclude<MoveBonus, null>): string {
  return bonus === 'coast' ? 'from starting on the coast' : `from starting on a ${bonus}`;
}

/** "1 move", "3 moves". */
export const moveCount = (moves: number) => `${moves} ${moves === 1 ? 'move' : 'moves'}`;

/** "Moves this turn: 4, including 2 from starting on a railway." / "Moves this turn: 2." */
export function movesSentence(moves: number, max: number, bonus: MoveBonus): string {
  const extra = Math.max(0, moves - max);
  return extra && bonus ? `Moves this turn: ${moves}, including ${extra} ${bonusWords(bonus)}.` : `Moves this turn: ${moves}.`;
}

/** The phone's moves tip: "1 of 2 moves this turn.", or the sentence naming the bonus when a unit has more than its own moves. */
export function movesTip(moves: number, max: number, bonus: MoveBonus): string {
  return moves > max ? movesSentence(moves, max, bonus) : `${moves} of ${max} moves this turn.`;
}
