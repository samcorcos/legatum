// "Where to build this" (user, 2026-10-17): the question "which of my cities builds this fastest?" answered where the
// item is chosen, so nobody opens every city to compare. One line says the fastest city and its turns; a small list
// shows every city with its turns (progress already made counted), why one can't build it yet, and Build here / Queue
// here. The turns are the core's own (`whereToBuild.ts` picks them from the view; nothing is forecast here).
import { useMemo, useState, type ReactNode } from 'react';
import { useGame } from '../store';
import { isGreatWork, itemKey, itemName } from '../data';
import { saysEveryRow, showsWhereToBuild, siteOffers, turnsWord, whereOrders, whereSummary, whereToBuild, type BuildSite, type WhereToBuild as Where } from '../whereToBuild';
import type { ProductionItem } from '../types';
import { feel } from '../feel';
import { progressWord } from './productionChoices';
import './whereToBuild.css';

/** The sites of one item for the viewer, from the live view and the orders given this turn. */
function useWhereToBuild(item: ProductionItem): Where | null {
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  const key = itemKey(item);
  return useMemo(() => (view ? whereToBuild(view, item, orders ?? [], errors) : null), [view, orders, errors, key]);
}

function siteNote(s: BuildSite, cost: number): ReactNode {
  if (s.state === 'blocked' || s.state === 'elsewhere') return <span className="wtb-reason">{s.reason}</span>;
  if (s.short) return <><span className="wtb-bit wtb-reason">{s.reason}</span><span className="wtb-bit wtb-sub">queued #{s.position}</span></>;
  const parts: ReactNode[] = [];
  parts.push(s.waits ? <span key="t" className="wtb-turns none">Waits for the Royal Tomb</span> : s.turns === null ? <span key="t" className="wtb-turns none">No output</span> : <b key="t" className="wtb-turns">{turnsWord(s.turns)}</b>);
  if (s.state === 'later') parts.push(<span key="s" className="wtb-sub">once researched</span>);
  else if (s.state === 'building' && !s.waits) parts.push(<span key="s" className="wtb-sub">{s.pending ? 'chosen, starts when the turn ends' : 'building it now'}</span>);
  // A choice made this turn sits at the head of a stopped city's queue; the build it was already making is not "queued".
  else if (s.state === 'queued' || s.pending) parts.push(<span key="s" className="wtb-sub">queued #{s.position}</span>);
  else if (s.stored > 0) parts.push(<span key="s" className="wtb-sub">{s.stored}/{cost} {progressWord(false, s.banked)}</span>);
  if (s.replaces) parts.push(<span key="r" className="wtb-sub" title={`${s.replaces} stops for now. Its progress is kept in this city and resumes when you build it again.`}>pauses {s.replaces}</span>);
  else if (s.idle && s.state === 'ready' && !s.waits) parts.push(<span key="i" className="wtb-sub">city is idle</span>);
  return <>{parts.map((p, i) => <span key={i} className="wtb-bit">{p}</span>)}</>;
}

/**
 * The line and the list. `here` is the city whose panel it sits in; `preview` is the read-only version for a
 * technology not yet researched (no buttons); `hideNone` drops the line when no city can build it; `onEdit` lets the panel keep the pointer's row in place when the
 * queue above it grows.
 */
export function WhereToBuild({ item, here, preview = false, onEdit, open, hideNone = false }: { item: ProductionItem; here?: number; preview?: boolean; onEdit?: (from: Element) => void; open?: boolean; hideNone?: boolean }) {
  const w = useWhereToBuild(item);
  const [listed, setListed] = useState(!!open);
  const editOrders = useGame((s) => s.editOrders);
  const finished = useGame((s) => !!s.views?.[s.seat]?.finished);
  const faction = useGame((s) => { const v = s.views?.[s.seat]; return v?.players.find((p) => p.id === v.me)?.faction; });
  if (!w || !showsWhereToBuild(w)) return null;
  // Short of its resource, the card above is greyed and already says why.
  const short = w.sites.some((s) => s.cityId === here && s.short);
  const summary = whereSummary(w, here, !short);
  // A greyed card already says why; "no city can build it" under it adds nothing.
  if ((hideNone || short) && summary.kind === 'none') return null;
  const name = itemName(item, faction);
  const needsTile = (item.kind === 'Building' || item.kind === 'Wonder') && (isGreatWork(item.building) || item.building === 'YamRelayStation');
  const edit = (site: BuildSite, mode: 'build' | 'queue', from: Element) => {
    onEdit?.(from);
    feel.select();
    editOrders((orders, view) => whereOrders(orders, view, site.cityId, item, mode), 'queue');
  };
  const goTo = (site: BuildSite) => useGame.getState().select({ kind: 'city', id: site.cityId }, true);
  return (
    <details className={`wtb ${summary.kind}`} data-testid="where-to-build" data-item={itemKey(item)} open={listed} onToggle={(e) => setListed(e.currentTarget.open)}>
      <summary>
        {/* Once the list is open and scrolled, its sticky head still says which item it is about. */}
        <span className="wtb-item">{name}</span>
        <span className="wtb-line" data-testid="where-line">{summary.text}</span>
        <span className="wtb-toggle">{listed ? 'Hide the list' : `Compare all ${w.sites.length} cities`}</span>
      </summary>
      <ul className="wtb-list" aria-label={`Where to build ${name}`}>
        {w.sites.map((s) => {
          const offers = siteOffers(w, s);
          const canAct = !preview && !finished && (offers.build || offers.queue);
          return (
            <li key={s.cityId} className={`wtb-row ${s.state}`} data-testid="wtb-row" data-city={s.cityId} data-state={s.state}>
              <span className="wtb-who">
                <button type="button" className="wtb-city" onClick={() => goTo(s)} title={`Go to ${s.name}`}>{s.name}</button>
                
              </span>
              <span className="wtb-what">{w.fastest && s.turns === w.fastest.turns && ['ready', 'building', 'queued', 'later'].includes(s.state) && <span className="wtb-tag">Fastest</span>}{siteNote(s, w.cost)}</span>
              {canAct && <span className="wtb-actions">
                {needsTile ? (
                  <button type="button" className="wtb-act" aria-label={`Choose tile in ${s.name}: ${name}`} onClick={() => goTo(s)}>Choose tile in {s.name}</button>
                ) : <>
                  {offers.build && <button type="button" className="wtb-act" aria-label={`Build here in ${s.name}: ${name}`} onClick={(e) => edit(s, 'build', e.currentTarget)}>Build here</button>}
                  {offers.queue && <button type="button" className="wtb-act" aria-label={`Queue here in ${s.name}: ${name}`} onClick={(e) => edit(s, 'queue', e.currentTarget)}>Queue here</button>}
                </>}
              </span>}
            </li>
          );
        })}
      </ul>
    </details>
  );
}

/** The read-only version for a hovercard: the line and the first few cities as plain text (a hovercard is never clicked). */
export function WhereToBuildLine({ item }: { item: ProductionItem }) {
  const w = useWhereToBuild(item);
  if (!w || !showsWhereToBuild(w)) return null;
  const summary = whereSummary(w);
  const shown = w.sites.slice(0, 4);
  return (
    <div className="uc-where" data-testid="uc-where">
      <div className="uc-vs">Where to build it</div>
      <p><b>{summary.text}</b></p>
      {!saysEveryRow(w, summary) && <ul>
        {shown.map((s) => <li key={s.cityId}>{s.name}: {s.turns !== null ? turnsWord(s.turns) : s.waits ? 'waits for the Royal Tomb' : s.reason ?? 'No output'}</li>)}
        {w.sites.length > shown.length && <li>and {w.sites.length - shown.length} more</li>}
      </ul>}
    </div>
  );
}
