import { CrestMedallion } from '../brand/ornaments';
import { EmpireCrest } from '../ui/vpParts';
import type { TrackPiece, TrackSpace } from './scoreCheckCards';

/**
 * The crests on one space of the score track (the Age score check and the VP takeover). Each score stands on its own
 * rows, so a tag ("6/10") never covers another score's crests. `prefix` names the screen's classes (`sc`, `vp`).
 */
export function TrackPile({ space, prefix, size, ours }: { space: TrackSpace; prefix: 'sc' | 'vp'; size: number; ours?: (p: TrackPiece) => boolean }) {
  const groups: TrackPiece[][] = [];
  for (const p of space.pieces) {
    const last = groups.at(-1)?.[0];
    if (last && last.target === p.target && last.vp === p.vp) groups.at(-1)!.push(p); else groups.push([p]);
  }
  const n = space.pieces.length;
  return <span className={`track-pile ${prefix}-pieces${n >= 3 ? ' some' : ''}${n >= 4 ? ' crowd' : ''}`}>
    {groups.map((g) => <span key={g[0]!.id} className="track-group">
      {g.map((p) => <span key={p.id} className={`track-piece ${prefix}-piece${p.isMine ? ' mine' : ''}${ours?.(p) ? ' ours' : ''}`} data-vp={space.vp} title={`${p.name}: ${p.vp} of ${p.target} VP`}>
        {p.unmet ? <EmpireCrest e={{ faction: p.faction, ink: p.color, unmet: true }} size={size} /> : <CrestMedallion faction={p.faction} color={p.color} size={size} />}</span>)}
      {g.at(-1)!.tag && <small className="track-tag">{g.at(-1)!.tag}</small>}
    </span>)}
  </span>;
}
