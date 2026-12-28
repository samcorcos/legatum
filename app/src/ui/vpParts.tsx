// The shared pieces of the victory UI: the wax VP seal, an empire's control marker and the empty
// socket, an Age's card as a list, and the progress meter. The Score ledger and the score check use them.
import type { CSSProperties } from 'react';
import { Icon } from './bits';
import { CrestMedallion } from '../brand/ornaments';
import { ERA_COUNT } from '../data';
import { eraName } from './eraResearch';
import { ageCards, cardAsk, nextPriceLine, payLabel, scoredCard, vpWords } from '../ageCards';
import { VpHex, progressWords } from './ageCard/AgeCardFace';
import { useAgePay } from './ageCard/payDialog';
import { upperFirst } from '../plural';
import { withThe } from '../resources';
import { useGame } from '../store';
import { type EraObjective, type Progress, type Source, type VpEmpire, type VpModel } from '../vpModel';
import type { ObjectiveFamily } from '../types';
import { Fill } from './settle';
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

export const FAMILY_ICON: Record<ObjectiveFamily, string> = { Pay: 'yield-gold', Fight: 'unit-spearman' };

/** An Age's card in the ledger: its name and worth, the rule at today's price, where you stand on it, and who has scored the Age with it. */
function EraObjectiveRow({ model, o, scored, era }: { model: VpModel; o: EraObjective; scored: boolean; era: number }) {
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  const observing = useGame((s) => s.observer.active);
  const openPay = useAgePay((s) => s.open);
  const by = o.scorers.map((id) => model.empires.find((e) => e.id === id)).filter((e): e is VpEmpire => !!e);
  const me = model.empires.find((e) => e.isMe);
  const mineDone = !observing && o.scorers.includes(model.me);
  // An Age you scored with another card has nothing left to count on this one.
  const idle = !observing && scored && !mineDone;
  // The card as the sidebar shows it (a real game has one card per Age, in slot 0).
  const card = view && !observing && !idle ? ageCards(view, orders ?? [], errors ?? []).find((c) => c.era === era && c.slot === o.slot) : undefined;
  const have = o.mine;
  const count = card && card.status !== 'scored' ? progressWords(card) : null;
  const status = !card || card.status === 'scored' ? null
    : card.status === 'ready' ? 'You can pay this now'
    : card.status === 'queued' ? card.price?.price === 'Food' ? 'Payment starts when the turn ends' : 'Paid when the turn ends'
    : card.status === 'met' ? 'Met: scores when the turn ends'
    : card.status === 'paying' ? card.price?.price === 'Food' ? "Your surplus Food is going to it; your cities don't grow" : 'Your Science is going to it; research waits'
    : card.blocker ? `${card.blocker}.` : null;
  const next = card ? nextPriceLine(card) : null;
  const turn = mineDone && view ? scoredCard(view, era)?.turn : undefined;
  return <li className={`vh-obj fam-${o.family.toLowerCase()}${mineDone ? ' mine' : ''}${by.length && !mineDone ? ' theirs' : ''}${idle ? ' idle' : ''}`} data-objective={o.slot} data-status={card?.status}>
    <span className="vh-obj-fam"><Icon name={FAMILY_ICON[o.family]} size={11} />{o.name} · {vpWords(o.vp)}</span>
    <span className="vh-obj-text">{card?.rule ?? cardAsk(o.text, o.kind)}</span>
    {count && have && card && <Meter p={{ value: card.current, target: card.target, label: count }} color={me?.ink} subject={`${era} ${o.slot}`} />}
    {card && card.status !== 'scored' && card.facts.map((f) => <span key={f} className="vh-obj-note">{f}</span>)}
    {status && <span className="vh-obj-note">{status}</span>}
    {next && <span className="vh-obj-note cost">{next}</span>}
    {card?.status === 'ready' && view && !view.finished && !observing && <button type="button" className="agc-pay vh-obj-pay" onClick={() => openPay(era)}><VpHex vp={card.vp} /><span>{payLabel(card)}</span></button>}
    <span className="vh-obj-by">
      {by.length ? by.map((e) => <Marker key={e.id} e={e} size={15} title={`${subjectOf(e)} scored this Age with it`} />) : <Socket size={15} />}
      <small>{mineDone && turn !== undefined ? `Scored on turn ${turn} with this` : by.length ? 'Scored with this' : 'Nobody yet'}</small>
    </span>
  </li>;
}

/** An Age's card as a list (one card, shown full width); the card and the sheet both render it. */
export function EraObjectives({ model, s }: { model: VpModel; s: Source }) {
  const e = s.era;
  if (!e) return null;
  return <ul className="vh-objs single" aria-label={`${s.name}: card`}>
    {e.objectives.map((o) => <EraObjectiveRow key={o.slot} model={model} o={o} scored={e.myScored} era={e.era} />)}
    {e.era === Math.max(...model.eras.map((x) => x.era?.era ?? 0)) && e.era < ERA_COUNT && <li className="vh-obj-next">The next Age begins when any empire enters the {eraName(e.era)} era. Its card stays hidden until then, and every open card’s price rises.</li>}
  </ul>;
}

/** A goal of one step has nothing to measure: its words stand alone. */
export function Meter({ p, color, subject }: { p: Progress; color?: string; subject?: string | number }) {
  return <div className="vh-meter" style={css({ '--oi': color ?? 'var(--ink-2)' })}>
    {p.target > 1 && <span className="vh-meter-bar" role="progressbar" aria-label={p.label} aria-valuemin={0} aria-valuemax={p.target} aria-valuenow={Math.min(p.value, p.target)}><Fill as="i" subject={subject} share={Math.min(1, p.value / Math.max(1, p.target))} /></span>}
    <span className="vh-meter-label">{p.label}</span>
  </div>;
}
