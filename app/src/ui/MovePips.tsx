import './movePips.css';

/** Above this many moves the pips stop being countable at a glance, so the number shows instead. */
export const MAX_MOVE_PIPS = 8;

/**
 * A unit's moves for the coming turn as pips: one per move of its full allowance, filled for the
 * moves it has; moves a road adds past the allowance are extra pips in a lighter tint. The exact
 * count is the accessible name (and the parent hover's text).
 */
export function MovePips({ moves, max, className }: { moves: number; max: number; className?: string }) {
  const road = Math.max(0, moves - max);
  const label = road ? `${moves} moves: ${max} plus ${road} from the road` : `${moves} of ${max} moves`;
  if (max + road > MAX_MOVE_PIPS) return <b className={className} aria-label={label}>{moves}/{max}</b>;
  return <span className={`move-pips${className ? ` ${className}` : ''}`} role="img" aria-label={label}>
    {Array.from({ length: max }, (_, i) => <i key={i} className={i < moves ? 'on' : undefined} />)}
    {Array.from({ length: road }, (_, i) => <i key={`r${i}`} className="road" />)}
  </span>;
}
