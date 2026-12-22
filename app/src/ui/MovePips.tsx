import { bonusWords, maybeRailwayWords, moveCount, type MoveBonus } from '../moveWords';
import './movePips.css';

/** Above this many moves the pips stop being countable at a glance, so the number shows instead. */
export const MAX_MOVE_PIPS = 8;

/**
 * A unit's moves for the coming turn as pips: one filled lozenge per move of its full allowance, and a
 * solid gilt lozenge for each move a start-of-turn bonus adds (a road, a railway or the Coast). The
 * exact count and the bonus's source are the accessible name.
 */
export function MovePips({ moves, max, bonus, className }: { moves: number; max: number; bonus: MoveBonus; className?: string }) {
  const extra = bonus ? Math.max(0, moves - max) : 0;
  const base = Math.min(moves, max);
  const label = bonus === 'maybeRailway' ? `${moveCount(moves)}, ${maybeRailwayWords(moves)}` : extra ? `${moveCount(moves)}, including ${extra} ${bonusWords(bonus!)}` : moveCount(moves);
  if (base + extra > MAX_MOVE_PIPS) return <b className={className} aria-label={label}>{moves}</b>;
  return <span className={`move-pips${className ? ` ${className}` : ''}`} role="img" aria-label={label}>
    {Array.from({ length: base }, (_, i) => <i key={i} className="on" />)}
    {Array.from({ length: extra }, (_, i) => <i key={`b${i}`} className="bonus" />)}
  </span>;
}
