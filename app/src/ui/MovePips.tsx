import './movePips.css';

/** Above this many moves the pips stop being countable at a glance, so the number shows instead. */
export const MAX_MOVE_PIPS = 8;

/** Where a unit's start-of-turn bonus moves come from (`moveBonusSource` in path.ts). */
export type MoveBonus = 'road' | 'railway' | 'coast' | null;

/** "from starting on a road" and the like: the source of the bonus moves, in words. */
export function bonusWords(bonus: Exclude<MoveBonus, null>): string {
  return bonus === 'coast' ? 'from starting on the coast' : `from starting on a ${bonus}`;
}

/** "Moves this turn: 4, including 2 from starting on a railway." / "Moves this turn: 2." */
export function movesSentence(moves: number, max: number, bonus: MoveBonus): string {
  const extra = Math.max(0, moves - max);
  return extra && bonus ? `Moves this turn: ${moves}, including ${extra} ${bonusWords(bonus)}.` : `Moves this turn: ${moves}.`;
}

/**
 * A unit's moves for the coming turn as pips: one filled lozenge per move of its full allowance, and a
 * solid gilt lozenge for each move a start-of-turn bonus adds (a road, a railway or the Coast). The
 * exact count and the bonus's source are the accessible name.
 */
export function MovePips({ moves, max, bonus, className }: { moves: number; max: number; bonus: MoveBonus; className?: string }) {
  const extra = bonus ? Math.max(0, moves - max) : 0;
  const base = Math.min(moves, max);
  const label = extra ? `${moves} moves, including ${extra} ${bonusWords(bonus!)}` : `${moves} moves`;
  if (base + extra > MAX_MOVE_PIPS) return <b className={className} aria-label={label}>{moves}</b>;
  return <span className={`move-pips${className ? ` ${className}` : ''}`} role="img" aria-label={label}>
    {Array.from({ length: base }, (_, i) => <i key={i} className="on" />)}
    {Array.from({ length: extra }, (_, i) => <i key={`b${i}`} className="bonus" />)}
  </span>;
}
