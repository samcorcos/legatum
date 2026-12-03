// Inspect a technology, trace its core-exported prerequisites, then commit its research path.
import { Fragment, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { feel } from '../feel';
import { TECH_NAME, effectiveTurnLimit } from '../data';
import type { Faction, PlayerView, TechId, TechOption } from '../types';
import { eraName, eraNumeral, queueRemovalHint, queueThrough, queueSchedule, researchCatalog, tooFarReason, turnsText, type QueueSlot } from './eraResearch';
import { techCardUnlocks } from './techCardUnlocks';
import { unlockEntryArt } from '../unlockArt';
import { Icon } from './bits';
import { BenefitLedger, benefitLine } from './BenefitLedger';
import { Amount, Amounts } from './Amounts';
import type { AmountUnit } from './amountParts';
import { YIELD_LABEL } from './yieldKeys';
import { BreakdownTable } from './bits';
import { UnlockDetail } from './TechDetail';
import { techTreeLayout, treeMetrics, TREE_CARD_WIDTH as W, TREE_COLUMN_STEP } from './techTreeLayout';
import type { TechCardUnlock } from './techCardUnlocks';

/** Presentation-only grouping; all edges and legality come from the engine catalog. */
export function treeColumns(catalog: readonly TechOption[]): TechId[][] {
  return techTreeLayout(catalog).bands.map(b => b.techs);
}

/** What reaching a goal takes: the missing prerequisites and older foundations, then the goal. */
export function goalForecast(view: PlayerView, goal: TechId, _columns?: TechId[][]): { before: number; turns: number | null; arrival: number | null } {
  const r = view.research;
  const path = queueThrough(r, [], goal);
  const schedule = queueSchedule(r, path, view.economy.science_per_turn.total, view.turn);
  const end = schedule.at(-1);
  return { before: Math.max(0, path.length - 1), turns: end?.turns ?? null, arrival: end?.arrivalTurn ?? null };
}

interface Props {
  view: PlayerView;
  faction: Faction;
  queue: TechId[];
  schedule: QueueSlot[];
  goal: TechId | null;
  locked: boolean;
  /** The dialog is open: the tree scrolls to your era each time it opens, once it is laid out. */
  open?: boolean;
  /** True when the research queue has unsent edits waiting for Ready. */
  pending?: boolean;
  onResearchNow(t: TechId): void;
  /** A click on a card: queue it at the end, with every technology it waits for just before it.
   * With `first` (Shift+click) it and its path go to the front instead. */
  onQueue(t: TechId, first?: boolean): void;
  onRemove(t: TechId): void;
  onClearQueue?(): void;
  onGoal(t: TechId | null): void;
}

const duration = (turns: number | null) => turns === null ? 'Needs Science' : turnsText(turns);


/** The card's shortest wording; the side panel keeps the full line. */
const cardLine = (entry: TechCardUnlock) => benefitLine(entry)
  .replace(/^Can build (.+?) \((.+)\)$/, '$1 $2')
  .replace(/^.+? upgrade: (.+?) \((.+)\)$/, '$1 $2');

/** One line per benefit, all of them: a painting, the unlock's name and what it yields. */
function CardBenefit({ entry, faction }: { entry: TechCardUnlock; faction: Faction }) {
  // By density: the 64 px file at 1x, 128 px at 2x (`artWarm.ts` fetches both sets in the background).
  const art = unlockEntryArt(entry.unlock?.item, entry.label, entry.tech, faction, 64);
  const art2 = unlockEntryArt(entry.unlock?.item, entry.label, entry.tech, faction, 128);
  return <span className="tn-chip" data-kind={entry.kind}>
    {art && <img src={art} srcSet={`${art} 1x, ${art2 ?? art} 2x`} alt="" width={24} height={24} />}
    <span><Amounts text={cardLine(entry)} />{entry.yields.map(([k, v]) => <Fragment key={k}> <Amount n={v} sign={v > 0 ? '+' : undefined} unit={YIELD_LABEL[k] as AmountUnit} /></Fragment>)}</span>
  </span>;
}

const DETAILS_KEY = 'legatum.tech-tree-details.v1';
const readDetailsHidden = () => { try { return localStorage.getItem(DETAILS_KEY) === 'hidden'; } catch { return false; } };

export function TechTree({ view, faction, queue, schedule, goal, locked, open = true, pending = false, onResearchNow, onQueue, onRemove, onClearQueue, onGoal }: Props) {
  const r = view.research;
  const scroller = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLDivElement>(null);
  const [visibleHeight, setVisibleHeight] = useState(0);
  const [selected, select] = useState<TechId | null>(null);
  // The last refused click: the card shakes once and the side panel says why.
  const [refused, refuse] = useState<{ tech: TechId; count: number } | null>(null);
  // The card under the pointer: the toolbar says what a click on it would do, and its path shows its would-be order.
  const [hovered, hover] = useState<TechId | null>(null);
  // The side panel can be put away so another era fits; the choice is remembered.
  const [detailsHidden, setDetailsHidden] = useState(readDetailsHidden);
  const toggleDetails = () => setDetailsHidden((was) => { try { localStorage.setItem(DETAILS_KEY, was ? 'shown' : 'hidden'); } catch { /* storage blocked */ } return !was; });
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const measure = () => setVisibleHeight(innerWidth <= 700 ? -1 : el.clientHeight);
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const metrics = treeMetrics(Math.max(0, visibleHeight), visibleHeight < 0);
  const layout = useMemo(() => techTreeLayout(researchCatalog(r), metrics), [r.catalog, r.skipped, metrics.rowStep]);
  const { positions: pos, bands, links, width, height: total, cardHeight: H } = layout;
  const columns = bands.map(b => b.techs);
  const branching = r.catalog.every(t => t.prerequisites !== undefined);
  const focusEra = (era: number) => { if (scroller.current) scroller.current.scrollLeft = bands.find(b => b.era === era)?.x ?? 0; };
  const choice = selected && r.catalog.some((t) => t.tech === selected) ? selected : queue[0] ?? r.catalog.find((t) => t.researchable && !r.known.includes(t.tech))?.tech ?? r.catalog[0]?.tech;
  useLayoutEffect(() => {
    if (!open) { select(null); refuse(null); return; }
    const frame = requestAnimationFrame(() => {
      const el = scroller.current;
      if (!el) return;
      el.scrollLeft = bands.find(b => b.era === r.era)?.x ?? 0; el.scrollTop = 0;
      // The card the side panel describes is always in view, never behind the panel or past the edge.
      const at = choice ? pos.get(choice) : undefined;
      if (at && at.x + W + 24 > el.scrollLeft + el.clientWidth) el.scrollLeft = at.x + W + 24 - el.clientWidth;
    });
    return () => cancelAnimationFrame(frame);
  }, [open, r.era, layout]);
  // Every benefit stays on its card: a card whose list does not fit steps down to denser type.
  useLayoutEffect(() => {
    for (const card of canvas.current?.querySelectorAll<HTMLElement>('.tree-node') ?? []) {
      const list = card.querySelector<HTMLElement>('.tn-benefits');
      if (!list) continue;
      card.dataset.density = '';
      for (const step of ['dense', 'tight', 'packed']) {
        if (list.scrollHeight <= list.clientHeight + 1) break;
        card.dataset.density = step;
      }
    }
  });
  const option = r.catalog.find((t) => t.tech === choice);
  const unlock = r.unlocks.find((u) => u.tech === choice);
  const entries = choice ? techCardUnlocks(r, choice, faction) : [];
  const index = choice ? queue.indexOf(choice) : -1;
  const known = !!choice && r.known.includes(choice);
  const slot = schedule[index];
  const farReason = choice && !known && index < 0 ? tooFarReason(r, queue, choice) : null;
  const pathSchedule = choice && !known && index < 0 && !farReason ? queueSchedule(r, queueThrough(r, queue, choice), view.economy.science_per_turn.total, view.turn) : [];
  const forecast = goal && !r.known.includes(goal) ? goalForecast(view, goal, columns) : null;
  const highlighted = new Set<TechId>(choice ? [choice] : []);
  const trace = (id: TechId) => { for (const p of r.catalog.find(t => t.tech === id)?.prerequisites ?? []) if (!highlighted.has(p)) { highlighted.add(p); trace(p); } };
  if (choice) trace(choice);
  const directMissing = (option?.missing_prerequisites ?? []).filter(t => !r.known.includes(t));
  const foundationsMissing = (option?.missing_foundations ?? []).filter(t => !r.known.includes(t));
  // Civ-style: a click queues the technology with every technology it waits for, unless that reaches two eras ahead.
  // Shift+click puts it and its path first, as in Civ.
  const pick = (t: TechId, first = false) => {
    select(t);
    if (locked || r.known.includes(t) || (queue.includes(t) && !first)) { refuse(null); return; }
    if (tooFarReason(r, queue, t)) { refuse((was) => ({ tech: t, count: (was?.count ?? 0) + 1 })); feel.warning(); return; }
    refuse(null);
    onQueue(t, first); // Its order edit plays the queue feedback.
  };
  // What a click on the hovered card would do, previewed before it is committed.
  const hoverFar = hovered && !r.known.includes(hovered) && !queue.includes(hovered) ? tooFarReason(r, queue, hovered) : null;
  const hoverAdds = hovered && !locked && !hoverFar && !r.known.includes(hovered) && !queue.includes(hovered) ? queueThrough(r, queue, hovered).slice(queue.length) : [];
  const hoverArrival = hoverAdds.length ? queueSchedule(r, [...queue, ...hoverAdds], view.economy.science_per_turn.total, view.turn).at(-1)?.arrivalTurn : undefined;
  const preview = new Map<TechId, number>(hoverAdds.map((t, i) => [t, queue.length + i + 1]));
  const refusedReason = refused && !queue.includes(refused.tech) ? tooFarReason(r, queue, refused.tech) : null;
  const status = hoverFar ? <span className="tree-status-far">{hoverFar}</span>
    : hoverAdds.length ? <><b>Click to queue {hoverAdds.length === 1 ? TECH_NAME[hovered!] : `${hoverAdds.length} technologies`}</b>{hoverArrival ? ` (Turn ${hoverArrival})` : ''} · Shift+click to research first</>
    : hovered && !locked && queue.indexOf(hovered) > 0 ? <>Shift+click to research <b>{TECH_NAME[hovered]}</b> first{detailsHidden ? ' · Show details to remove it' : ''}</>
    : hovered && !locked && detailsHidden && queue[0] === hovered ? 'Show details to remove it from the queue'
    : detailsHidden && refusedReason ? <span className="tree-status-far">{refusedReason}</span>
    : null;
  return <div className="tech-tree" data-testid="tech-tree">
    <div className="tree-toolbar">
      <span data-testid="tree-status">{status ?? (queue.length ? <><b>Researching {TECH_NAME[queue[0]]}</b>{schedule[0]?.turns != null ? ` · ${turnsText(schedule[0].turns)}` : ''}{queue.length > 1 ? ` · ${queue.length - 1} more queued` : ''}{pending ? ' · Pending Ready' : ''}</> : 'Click a technology to queue it.')}</span>
      <nav aria-label="Browse eras"><button className="btn quiet" onClick={() => scroller.current?.scrollBy({ left: -TREE_COLUMN_STEP })} aria-label="Earlier eras">←</button><button className="btn quiet" onClick={() => focusEra(r.era)}>Your era</button><button className="btn quiet" onClick={() => scroller.current?.scrollBy({ left: TREE_COLUMN_STEP })} aria-label="Later eras">→</button></nav><button className="btn quiet tree-details-toggle" data-testid="tree-details-toggle" onClick={toggleDetails}>{detailsHidden ? 'Show details' : 'Hide details'}</button>
    </div>
    <div className={`tree-workspace${detailsHidden ? ' details-hidden' : ''}`}>
      <div className="tree-scroll" ref={scroller} tabIndex={0} aria-label="Technology tree, scroll horizontally to browse eras">
        <div className="tree-canvas" ref={canvas} data-size={H >= 110 ? 'roomy' : undefined} style={{ width, height: total }}>
          {bands.map(({ techs: col, era, x, width: eraWidth }) => <section key={era} className={`tree-era ${era === r.era ? 'current' : 'future'}`} data-era={era} style={{ left: x, width: eraWidth, height: total }}>
            <div className="tree-era-head"><b>{eraNumeral(era)} · {eraName(era)}</b><span>{col.filter(t => r.known.includes(t)).length}/{col.length} known{branching && era >= 2 ? ` · Needs all ${eraName(era - 2)} technologies` : branching ? ' · Follow the prerequisite lines' : era > r.era ? ` · After all ${eraName(era - 1)} technologies` : ''}</span></div>
          </section>)}
          <svg className={`tree-links${choice ? ' tracing' : ''}`} width={width} height={total} aria-hidden="true">{links.map(k => <path key={`${k.from}-${k.to}`} className={highlighted.has(k.from) && highlighted.has(k.to) ? 'selected-path' : ''} d={k.path} />)}</svg>
          {columns.flat().map((t) => {
            const at = pos.get(t)!;
            const opt = r.catalog.find((c) => c.tech === t)!;
            const done = r.known.includes(t), n = done ? -1 : queue.indexOf(t);
            const far = !done && n < 0 ? tooFarReason(r, queue, t) : null;
            const state = done ? 'known' : n === 0 ? 'researching' : n > 0 ? 'queued' : opt.researchable ? 'available' : far ? 'far' : 'locked';
            const benefits = techCardUnlocks(r, t, faction);
            const progress = Math.min(r.progress, opt.cost.total);
            const meta = done ? 'Researched' : n === 0 ? duration(schedule[0]?.turns ?? opt.turns) : n > 0 ? (schedule[n]?.arrivalTurn ? `Turn ${schedule[n].arrivalTurn}` : 'Needs Science') : opt.researchable ? duration(opt.turns) : `${opt.cost.total} Science`;
            const shake = refused?.tech === t, would = preview.get(t);
            return <button key={t} type="button" className={`tree-node ${state}${choice === t ? ' selected' : ''}${shake ? ` refused refused-${refused.count % 2}` : ''}${would ? ' previewed' : ''}`} style={{ left: at.x, top: at.y, width: W, height: H }} data-tech={t} data-state={state} data-enter-activates tabIndex={choice === t ? 0 : -1} aria-pressed={choice === t}
              title={far ?? undefined}
              aria-label={`${TECH_NAME[t]}. ${n >= 0 ? `Research order ${n + 1}` : done ? 'Researched' : far ? far : 'Click to queue, Shift+click to research first'}.`} onClick={(e) => pick(t, e.shiftKey)}
              onPointerEnter={(e) => { if (e.pointerType === 'mouse') hover(t); }} onPointerLeave={() => hover((was) => was === t ? null : was)} onKeyDown={(e) => {
              const axis = e.key === 'ArrowLeft' || e.key === 'ArrowRight' ? 'x' : e.key === 'ArrowUp' || e.key === 'ArrowDown' ? 'y' : null;
              if (!axis) return;
              e.preventDefault();
              const other = axis === 'x' ? 'y' : 'x', direction = e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 1;
              const next = [...pos].filter(([, p]) => (p[axis] - at[axis]) * direction > 0)
                .sort(([, a], [, b]) => Math.abs(a[axis] - at[axis]) + 4 * Math.abs(a[other] - at[other]) - Math.abs(b[axis] - at[axis]) - 4 * Math.abs(b[other] - at[other]))[0]?.[0];
              if (next) { select(next); refuse(null); scroller.current?.querySelector<HTMLButtonElement>(`[data-tech="${next}"]`)?.focus(); }
            }}>
              {n >= 0 && <span className="tn-badge" data-testid="tree-order-badge" aria-label={`Research order ${n + 1}`}>{n + 1}</span>}
              {would && <span className="tn-badge preview" data-testid="tree-preview-badge" aria-hidden="true">{would}</span>}
              <span className="tn-head"><b>{TECH_NAME[t]}</b><span className="tn-meta">{done && <Icon name="ui-check" size={12} />}{meta}</span></span>
              <span className="tn-benefits">{benefits.length ? benefits.map((b, i) => <CardBenefit key={i} entry={b} faction={faction} />) : <span className="tn-chip">No new unlocks</span>}</span>
              {n === 0 && <span className="tn-bar" role="progressbar" aria-label={`${TECH_NAME[t]} research progress`} aria-valuemin={0} aria-valuemax={opt.cost.total} aria-valuenow={progress}><i style={{ width: `${opt.cost.total ? progress / opt.cost.total * 100 : 0}%` }} /></span>}
            </button>;
          })}
        </div>
      </div>
      {choice && option && !detailsHidden && <aside className="tree-inspector" aria-label="Selected technology" data-tech={choice}>
        <div className="tree-detail-head"><span>{known ? 'Researched' : index === 0 ? 'Researching now · 1' : index > 0 ? `Research order · ${index + 1}` : option.researchable ? 'Available to research' : `${eraName(option.era)} era`}</span><h3>{TECH_NAME[choice]}</h3>
          {!known && <p>{option.cost.total} Science · {duration(slot?.turns ?? option.turns)}{!option.researchable && index < 0 ? ' once started' : ''}{slot?.arrivalTurn ? ` · Turn ${slot.arrivalTurn}` : pathSchedule.at(-1)?.arrivalTurn ? ` · Turn ${pathSchedule.at(-1)!.arrivalTurn} if queued now` : ''}</p>}
        </div>
        <div className="tree-detail-scroll">
          <h4>What you gain</h4><BenefitLedger entries={entries} faction={faction} />
          {!!directMissing.length && <section className="tree-requirements"><h4>Needs these technologies</h4><p>{directMissing.map(t => TECH_NAME[t]).join(', ')}</p></section>}
          {!!foundationsMissing.length && <details className="tree-requirements"><summary>Complete {foundationsMissing.length} older technologies</summary><p>{foundationsMissing.map(t => TECH_NAME[t]).join(', ')}</p></details>}
          {!known && <details><summary>Research cost</summary><BreakdownTable b={option.cost} title="Research cost" unit="Science" /><p>Forecasts use today’s Science and discounts. Stored Science carries over; at most one technology finishes per turn.</p></details>}
          {unlock && <details className="research-detail"><summary>Build and upgrade forecasts</summary><UnlockDetail view={view} unlock={unlock} turns={known ? null : slot ? slot.turns : option.researchable ? option.turns : pathSchedule.at(-1)?.turns ?? null} /></details>}
          {!!queue.length && <details className="tree-plan"><summary>Your research order · {queue.length}</summary><ol>{queue.map((t, i) => <li key={t}><button onClick={() => { select(t); refuse(null); focusEra(pos.get(t)?.era ?? r.era); }}>{TECH_NAME[t]}</button><small>{schedule[i]?.arrivalTurn ? `T${schedule[i].arrivalTurn}` : 'Needs Science'}</small></li>)}</ol>{onClearQueue && <button className="btn quiet" disabled={locked} aria-label="Clear research queue" onClick={onClearQueue}>Clear queue</button>}</details>}
          {goal && forecast && <div data-testid="tree-goal">Goal: {TECH_NAME[goal]}. {forecast.arrival === null ? 'Needs Science.' : forecast.arrival > effectiveTurnLimit(view.turn_limit) ? 'The game ends before you get there at your current Science.' : `About turn ${forecast.arrival}`}<button disabled={locked} className="btn quiet" onClick={() => onGoal(null)}>Clear goal</button></div>}
        </div>
        <div className="tree-action" aria-live="polite" data-enter-activates>
          {locked ? <p>Viewing only</p> : known ? <p>Already researched.</p> : index === 0 ? <><b>Researching · {duration(slot?.turns ?? option.turns)}</b><button className="btn quiet" title={queueRemovalHint(r, queue, choice)} onClick={() => onRemove(choice)} aria-label={`Remove ${TECH_NAME[choice]} from the queue`}>Remove from queue</button></>
            : index > 0 ? <>
              {option.researchable ? <button type="button" className="btn primary" data-primary-action data-tech={choice} data-testid="research-now" onClick={() => onResearchNow(choice)}>Research {TECH_NAME[choice]} now</button> : <b>Queued · {index + 1}</b>}
              <button className="btn quiet" title={queueRemovalHint(r, queue, choice)} onClick={() => onRemove(choice)} aria-label={`Remove ${TECH_NAME[choice]} from the queue`}>Remove from queue</button>
            </>
            : farReason ? <p className="tree-refusal" role="status" data-testid="tree-refusal">{farReason}</p>
            : <p>Click its card to queue it. Shift+click researches it first.</p>}
        </div>
      </aside>}
    </div>
    <div className="tree-note">{branching ? 'Click a technology to queue it with what it needs. Lines show prerequisites.' : 'Complete every technology in an era to advance.'}</div>
  </div>;
}
