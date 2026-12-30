// Small pieces the Race, empire, deal and offer screens share: a people's portrait (or the dashed "?" of an empire you
// have not met), the VP pip track, a relation tag, a treaty mark, the page's nav row and the queued-order line.
import { useEffect, useRef, type ReactNode } from 'react';
import { leaderPortraitUrl } from '../../../brand/ornaments';
import { feel } from '../../../feel';
import { upkeepNote, type TradeRow } from '../../../quickTrade';
import type { Faction, TreatyKind } from '../../../types';
import { Icon } from '../../../ui/index';
import { priceTag } from './raceRows';

export { useJustQueued } from '../../../useJustQueued';

/** A people's round painting; an empire you have not met is the dashed "?" disc, never its face. */
export function Portrait({ faction, unmet, size = 40, ring }: { faction?: Faction | null; unmet?: boolean; size?: number; ring?: string }) {
  const url = !unmet && faction ? leaderPortraitUrl(faction, size <= 56) : null;
  if (!url) return <span className="m-vr-unknown" style={{ width: size, height: size, fontSize: Math.round(size * 0.45) }} aria-hidden="true">?</span>;
  return <img className="m-vr-portrait" src={url} alt="" width={size} height={size} draggable={false} style={ring ? { boxShadow: `0 0 0 1.5px ${ring}` } : undefined} />;
}

/** VP as a track of squares, one per point of the target: filled in the empire's ink, yours gilt. The number is beside it. */
export function VpTrack({ vp, target, ink, mine }: { vp: number; target: number; ink?: string; mine?: boolean }) {
  const n = Math.max(target, vp);
  return <span className={`m-vr-pips${mine ? ' mine' : ''}`} style={ink && !mine ? { ['--pip' as string]: ink } : undefined} role="img" aria-label={`${vp} of ${target} VP`}>
    {Array.from({ length: n }, (_, i) => <i key={i} className={i < vp ? 'f' : undefined} />)}
  </span>;
}

/** Peace, War or Alliance as a small hairline tag right after a name; War is red. */
export function RelationTag({ kind, text }: { kind: 'war' | 'peace' | 'alliance'; text: string }) {
  return <span className={`m-vr-rel ${kind}`} data-relation={kind}>{text}</span>;
}

/** A treaty's mark, drawn in strokes: Peace a ring with a check, an Alliance two rings, War a red ring with a cross,
 * Open Borders a two-way arrow, Trade a balance. */
export function TreatyMark({ kind, size = 28 }: { kind: TreatyKind | 'War'; size?: number }) {
  const label = kind === 'OpenBorders' ? 'Open Borders' : kind;
  return <svg className={`m-vr-treaty ${kind.toLowerCase()}`} viewBox="0 0 24 24" width={size} height={size} role="img" aria-label={`${label} mark`}>
    {kind === 'Alliance' ? <><circle cx="9" cy="12" r="6.5" /><circle cx="15" cy="12" r="6.5" /></>
      : <circle cx="12" cy="12" r="9.5" />}
    {kind === 'Peace' && <path d="M8 12.3l2.6 2.6L16 9.4" />}
    {kind === 'War' && <path d="M8.5 8.5l7 7M15.5 8.5l-7 7" />}
    {kind === 'OpenBorders' && <path d="M6 10h11M14 7l3 3-3 3M18 14H7M10 11l-3 3 3 3" />}
    {kind === 'Trade' && <path d="M12 6.5v11M9 17.5h6M7 8.5h10M7 8.5l-2 4.5h4zM17 8.5l-2 4.5h4z" />}
  </svg>;
}

/** A full-screen page's nav row: back chevron left, serif title, optional figure at the right. */
export function PageNav({ title, onBack, side, backLabel = 'Back' }: { title: ReactNode; onBack: () => void; side?: ReactNode; backLabel?: string }) {
  return <header className="m-vr-nav">
    <button type="button" className="m-vr-back" aria-label={backLabel} onClick={() => { onBack(); feel.select(); }}>
      <Icon name="ui-chevron-down" size={20} className="m-chev-l" />
    </button>
    <h1>{title}</h1>
    {side && <span className="m-vr-side">{side}</span>}
  </header>;
}

/**
 * A queued diplomacy order's ready line: a green check, the order's name in bold, when it happens, and its own Cancel
 * (a second tap on the control that queued it never cancels). It takes focus when it has just replaced that control.
 * An order that will do nothing (`lapses`) has an alert mark instead of the check.
 */
export function QueuedLine({ name, children, onCancel, testId, focus = false, lapses = false }: { name: string; children?: ReactNode; onCancel: () => void; testId: string; focus?: boolean; lapses?: boolean }) {
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (focus) cancel.current?.focus({ preventScroll: true }); }, [focus]);
  return <p className="m-vr-queued" data-testid={testId}>
    <Icon name={lapses ? 'ui-alert' : 'ui-check'} size={14} className={`m-vr-check${lapses ? ' off' : ''}`} />
    <span><b>{name}</b>{children ? <>: {children}</> : null}</span>
    <button ref={cancel} type="button" className="m-link m-vr-cancel" onClick={() => { onCancel(); feel.select(); }}>Cancel</button>
  </p>;
}

/** A signed Gold figure from your side: green + for a gain, red − for a cost. */
export function GoldDelta({ n, suffix }: { n: number; suffix?: string }) {
  if (n === 0) return <span className="m-vr-free">Free</span>;
  return <b className={n > 0 ? 'm-pos' : 'm-neg'}>{n > 0 ? '+' : '−'}{Math.abs(n).toLocaleString('en-US')}<Icon name="yield-gold" size={13} className="m-vr-coin" /><span className="sr-only"> Gold</span>{suffix}</b>;
}

/** The small lines under a deal row: the war it brings you into, then the upkeep on top of a Gold price. */
export function DealNotes({ r }: { r: TradeRow }) {
  const upkeep = upkeepNote(r);
  return <>
    {r.joinWar ? <small>{r.joinWar}</small> : r.status === 'human' && <small>Make a deal to ask</small>}
    {r.settlesCities && <small>{r.settlesCities}</small>}
    {upkeep && <small className={r.gold ? 'm-neg' : undefined}>{upkeep}</small>}
  </>;
}

/** A Quick deals row's price from your side: signed Gold, "a turn" when all it costs is upkeep, else a word. */
export function DealPrice({ r }: { r: TradeRow }) {
  const tag = priceTag(r);
  if (tag.gold !== undefined) return <span className="m-vr-price"><GoldDelta n={tag.gold} suffix={tag.perTurn ? ' a turn' : undefined} /></span>;
  return <span className={`m-vr-price ${tag.tone}`}>{tag.text}</span>;
}
