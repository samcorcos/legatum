// The shared pieces of the victory UI: the wax VP seal, an empire's control marker and the empty
// socket. The Score ledger and the Victory race use them.
import type { CSSProperties } from 'react';
import { Icon } from './bits';
import { CrestMedallion } from '../brand/ornaments';
import { upperFirst } from '../plural';
import { withThe } from '../resources';
import type { VpEmpire } from '../vpModel';
import './vpParts.css';

const css = (v: Record<string, string | number>) => v as CSSProperties;

/** The empire's colours as CSS variables: `--oc` for fills and tints, `--oi` for outlines and bars on paper. */
export const empireVars = (e?: Pick<VpEmpire, 'color' | 'ink'>): CSSProperties => css({ '--oc': e?.color ?? 'var(--ink-2)', '--oi': e?.ink ?? 'var(--ink-2)' });

/** Who a tooltip's sentence is about: "You", "Rome", "The Mongols". */
export const subjectOf = (e: Pick<VpEmpire, 'isMe' | 'name'>): string => (e.isMe ? 'You' : upperFirst(withThe(e.name)));

/**
 * A small engraved pip track: `total` pips, the first `on` filled. `perRow` wraps it into rows.
 * The exact count is the accessible name (`label`). Used for the VP race and other small tallies.
 */
export function Pips({ on, total, label, perRow, ink, mine, className }: { on: number; total: number; label: string; perRow?: number; ink?: string; mine?: boolean; className?: string }) {
  const n = Math.max(1, total);
  const cols = perRow ?? n;
  return <span className={`vh-pips${mine ? ' mine' : ''}${className ? ` ${className}` : ''}`} role="img" aria-label={label}
    style={css({ '--cols': Math.min(cols, n), ...(ink ? { '--oi': ink } : {}) })}>
    {Array.from({ length: n }, (_, i) => <i key={i} className={i < on ? 'on' : undefined} />)}
  </span>;
}

/**
 * The VP race as a pip track: one pip per VP of the target, filled up to the empire's VP (the
 * ledger's track, used wherever the race is shown). `perRow` wraps it into rows (5 makes a solo
 * target of 10 read as two rows of five). The exact number is the accessible name.
 */
export function VpPips({ vp, target, ...rest }: { vp: number; target: number; perRow?: number; ink?: string; mine?: boolean; className?: string }) {
  return <Pips on={vp} total={target} label={`${vp} of ${target} VP`} {...rest} />;
}

/** The VP value as a small wax seal: "+2" over the VP mark. */
export function VpSeal({ vp, className }: { vp: number; className?: string }) {
  return <span className={`vh-seal ${className ?? ''}`} role="img" aria-label={`${vp} VP`}><b>+{vp}</b><Icon name="vp" size={8} /></span>;
}

/** An owner's control marker: their crest on a disc in their colour (TI4's control token). */
export function Marker({ e, size = 20, title }: { e: VpEmpire; size?: number; title?: string }) {
  return <span className={`vh-marker${e.isMine ? ' mine' : ''}`} style={{ ...(e.unmet ? {} : empireVars(e)), ['--ms' as string]: `${size}px` }} title={title ?? e.name}>
    <EmpireCrest e={e} size={size} />
  </span>;
}

/** An empire's crest, or a dashed "?" for one this seat has not met: its faction stays hidden. */
export function EmpireCrest({ e, size }: { e: Pick<VpEmpire, 'faction' | 'ink' | 'unmet'>; size: number }) {
  return e.unmet
    ? <span className="vh-unknown" style={{ ['--us' as string]: `${size}px` }} aria-hidden="true">?</span>
    : <CrestMedallion faction={e.faction} color={e.ink} size={size} />;
}

/** An empty socket: nobody's marker here yet. */
export function Socket({ size = 20, e }: { size?: number; e?: VpEmpire }) {
  // With an empire: its crest, faded until earned, so an empty circle is never ownerless.
  return <span className={`vh-socket${e ? ' owned' : ''}`} style={{ ...(e && !e.unmet ? empireVars(e) : {}), ['--ms' as string]: `${size}px` }} title={e ? `${e.name}: not yet` : undefined}>
    {e && <EmpireCrest e={e} size={Math.round(size * 0.8)} />}
  </span>;
}
