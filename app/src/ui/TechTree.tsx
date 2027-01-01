// Inspect a technology, trace its core-exported prerequisites, then commit its research path.
import { Fragment, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { isIndustryMode } from '../industry';
import { techName, effectiveTurnLimit, itemKey } from '../data';
import { thousands } from '../score';
import type { Faction, PlayerView, TechId } from '../types';
import { eraName, eraNumeral, queueRemovalHint, queueThrough, queueSchedule, researchCatalog, arrivalText, techTurns, turnsText, type QueueSlot } from './eraResearch';
import { techCardLine, techCardUnlocks } from './techCardUnlocks';
import { unlockEntryArt } from '../unlockArt';
import { Icon } from './bits';
import { Pips } from './vpParts';
import { Tip } from './Tip';
import { useCoarsePointer } from './useCoarsePointer';
import { BenefitLedger } from './BenefitLedger';
import { Amount, Amounts } from './Amounts';
import type { AmountUnit } from './amountParts';
import { YIELD_LABEL } from './yieldKeys';
import { BreakdownTable } from './bits';
import { TECHNOLOGY_HISTORY } from '../technologyHistory';
import { IndiaForecastNote, UnlockDetail } from './TechDetail';
import { HistoryLink } from './WonderHistory';
import { techTreeLayout, treeMetrics, TREE_CARD_WIDTH as W, TREE_COLUMN_STEP } from './techTreeLayout';
import type { TechCardUnlock } from './techCardUnlocks';
import { techDiscountText } from './techDiscount';

/** What reaching a goal takes: the missing prerequisites and older foundations, then the goal. */
export function goalForecast(view: PlayerView, goal: TechId): { before: number; turns: number | null; arrival: number | null } {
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
  /** Every technology is known: nothing is left to choose, only to read. */
  complete?: boolean;
  /** Someone only watching: the empire isn't theirs, so no line says "your". */
  watching?: boolean;
  /** The dialog is open: the tree scrolls to your era each time it opens, once it is laid out. */
  open?: boolean;
  /** The technology to show, when Research was opened for one. */
  focus?: { tech: TechId } | null;
  /** True when the research queue has unsent edits waiting for Ready. */
  pending?: boolean;
  onResearchNow(t: TechId): void;
  /** Plain click on an unqueued card: replace the queue with this technology and its prerequisite path. */
  onReplace(t: TechId): void;
  /** Shift+click or the card's + button: append this technology and its unmet prerequisites to the queue. */
  onQueue(t: TechId): void;
  onRemove(t: TechId): void;
  onClearQueue?(): void;
  onGoal(t: TechId | null): void;
}

const duration = (turns: number | null) => turns === null ? 'Needs Science' : turnsText(turns);



/** One line per benefit, all of them: a painting, the unlock's name and what it yields. */
function CardBenefit({ entry, faction }: { entry: TechCardUnlock; faction: Faction }) {
  // By density: the 64 px file at 1x, 128 px at 2x (`artWarm.ts` fetches both sets in the background).
  const art = unlockEntryArt(entry.unlock?.item, entry.label, entry.tech, faction, 64);
  const art2 = unlockEntryArt(entry.unlock?.item, entry.label, entry.tech, faction, 128);
  return <span className="tn-chip" data-kind={entry.kind}>
    {art ? <img src={art} srcSet={`${art} 1x, ${art2 ?? art} 2x`} alt="" width={24} height={24} />
      : <span className="tn-chip-icon" aria-hidden="true"><Icon name={entry.icon} size={14} /></span>}
    <span><Amounts text={techCardLine(entry)} />{entry.yields.map(([k, v]) => <Fragment key={k}> <Amount n={v} sign={v > 0 ? '+' : undefined} unit={YIELD_LABEL[k] as AmountUnit} /></Fragment>)}</span>
  </span>;
}

const DETAILS_KEY = 'legatum.tech-tree-details.v1';
const readDetailsHidden = () => { try { return localStorage.getItem(DETAILS_KEY) === 'hidden'; } catch { return false; } };

type TechHover =
  | { kind: 'none' }
  | { kind: 'card'; tech: TechId }
  | { kind: 'append'; tech: TechId };

const NO_HOVER: TechHover = { kind: 'none' };

export function TechTree({ view, faction, queue, schedule, goal, locked, complete = false, watching = false, open = true, focus = null, pending = false, onResearchNow, onReplace, onQueue, onRemove, onClearQueue, onGoal }: Props) {
  const r = view.research;
  const industry = isIndustryMode(view);
  const tName = (tech: TechId) => techName(tech, industry);
  const scroller = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLDivElement>(null);
  const [visibleHeight, setVisibleHeight] = useState(0);
  const [selected, select] = useState<TechId | null>(null);
  // The card under the pointer: the toolbar says what a click on it would do, and its path shows its would-be order.
  const [hoverState, setHoverState] = useState<TechHover>(NO_HOVER);
  const hovered = hoverState.kind === 'none' ? null : hoverState.tech;
  const hoverAppend = hoverState.kind === 'append';
  const [shiftHeld, setShiftHeld] = useState(false);
  const touch = useCoarsePointer();
  // The side panel can be put away so another era fits; the choice is remembered.
  const [detailsHidden, setDetailsHidden] = useState(readDetailsHidden);
  const toggleDetails = () => setDetailsHidden((was) => { try { localStorage.setItem(DETAILS_KEY, was ? 'shown' : 'hidden'); } catch { /* storage blocked */ } return !was; });
  useEffect(() => {
    if (!open) { setShiftHeld(false); return; }
    const down = (e: KeyboardEvent) => { if (e.key === 'Shift') setShiftHeld(true); };
    const up = (e: KeyboardEvent) => { if (e.key === 'Shift') setShiftHeld(false); };
    const blur = () => setShiftHeld(false);
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    window.addEventListener('blur', blur);
    return () => { window.removeEventListener('keydown', down); window.removeEventListener('keyup', up); window.removeEventListener('blur', blur); };
  }, [open]);
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const measure = () => setVisibleHeight(el.clientHeight);
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const metrics = treeMetrics(visibleHeight);
  const layout = useMemo(() => techTreeLayout(researchCatalog(r), metrics, industry), [r.catalog, r.skipped, metrics.rowStep, industry]);
  const { positions: pos, bands, links, width, height: total, cardHeight: H } = layout;
  const columns = bands.map(b => b.techs);
  const branching = r.catalog.every(t => t.prerequisites !== undefined);
  const focusEra = (era: number) => {
    const el = scroller.current;
    if (!el) return;
    el.scrollLeft = bands.find(b => b.era === era)?.x ?? 0;
  };
  const choice = selected && r.catalog.some((t) => t.tech === selected) ? selected : queue[0] ?? r.catalog.find((t) => t.researchable && !r.known.includes(t.tech))?.tech ?? (complete ? bands.find((b) => b.era === r.era)?.techs[0] : r.catalog[0]?.tech);
  // The card the side panel describes is always in view, never behind the panel or past the edge.
  const showChoice = (tech = choice) => {
    const el = scroller.current, at = tech ? pos.get(tech) : undefined;
    if (!el || !at) return;
    if (at.x < el.scrollLeft) el.scrollLeft = at.x - 24;
    if (at.x + W + 24 > el.scrollLeft + el.clientWidth) el.scrollLeft = at.x + W + 24 - el.clientWidth;
    if (at.y + H + 8 > el.scrollTop + el.clientHeight) el.scrollTop = at.y + H + 8 - el.clientHeight;
  };
  // Bringing the panel back narrows the tree.
  useLayoutEffect(() => { if (!detailsHidden) showChoice(); }, [detailsHidden]);
  useLayoutEffect(() => {
    if (!open) { select(null); setHoverState(NO_HOVER); return; }
    const frame = requestAnimationFrame(() => {
      const el = scroller.current;
      if (!el) return;
      el.scrollLeft = bands.find(b => b.era === r.era)?.x ?? 0; el.scrollTop = 0;
      showChoice();
    });
    return () => cancelAnimationFrame(frame);
  }, [open, r.era, layout]);
  useLayoutEffect(() => {
    if (!open || !focus) return;
    select(focus.tech);
    setDetailsHidden(false);
    const frame = requestAnimationFrame(() => showChoice(focus.tech));
    return () => cancelAnimationFrame(frame);
  }, [open, focus]);
  // A name keeps one line beside its date: a long one steps down in size first (two lines of the smallest name are
  // over 30 px tall). Then every benefit stays on its card: a card whose list does not fit steps down to denser type.
  useLayoutEffect(() => {
    for (const card of canvas.current?.querySelectorAll<HTMLElement>('.tree-node') ?? []) {
      const list = card.querySelector<HTMLElement>('.tn-benefits'), name = card.querySelector<HTMLElement>('.tn-head b');
      if (!list || !name) continue;
      card.dataset.density = '';
      card.dataset.name = '';
      for (const step of ['long', 'longer']) {
        if (name.offsetHeight <= 30) break;
        card.dataset.name = step;
      }
      for (const step of ['dense', 'tight', 'packed']) {
        if (list.scrollHeight <= list.clientHeight + 1) break;
        card.dataset.density = step;
      }
    }
  });
  const option = r.catalog.find((t) => t.tech === choice);
  const unlocks = r.unlocks.filter((u) => u.tech === choice);
  const entries = choice ? techCardUnlocks(r, choice, faction, isIndustryMode(view)) : [];
  const index = choice ? queue.indexOf(choice) : -1;
  const known = !!choice && r.known.includes(choice);
  const slot = schedule[index];
  const solo = (t: TechId) => techTurns(view, t);
  const banked = r.progress;
  const pathSchedule = choice && !known && index < 0 ? queueSchedule(r, queueThrough(r, [], choice), view.economy.science_per_turn.total, view.turn) : [];
  const pathArrival = pathSchedule.at(-1)?.arrivalTurn;
  const lastTurn = effectiveTurnLimit(view.turn_limit);
  const forecast = goal && !r.known.includes(goal) ? goalForecast(view, goal) : null;
  const highlighted = new Set<TechId>(choice ? [choice] : []);
  const trace = (id: TechId) => { for (const p of r.catalog.find(t => t.tech === id)?.prerequisites ?? []) if (!highlighted.has(p)) { highlighted.add(p); trace(p); } };
  if (choice) trace(choice);
  const directMissing = (option?.missing_prerequisites ?? []).filter(t => !r.known.includes(t));
  const foundationsMissing = (option?.missing_foundations ?? []).filter(t => !r.known.includes(t));
  // Civ-style: plain click replaces the queue with this technology and its prerequisite path;
  // Shift+click or the card's + button appends to the existing queue.
  const pick = (t: TechId, append = false) => {
    select(t);
    if (locked || r.known.includes(t) || queue.includes(t)) return;
    if (append) onQueue(t);
    else onReplace(t); // Its order edit plays the queue feedback.
  };
  // What a click on the hovered card (or its + button / Shift+click) would do, previewed before it is committed.
  const hoverUnqueued = hovered && !locked && !r.known.includes(hovered) && !queue.includes(hovered) ? hovered : null;
  const willAppend = queue.length > 0 && (hoverAppend || shiftHeld);
  const hoverFullPath = hoverUnqueued ? queueThrough(r, willAppend ? queue : [], hoverUnqueued) : [];
  const hoverAdds = hoverUnqueued ? (willAppend ? hoverFullPath.slice(queue.length) : hoverFullPath) : [];
  const hoverArrival = hoverAdds.length ? queueSchedule(r, hoverFullPath, view.economy.science_per_turn.total, view.turn).at(-1)?.arrivalTurn : undefined;
  const preview = new Map<TechId, number>(hoverAdds.map((t, i) => [t, (willAppend ? queue.length : 0) + i + 1]));
  const status = hoverAdds.length
    ? willAppend
      ? <><b>{hoverAppend ? 'Click' : 'Shift+click'} to add {hoverAdds.length === 1 ? tName(hoverUnqueued!) : `${hoverAdds.length} technologies`} to queue</b>{hoverArrival ? ` (${arrivalText(hoverArrival, lastTurn)})` : ''}</>
      : queue.length > 0
        ? <><b>Click to switch to {hoverAdds.length === 1 ? tName(hoverUnqueued!) : `${tName(hoverUnqueued!)} (${hoverAdds.length} technologies)`}</b>{hoverArrival ? ` (${arrivalText(hoverArrival, lastTurn)})` : ''} · Shift+click to queue</>
        : <><b>Click to research {hoverAdds.length === 1 ? tName(hoverUnqueued!) : `${hoverAdds.length} technologies`}</b>{hoverArrival ? ` (${arrivalText(hoverArrival, lastTurn)})` : ''}</>
    : hovered && !locked && detailsHidden && queue.includes(hovered) ? 'Show details to remove it from the queue'
    : null;
  const eyebrow = !option ? '' : known ? 'Researched' : index === 0 ? 'Researching now\u00a0·\u00a01' : index > 0 ? `Research order\u00a0·\u00a0${index + 1}` : option.researchable ? 'Available to research' : `${eraName(option.era)} era`;
  // A date after the last turn says only that: no length beside it (issue 2133).
  const costArrival = slot?.arrivalTurn ?? pathArrival;
  const discount = option && !known ? techDiscountText(view, option) : null;
  const costLine = !option || !choice ? '' : costArrival && costArrival > lastTurn ? `${thousands(option.cost.total)} Science · ${arrivalText(costArrival, lastTurn, { tight: true })}`
    : `${thousands(option.cost.total)} Science · ${duration(slot ? slot.turns : !option.researchable && index < 0 ? option.turns : solo(choice))}${!option.researchable && index < 0 ? ' once started' : ''}${slot?.arrivalTurn ? ` · ${arrivalText(slot.arrivalTurn, lastTurn, { tight: true })}` : pathArrival ? ` · ${arrivalText(pathArrival, lastTurn, { tight: true })} if started now` : ''}`;
  const renderCard = (t: TechId) => {
    const at = pos.get(t)!;
    const opt = r.catalog.find((c) => c.tech === t)!;
    const done = r.known.includes(t), n = done ? -1 : queue.indexOf(t);
    const state = done ? 'known' : n === 0 ? 'researching' : n > 0 ? 'queued' : opt.researchable ? 'available' : 'locked';
    const benefits = techCardUnlocks(r, t, faction, isIndustryMode(view));
    const progress = Math.min(banked, opt.cost.total);
    // Every queued card, the first included, says when it arrives, as the top bar and research order do.
    const meta = done ? 'Researched' : n === 0 ? (schedule[0]?.arrivalTurn ? arrivalText(schedule[0].arrivalTurn, lastTurn, { capital: true }) : duration(schedule[0] ? schedule[0].turns : solo(t))) : n > 0 ? (schedule[n]?.arrivalTurn ? arrivalText(schedule[n].arrivalTurn, lastTurn, { capital: true }) : 'Needs Science') : opt.researchable ? duration(solo(t)) : `${thousands(opt.cost.total)} Science`;
    const would = preview.get(t);
    const showAdd = !locked && !done && n < 0 && queue.length > 0;
    const showPreview = would !== undefined && would !== n + 1;
    return <div key={t} className={`tree-node-wrap${showAdd ? ' can-add' : ''}`} style={{ left: at.x, top: at.y, width: W, height: H } satisfies CSSProperties}
      onPointerEnter={(e) => { if (e.pointerType === 'mouse') setHoverState({ kind: 'card', tech: t }); }}
      onPointerLeave={() => { setHoverState((was) => (was.kind !== 'none' && was.tech === t ? NO_HOVER : was)); }}>
      <button type="button" className={`tree-node ${state}${choice === t ? ' selected' : ''}${would ? ' previewed' : ''}`} data-tech={t} data-state={state} data-enter-activates tabIndex={choice === t ? 0 : -1} aria-pressed={choice === t}
        aria-label={`${tName(t)}. ${n >= 0 ? `Research order ${n + 1}` : done ? 'Researched' : touch ? (queue.length ? 'Tap to switch research' : 'Tap to research') : queue.length ? 'Click to switch research, Shift+click to add to queue' : 'Click to research'}.`}
        onClick={(e) => { if (complete && detailsHidden) toggleDetails(); pick(t, e.shiftKey); }}
        onKeyDown={(e) => {
        const axis = e.key === 'ArrowLeft' || e.key === 'ArrowRight' ? 'x' : e.key === 'ArrowUp' || e.key === 'ArrowDown' ? 'y' : null;
        if (!axis) return;
        e.preventDefault();
        const other = axis === 'x' ? 'y' : 'x', direction = e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 1;
        const next = [...pos].filter(([, p]) => (p[axis] - at[axis]) * direction > 0)
          .sort(([, a], [, b]) => Math.abs(a[axis] - at[axis]) + 4 * Math.abs(a[other] - at[other]) - Math.abs(b[axis] - at[axis]) - 4 * Math.abs(b[other] - at[other]))[0]?.[0];
        if (next) { select(next); scroller.current?.querySelector<HTMLButtonElement>(`[data-tech="${next}"]`)?.focus(); }
      }}>
        {n >= 0 && <span className="tn-badge" data-testid="tree-order-badge" aria-label={`Research order ${n + 1}`}>{n + 1}</span>}
        {showPreview && <span className={`tn-badge preview${showAdd && hovered === t ? ' offset-add' : ''}`} data-testid="tree-preview-badge" aria-hidden="true">{would}</span>}
        <span className="tn-head"><b>{tName(t)}</b><span className="tn-meta" data-late={n >= 0 && (schedule[n]?.arrivalTurn ?? 0) > lastTurn || undefined}>{done && <Icon name="ui-check" size={14} />}{meta}</span></span>
        <span className="tn-benefits">{benefits.length ? benefits.map((b, i) => <CardBenefit key={i} entry={b} faction={faction} />) : <span className="tn-chip">No new unlocks</span>}</span>
        {n === 0 && <span className="tn-bar" role="progressbar" aria-label={`${tName(t)} research progress`} aria-valuemin={0} aria-valuemax={opt.cost.total} aria-valuenow={progress}><i style={{ width: `${opt.cost.total ? progress / opt.cost.total * 100 : 0}%` }} /></span>}
      </button>
      {showAdd && (
        <button
          type="button"
          className="tn-add-queue"
          data-testid="tree-add-queue"
          data-tech-add={t}
          data-enter-activates
          title={touch ? undefined : `Add ${tName(t)} to queue (Shift+click)`}
          aria-label={`Add ${tName(t)} to queue`}
          tabIndex={choice === t ? 0 : -1}
          onClick={(e) => {
            e.stopPropagation();
            const restoreFocus = document.activeElement === e.currentTarget;
            pick(t, true);
            if (restoreFocus) scroller.current?.querySelector<HTMLButtonElement>(`.tree-node[data-tech="${t}"]`)?.focus({ preventScroll: true });
          }}
          onPointerEnter={(e) => { if (e.pointerType === 'mouse') setHoverState({ kind: 'append', tech: t }); }}
          onPointerLeave={() => setHoverState((was) => (was.kind === 'append' && was.tech === t ? { kind: 'card', tech: t } : was))}
        >
          <span className="tn-add-plus" aria-hidden="true">+</span>
          <span className="tn-add-label">Add to queue</span>
        </button>
      )}
    </div>;
  };
  /** An era's header: its name, a pip per technology (filled when known; the count is the accessible name and tooltip), and its rule. */
  const eraHead = (era: number, col: TechId[], rule: string) => {
    const known = col.filter(t => r.known.includes(t)).length;
    const count = `${known} of ${col.length} ${eraName(era)} technologies known`;
    return <div className="tree-era-head">
      <b>{eraNumeral(era)} · {eraName(era)}<Tip hoverOnly placement="right" className="tree-era-pips" content={count}><Pips on={known} total={col.length} label={count} /></Tip></b>
      {rule && <span>{rule}</span>}
    </div>;
  };
  return <div className="tech-tree" data-testid="tech-tree">
    <div className="tree-toolbar">
      <span data-testid="tree-status">{status ?? (queue[0] ? <><b>Researching {tName(queue[0])}</b>{schedule[0]?.turns != null ? ` · ${turnsText(schedule[0].turns)}` : ''}{queue.length > 1 ? ` · ${queue.length - 1} more queued` : ''}{pending ? ' · Pending Ready' : ''}</> : forecast ? <><b>Heading for {tName(goal!)}</b>{!locked && <>. {touch ? 'Tap' : 'Click'} a technology to research it first{pending ? ' · Pending Ready' : '.'}</>}</> : complete ? `${touch ? 'Tap' : 'Click'} a technology to see what it gives.` : locked ? 'Nothing is being researched.' : touch ? 'Tap a technology to research it.' : 'Click a technology to research it.')}</span>
      <nav aria-label="Browse eras"><button className="btn quiet" onClick={() => scroller.current?.scrollBy({ left: -TREE_COLUMN_STEP })} aria-label="Earlier eras">←</button><button className="btn quiet" onClick={() => focusEra(r.era)}>{watching ? 'Current era' : 'Your era'}</button><button className="btn quiet" onClick={() => scroller.current?.scrollBy({ left: TREE_COLUMN_STEP })} aria-label="Later eras">→</button></nav><button className="btn quiet tree-details-toggle" data-testid="tree-details-toggle" onClick={toggleDetails}>{detailsHidden ? 'Show details' : 'Hide details'}</button>
    </div>
    <div className={`tree-workspace${detailsHidden ? ' details-hidden' : ''}`}>
      <div className="tree-scroll" ref={scroller} tabIndex={0} aria-label="Technology tree, scroll horizontally to browse eras">
        <div className="tree-canvas" ref={canvas} data-size={H >= 110 ? 'roomy' : undefined} style={{ width, height: total }}>
          {bands.map(({ techs: col, era, x, width: eraWidth }) => <section key={era} className={`tree-era ${era === r.era ? 'current' : 'future'}`} data-era={era} style={{ left: x, width: eraWidth, height: total }}>
            {eraHead(era, col, branching && era >= 2 ? `Needs all ${eraName(era - 2)} technologies` : branching ? 'Follow the prerequisite lines' : era > r.era ? `After all ${eraName(era - 1)} technologies` : '')}
          </section>)}
          <svg className={`tree-links${choice ? ' tracing' : ''}`} width={width} height={total} aria-hidden="true">{links.map(k => <path key={`${k.from}-${k.to}`} className={highlighted.has(k.from) && highlighted.has(k.to) ? 'selected-path' : ''} d={k.path} />)}</svg>
          {columns.flat().map(renderCard)}
        </div>
      </div>
      {choice && option && !detailsHidden && <aside className="tree-inspector" aria-label="Selected technology" data-tech={choice}>
        <div className="tree-detail-head"><span>{eyebrow}</span><h3>{tName(choice)}</h3>
          {!known && <p>{costLine}</p>}
          {discount && <p className="tree-discount" data-testid="tree-discount">{discount}</p>}
        </div>
        <div className="tree-detail-scroll">
          <h4>{watching ? 'What it gives' : 'What you gain'}</h4><BenefitLedger entries={entries} faction={faction} />
          <HistoryLink article={TECHNOLOGY_HISTORY[choice]} />
          {!!directMissing.length && <section className="tree-requirements"><h4>Needs these technologies</h4><p>{directMissing.map(t => tName(t)).join(', ')}</p></section>}
          {!!foundationsMissing.length && <details className="tree-requirements"><summary>Complete {foundationsMissing.length} older {foundationsMissing.length === 1 ? 'technology' : 'technologies'}</summary><p>{foundationsMissing.map(t => tName(t)).join(', ')}</p></details>}
          {!known && <details><summary>Research cost</summary><BreakdownTable b={option.cost} title="Research cost" unit="Science" /><p>Forecasts use today’s Science and discounts. Stored Science carries over; at most one technology finishes per turn.</p></details>}
          {!!unlocks.length && <details className="research-detail"><summary>Build and upgrade forecasts</summary>{faction === 'India' && <IndiaForecastNote unlocks={unlocks} />}{unlocks.map((unlock) => <UnlockDetail key={itemKey(unlock.item)} view={view} unlock={unlock} turns={known ? null : slot ? slot.turns : option.researchable ? solo(choice) : pathSchedule.at(-1)?.turns ?? null} />)}</details>}
          {!!queue.length && <details className="tree-plan"><summary>{watching ? 'Research order' : 'Your research order'} · {queue.length}</summary><ol>{queue.map((t, i) => <li key={t}><button onClick={() => { select(t); focusEra(pos.get(t)?.era ?? r.era); }}>{tName(t)}</button><small>{schedule[i]?.arrivalTurn ? arrivalText(schedule[i].arrivalTurn, lastTurn, { capital: true }) : 'Needs Science'}</small></li>)}</ol>{onClearQueue && <button className="btn quiet" disabled={locked} aria-label="Clear research queue" onClick={onClearQueue}>Clear queue</button>}</details>}
          {goal && forecast && <div className="tree-goal" data-testid="tree-goal"><span>Goal: {tName(goal)}. {forecast.arrival === null ? 'Needs Science.' : forecast.arrival > lastTurn ? 'Arrives after the game ends.' : `About turn ${forecast.arrival}.`}</span><button disabled={locked} className="btn" onClick={(e) => {
            onGoal(null);
            // The button goes with the goal: a keyboard player lands back on the selected technology, scrolled into view.
            scroller.current?.querySelector<HTMLButtonElement>(`.tree-node[data-tech="${choice}"]`)?.focus({ preventScroll: e.detail > 0 });
          }}>Clear goal</button></div>}
        </div>
        <div className="tree-action" aria-live="polite" data-enter-activates>
          <>
            {locked ? <p>Viewing only</p> : known ? <p>Already researched.</p> : index === 0 ? <><b>Researching · {duration(slot ? slot.turns : solo(choice))}</b><button className="btn quiet tree-remove" title={queueRemovalHint(r, queue, choice)} onClick={() => onRemove(choice)} aria-label={`Remove ${tName(choice)} from the queue`}>Remove from queue</button></>
              : index > 0 ? <>
                {option.researchable ? <button type="button" className="btn primary" data-primary-action data-tech={choice} data-testid="research-now" onClick={() => onResearchNow(choice)}>{`Research ${tName(choice)} now`}</button> : <b>Queued · {index + 1}</b>}
                <button className="btn quiet tree-remove" title={queueRemovalHint(r, queue, choice)} onClick={() => onRemove(choice)} aria-label={`Remove ${tName(choice)} from the queue`}>Remove from queue</button>
              </>
              : null}
          </>
        </div>
      </aside>}
    </div>
    <div className="tree-note">{locked || complete ? '' : touch ? 'Tap to switch path · + adds to the queue · ' : 'Click to switch path · Shift+click or + to add to queue · '}
      {branching ? 'Lines show prerequisites.' : touch ? 'Finish every technology in an era to advance.' : 'Complete every technology in an era to advance.'}</div>
  </div>;
}
