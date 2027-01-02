// Inspect a technology, trace its core-exported prerequisites, then commit its research path.
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type PointerEvent as ReactPointerEvent, type Ref } from 'react';
import { isIndustryMode } from '../industry';
import { techName, effectiveTurnLimit, itemKey, eraWords } from '../data';
import { thousands } from '../score';
import type { Faction, PlayerView, ResearchView, TechId } from '../types';
import { eraName, queueRemovalHint, queueThrough, queueSchedule, researchCatalog, arrivalText, techTurns, turnsText, type QueueSlot } from './eraResearch';
import { benefitLine, techCardUnlocks } from './techCardUnlocks';
import { unlockEntryArt } from '../unlockArt';
import { Icon } from './bits';
import { Pips } from './vpParts';
import { Tip } from './Tip';
import { useCoarsePointer } from './useCoarsePointer';
import { BenefitLedger } from './BenefitLedger';
import { Amount, Amounts } from './Amounts';
import { techChip, type TechChip } from './techChip';
import { eraThumb } from '../celebrate/eraArt';
import { BreakdownTable } from './bits';
import { TECHNOLOGY_HISTORY } from '../technologyHistory';
import { IndiaForecastNote, UnlockDetail } from './TechDetail';
import { HistoryLink } from './WonderHistory';
import { drawnPrerequisites, linkPath, techTreeLayout, treeMetrics, type TreeMetrics } from './techTreeLayout';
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



/** A benefit's painting; by density, the 64 px file at 1x and 128 px at 2x (`artWarm.ts` fetches both sets in the background). */
function BenefitArt({ entry, faction }: { entry: TechCardUnlock; faction: Faction }) {
  const art = unlockEntryArt(entry.unlock?.item, entry.label, entry.tech, faction, 128);
  const art2 = unlockEntryArt(entry.unlock?.item, entry.label, entry.tech, faction, 256);
  return art ? <img src={art} srcSet={`${art} 1x, ${art2 ?? art} 2x`} alt="" draggable={false} />
    : <span className="tn-glyph" aria-hidden="true"><Icon name={entry.icon} size={24} /></span>;
}

const Chip = ({ chip }: { chip: TechChip }) => 'unit' in chip ? <Amount n={chip.n} unit={chip.unit} /> : <>{chip.n}{'icon' in chip && <Icon name={chip.icon} size={14} />}</>;

/** One picture per benefit, all of them, with its figure. The name is read out, and written in the details. */
function CardBenefit({ entry, faction }: { entry: TechCardUnlock; faction: Faction }) {
  const chip = techChip(entry);
  return <span className="tn-benefit" data-kind={entry.kind}>
    <BenefitArt entry={entry} faction={faction} />
    <span className="sr-only">{benefitLine(entry)}</span>
    {chip && <span className="tn-chip" aria-hidden="true"><Chip chip={chip} /></span>}
  </span>;
}

/** How a technology is drawn: a card for what can be chosen or is queued, pictures alone for what comes later, a small disc once known. */
type NodeSize = 'full' | 'later' | 'known';
function nodeBox(size: NodeSize, benefits: number, slot: number, m: TreeMetrics): { width: number; height: number } {
  if (size === 'full') return { width: slot, height: m.cardHeight };
  if (size === 'known') return { width: Math.max(44, Math.round(56 * m.scale)), height: Math.max(54, Math.round(72 * m.scale)) };
  return { width: Math.max(72, Math.round((56 + 38 * Math.max(1, benefits)) * m.scale)), height: Math.round(92 * m.scale) };
}

const DETAILS_KEY = 'legatum.tech-tree-details.v2';
/** The tree has the whole window until the player asks for the details. Touch has no hover to read them by, so there they start open. */
const readDetailsHidden = (touch: boolean) => { try { const was = localStorage.getItem(DETAILS_KEY); return was ? was === 'hidden' : !touch; } catch { return !touch; } };
const SLIP_WIDTH = 292;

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
  // The side panel can be brought back; the choice is remembered.
  const [detailsHidden, setDetailsHidden] = useState(() => readDetailsHidden(touch));
  // The details beside the card under the pointer, after a short rest on it.
  const [slip, setSlip] = useState<TechId | null>(null);
  const slipBox = useRef<HTMLDivElement>(null);
  useEffect(() => {
    setSlip(null);
    if (!hovered || !detailsHidden) return;
    const timer = setTimeout(() => setSlip(hovered), 220);
    return () => clearTimeout(timer);
  }, [hovered, detailsHidden]);
  useLayoutEffect(() => {
    const box = slipBox.current, node = slip && canvas.current?.querySelector(`.tree-node[data-tech="${slip}"]`);
    if (!box || !node) return;
    // Away from a card the name is wider than its button: keep clear of both.
    const button = node.getBoundingClientRect(), name = (node.querySelector('.tn-head b') ?? node).getBoundingClientRect();
    const card = { left: Math.min(button.left, name.left), right: Math.max(button.right, name.right), top: button.top };
    const right = card.right + 24 + SLIP_WIDTH < window.innerWidth;
    box.style.left = `${right ? card.right + 24 : Math.max(8, Math.min(window.innerWidth - SLIP_WIDTH - 8, card.left - SLIP_WIDTH - 20))}px`;
    box.style.top = `${Math.max(8, Math.min(window.innerHeight - box.offsetHeight - 8, card.top - 20))}px`;
  });
  // The mouse drags the tree along. A drag never counts as a click on the card it started on.
  const drag = useRef<{ x: number; left: number; moved: boolean } | null>(null);
  const [dragging, setDragging] = useState(false);
  const startDrag = (e: ReactPointerEvent) => {
    drag.current = null;
    const el = scroller.current;
    if (e.pointerType !== 'mouse' || e.button !== 0 || !el || e.clientY > el.getBoundingClientRect().top + el.clientHeight) return;
    const at: { x: number; left: number; moved: boolean } = { x: e.clientX, left: el.scrollLeft, moved: false };
    drag.current = at;
    const move = (m: PointerEvent) => {
      if (!at.moved && Math.abs(m.clientX - at.x) < 6) return;
      if (!at.moved) { at.moved = true; setDragging(true); setHoverState(NO_HOVER); }
      el.scrollLeft = at.left + at.x - m.clientX;
    };
    const end = (u: PointerEvent) => {
      // The card the drag ends on is under the pointer without having been entered.
      const under = at.moved && u.type === 'pointerup' ? document.elementFromPoint(u.clientX, u.clientY)?.closest<HTMLElement>('.tree-node')?.dataset.tech : undefined;
      if (under) setHoverState({ kind: 'card', tech: under as TechId });
      window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', end); window.removeEventListener('pointercancel', end); setDragging(false);
    };
    window.addEventListener('pointermove', move); window.addEventListener('pointerup', end); window.addEventListener('pointercancel', end);
  };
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
  const catalog = useMemo(() => researchCatalog(r), [r.catalog, r.skipped]);
  const unlocksOf = useMemo(() => new Map(catalog.map((t) => [t.tech, techCardUnlocks(r, t.tech, faction, industry)])), [r, faction, industry]);
  const benefits = (t: TechId) => unlocksOf.get(t)?.length ?? 0;
  // Places never depend on what is known or queued, so a click can't move the tree.
  const layout = useMemo(() => techTreeLayout(catalog, metrics, benefits), [catalog, unlocksOf, metrics.laneStep]);
  const { positions: pos, bands, links, slots, width, height: total } = layout;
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
    const slot = slots[at.column]!;
    if (slot.left < el.scrollLeft) el.scrollLeft = slot.left - 24;
    if (slot.left + slot.width + 24 > el.scrollLeft + el.clientWidth) el.scrollLeft = slot.left + slot.width + 24 - el.clientWidth;
    if (at.y + metrics.laneStep / 2 > el.scrollTop + el.clientHeight) el.scrollTop = at.y + metrics.laneStep / 2 - el.clientHeight;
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
  }, [open, r.era, width]); // the width, not the layout: giving an order must never move the tree
  useLayoutEffect(() => {
    if (!open || !focus) return;
    select(focus.tech);
    setDetailsHidden(false);
    const frame = requestAnimationFrame(() => showChoice(focus.tech));
    return () => cancelAnimationFrame(frame);
  }, [open, focus]);
  // A name keeps one line beside its date: a long one steps down in size, and then its date takes two lines.
  useLayoutEffect(() => {
    for (const name of canvas.current?.querySelectorAll<HTMLElement>('.tree-node[data-size="full"] .tn-head b') ?? []) {
      name.dataset.fit = '';
      for (const step of ['long', 'longer', 'longest', 'tight']) {
        if (name.scrollWidth <= name.clientWidth) break;
        name.dataset.fit = step;
      }
    }
  });
  const option = r.catalog.find((t) => t.tech === choice);
  const unlocks = r.unlocks.filter((u) => u.tech === choice);
  const entries = choice ? unlocksOf.get(choice) ?? techCardUnlocks(r, choice, faction, industry) : [];
  const index = choice ? queue.indexOf(choice) : -1;
  const known = !!choice && r.known.includes(choice);
  const slot = schedule[index];
  const solo = (t: TechId) => techTurns(view, t);
  const banked = r.progress;
  const pathSchedule = choice && !known && index < 0 ? queueSchedule(r, queueThrough(r, [], choice), view.economy.science_per_turn.total, view.turn) : [];
  const pathArrival = pathSchedule.at(-1)?.arrivalTurn;
  const lastTurn = effectiveTurnLimit(view.turn_limit);
  const forecast = goal && !r.known.includes(goal) ? goalForecast(view, goal) : null;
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
  // One colour for one meaning: blue is the way to what the pointer is on, or else the research order.
  const route = new Set<TechId>(hoverAdds.length ? hoverAdds : hovered && !r.known.includes(hovered) ? queue.slice(0, queue.indexOf(hovered) + 1) : queue);
  const linkState = (from: TechId, to: TechId) => route.has(to) && (route.has(from) || !!hovered) ? 'route' : hovered === from ? 'next' : r.known.includes(from) ? 'open' : '';
  const sizeOf = (t: TechId): NodeSize => r.known.includes(t) ? 'known' : queue.includes(t) || r.catalog.find((c) => c.tech === t)?.researchable ? 'full' : 'later';
  const boxOf = (t: TechId) => nodeBox(sizeOf(t), benefits(t), slots[pos.get(t)!.column]!.width, metrics);
  const status = hoverAdds.length
    ? willAppend
      ? <><b>{hoverAppend ? 'Click' : 'Shift+click'} to add {hoverAdds.length === 1 ? tName(hoverUnqueued!) : `${hoverAdds.length} technologies`} to queue</b>{hoverArrival ? ` (${arrivalText(hoverArrival, lastTurn)})` : ''}</>
      : queue.length > 0
        ? <><b>Click to switch to {hoverAdds.length === 1 ? tName(hoverUnqueued!) : `${tName(hoverUnqueued!)} (${hoverAdds.length} technologies)`}</b>{hoverArrival ? ` (${arrivalText(hoverArrival, lastTurn)})` : ''} · Shift+click to queue</>
        : <><b>Click to research {hoverAdds.length === 1 ? tName(hoverUnqueued!) : `${hoverAdds.length} technologies`}</b>{hoverArrival ? ` (${arrivalText(hoverArrival, lastTurn)})` : ''}</>
    : null;
  const eyebrow = !option ? '' : known ? 'Researched' : index === 0 ? 'Researching now\u00a0·\u00a01' : index > 0 ? `Research order\u00a0·\u00a0${index + 1}` : option.researchable ? 'Available to research' : `${eraWords(eraName(option.era))}`;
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
    const cardBenefits = unlocksOf.get(t) ?? [];
    const size = sizeOf(t), box = boxOf(t);
    const progress = Math.min(banked, opt.cost.total);
    // Every queued card, the first included, says when it arrives, as the top bar and research order do.
    const meta = done ? '' : n === 0 ? (schedule[0]?.arrivalTurn ? arrivalText(schedule[0].arrivalTurn, lastTurn, { capital: true }) : duration(schedule[0] ? schedule[0].turns : solo(t))) : n > 0 ? (schedule[n]?.arrivalTurn ? arrivalText(schedule[n].arrivalTurn, lastTurn, { capital: true }) : 'Needs Science') : opt.researchable ? duration(solo(t)) : '';
    const would = preview.get(t);
    const showAdd = !locked && !done && n < 0 && queue.length > 0;
    const showPreview = would !== undefined && would !== n + 1;
    return <div key={t} className={`tree-node-wrap${showAdd ? ' can-add' : ''}`} style={{ left: at.x - box.width / 2, top: at.y - box.height / 2, ...box } satisfies CSSProperties}
      onPointerEnter={(e) => { if (e.pointerType === 'mouse' && !dragging) setHoverState({ kind: 'card', tech: t }); }}
      onPointerLeave={() => { setHoverState((was) => (was.kind !== 'none' && was.tech === t ? NO_HOVER : was)); }}>
      <button type="button" className={`tree-node ${state}${choice === t && !detailsHidden ? ' selected' : ''}${would ? ' previewed' : ''}`} data-tech={t} data-size={size} data-state={state} data-enter-activates tabIndex={choice === t ? 0 : -1} aria-pressed={choice === t}
        aria-label={`${tName(t)}. ${n >= 0 ? `Research order ${n + 1}` : done ? 'Researched' : touch ? (queue.length ? 'Tap to switch research' : 'Tap to research') : queue.length ? 'Click to switch research, Shift+click to add to queue' : 'Click to research'}.`}
        onClick={(e) => { if (complete && detailsHidden) toggleDetails(); pick(t, e.shiftKey); }}
        onFocus={(e) => { if (e.currentTarget.matches(':focus-visible')) setHoverState({ kind: 'card', tech: t }); }}
        onBlur={() => setHoverState((was) => (was.kind === 'card' && was.tech === t ? NO_HOVER : was))}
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
        {showPreview && <span className="tn-badge preview" data-testid="tree-preview-badge" aria-hidden="true">{would}</span>}
        <span className="tn-benefits">{size === 'known' ? cardBenefits[0] && <span className="tn-benefit"><BenefitArt entry={cardBenefits[0]} faction={faction} /></span>
          : cardBenefits.length ? cardBenefits.map((b, i) => <CardBenefit key={i} entry={b} faction={faction} />) : <span className="tn-none">No new unlocks</span>}</span>
        <span className="tn-head"><b>{tName(t)}</b>{meta && <span className="tn-meta" data-late={n >= 0 && (schedule[n]?.arrivalTurn ?? 0) > lastTurn || undefined}>{meta}</span>}</span>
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
  const eraHead = (era: number, col: TechId[]) => {
    const known = col.filter(t => r.known.includes(t)).length;
    const count = `${known} of ${col.length} ${eraName(era)} technologies known`;
    const gate = branching ? era - 2 : era > r.era ? era - 1 : -1;
    const open = gate < 0 || catalog.every((t) => t.era > gate || r.known.includes(t.tech));
    return <div className="tree-era-head">
      <span className="tree-era-name"><b>{eraName(era)}</b><Tip hoverOnly placement="right" className="tree-era-pips" content={count}><Pips on={known} total={col.length} label={count} /></Tip>
        {!open && <Tip hoverOnly className="tree-era-gate" content={`Needs every ${eraName(gate)} technology`}><Icon name="mark-lock" size={13} label={`Needs every ${eraName(gate)} technology`} /><span aria-hidden="true">All {eraName(gate)}</span></Tip>}</span>
    </div>;
  };
  const remove = (t: TechId) => <button type="button" className="tree-queue-remove" title={queueRemovalHint(r, queue, t)} aria-label={`Remove ${tName(t)} from the queue`} onClick={() => onRemove(t)}>×</button>;
  return <div className="tech-tree" data-testid="tech-tree">
    <div className="tree-toolbar">
      <span data-testid="tree-status">{status ?? (queue[0] ? <><b>Researching {tName(queue[0])}</b>{schedule[0]?.turns != null ? ` · ${turnsText(schedule[0].turns)}` : ''}{queue.length > 1 ? ` · ${queue.length - 1} more queued` : ''}{pending ? ' · Pending Ready' : ''}</> : forecast ? <><b>Heading for {tName(goal!)}</b>{!locked && <>. {touch ? 'Tap' : 'Click'} a technology to research it first{pending ? ' · Pending Ready' : '.'}</>}</> : complete ? `${touch ? 'Tap' : 'Click'} a technology to see what it gives.` : locked ? 'Nothing is being researched.' : touch ? 'Tap a technology to research it.' : 'Click a technology to research it.')}</span>
      <nav className="tree-eras" aria-label="Browse eras">{bands.map(({ era }) => <button type="button" key={era} className={era === r.era ? 'current' : undefined} data-era-jump={era} title={`${eraName(era)}${era === r.era ? (watching ? ' (current era)' : ' (your era)') : ''}`} aria-label={`${eraName(era)}${era === r.era ? (watching ? ', current era' : ', your era') : ''}`} onClick={() => focusEra(era)} style={{ backgroundImage: `url("${eraThumb(era)}")` }} />)}</nav><button className="btn quiet tree-details-toggle" data-testid="tree-details-toggle" onClick={toggleDetails}>{detailsHidden ? 'Show details' : 'Hide details'}</button>
    </div>
    <div className={`tree-workspace${detailsHidden ? ' details-hidden' : ''}`}>
      <div className={`tree-scroll${dragging ? ' dragging' : ''}`} ref={scroller} tabIndex={0} onPointerDown={startDrag} onScroll={() => setSlip(null)}
        onWheel={(e) => { if (!e.deltaX && !e.ctrlKey && scroller.current) scroller.current.scrollLeft += e.deltaY; }}
        onClickCapture={(e) => { if (drag.current?.moved && e.detail) { e.preventDefault(); e.stopPropagation(); } }} aria-label="Technology tree, scroll horizontally to browse eras">
        <div className="tree-canvas" ref={canvas} style={{ width, height: total, '--k': metrics.scale } as CSSProperties}>
          {bands.map(({ techs: col, era, x, width: eraWidth }) => <section key={era} className={`tree-era ${era === r.era ? 'current' : 'future'}`} data-era={era} style={{ left: x, width: eraWidth, height: total }}>
            {eraHead(era, col)}
          </section>)}
          <svg className="tree-links" width={width} height={total} aria-hidden="true">{links.map((k) => ({ ...k, state: linkState(k.from, k.to) })).sort((a, b) => LINK_ORDER.indexOf(a.state) - LINK_ORDER.indexOf(b.state)).map((k) => {
            const { line, gaps } = linkPath(layout, k, (t) => boxOf(t).width / 2);
            return <g key={`${k.from}-${k.to}`} data-link={`${k.from}-${k.to}`} className={k.state || undefined}>{gaps && <path className="halo" d={gaps} />}<path d={line} /></g>;
          })}</svg>
          {columns.flat().map(renderCard)}
        </div>
      </div>
      {choice && option && !detailsHidden && <aside className="tree-inspector" aria-label="Selected technology" data-tech={choice}>
        <div className="tree-detail-head"><span>{eyebrow}</span><h3>{tName(choice)}</h3>
          {!known && <p>{costLine}</p>}
          {choice === 'PrintingPress' && known && view.map_expansion && <p className="tree-discount" data-testid="printing-press-reach">Map reach: {view.map_expansion.radius} tiles beyond your borders · +1 in {view.map_expansion.turns_to_next_ring} {view.map_expansion.turns_to_next_ring === 1 ? 'turn' : 'turns'}</p>}
          {discount && <p className="tree-discount" data-testid="tree-discount">{discount}</p>}
        </div>
        <div className="tree-detail-scroll">
          <h4>{watching ? 'What it gives' : 'What you gain'}</h4><BenefitLedger entries={entries} faction={faction} />
          <HistoryLink article={TECHNOLOGY_HISTORY[choice]} />
          {!!directMissing.length && <section className="tree-requirements"><h4>Needs these technologies</h4><p>{directMissing.map(t => tName(t)).join(', ')}</p></section>}
          {!!foundationsMissing.length && <details className="tree-requirements"><summary>Complete {foundationsMissing.length} older {foundationsMissing.length === 1 ? 'technology' : 'technologies'}</summary><p>{foundationsMissing.map(t => tName(t)).join(', ')}</p></details>}
          {!known && <details><summary>Research cost</summary><BreakdownTable b={option.cost} title="Research cost" unit="Science" /><p>Forecasts use today’s Science and discounts. Stored Science carries over; at most one technology finishes per turn.</p></details>}
          {!!unlocks.length && <details className="research-detail"><summary>Build and upgrade forecasts</summary>{faction === 'India' && <IndiaForecastNote unlocks={unlocks} />}{unlocks.map((unlock) => <UnlockDetail key={itemKey(unlock.item)} view={view} unlock={unlock} turns={known ? null : slot ? slot.turns : option.researchable ? solo(choice) : pathSchedule.at(-1)?.turns ?? null} />)}</details>}
          {goal && forecast && <div className="tree-goal" data-testid="tree-goal"><span>Goal: {tName(goal)}. {forecast.arrival === null ? 'Needs Science.' : forecast.arrival > lastTurn ? 'Arrives after the game ends.' : `About turn ${forecast.arrival}.`}</span><button disabled={locked} className="btn" onClick={(e) => {
            onGoal(null);
            // The button goes with the goal: a keyboard player lands back on the selected technology, scrolled into view.
            scroller.current?.querySelector<HTMLButtonElement>(`.tree-node[data-tech="${choice}"]`)?.focus({ preventScroll: e.detail > 0 });
          }}>Clear goal</button></div>}
        </div>
        <div className="tree-action" aria-live="polite" data-enter-activates>
          <>
            {locked ? <p>Viewing only</p> : known ? <p>Already researched.</p> : index === 0 ? <b>Researching · {duration(slot ? slot.turns : solo(choice))}</b>
              : index > 0 ? option.researchable ? <button type="button" className="btn primary" data-primary-action data-tech={choice} data-testid="research-now" onClick={() => onResearchNow(choice)}>{`Research ${tName(choice)} now`}</button> : <b>Queued · {index + 1}</b>
              : null}
          </>
        </div>
      </aside>}
    </div>
    {!complete && <div className="tree-queue" data-testid="tree-queue">
      {queue.length ? <><ol aria-label={watching ? 'Research order' : 'Your research order'} onWheel={(e) => { if (!e.deltaX && !e.ctrlKey) e.currentTarget.scrollLeft += e.deltaY; }}>{queue.map((t, i) => {
        const first = unlocksOf.get(t)?.[0];
        return <li key={t}>
          <button type="button" className="tree-queue-item" data-queue-tech={t} title={`Show ${tName(t)} on the tree`} onClick={() => { select(t); showChoice(t); }}>
            <span className="tn-order">{i + 1}</span>{first && <BenefitArt entry={first} faction={faction} />}
            <span><b>{tName(t)}</b><small>{schedule[i]?.arrivalTurn ? arrivalText(schedule[i]!.arrivalTurn!, lastTurn, { capital: true }) : 'Needs Science'}</small></span>
          </button>
          {i > 0 && !locked && detailsHidden && r.catalog.find((c) => c.tech === t)?.researchable && <button type="button" className="tree-queue-now" data-testid="tree-queue-now" aria-label={`Research ${tName(t)} now`} onClick={() => onResearchNow(t)}>Research now</button>}
          {!locked && remove(t)}
        </li>;
      })}</ol>{onClearQueue && queue.length > 1 && <button type="button" className="btn quiet" disabled={locked} aria-label="Clear research queue" onClick={onClearQueue}>Clear</button>}</>
        : <p>{locked ? 'Nothing is queued.' : touch ? 'Tap a technology to queue the way to it. + adds it to the end.' : 'Click a technology to queue the way to it. Shift+click adds it to the end.'}</p>}
    </div>}
    {slip && detailsHidden && !dragging && <TechSlip ref={slipBox} tech={slip} {...{ r, faction, tName, unlocksOf, lastTurn }}
      arrival={queue.includes(slip) ? schedule[queue.indexOf(slip)]?.arrivalTurn ?? null : hoverUnqueued === slip ? hoverArrival ?? null : null} />}
  </div>;
}

/** Drawn last, so on top: the way the player is going, then what the pointer's technology leads to. */
const LINK_ORDER: string[] = ['', 'open', 'next', 'route'];

/** What a technology gives, needs and leads to, beside the card under the pointer. */
function TechSlip({ ref, tech, r, faction, tName, unlocksOf, lastTurn, arrival }: { ref: Ref<HTMLDivElement>; tech: TechId; r: ResearchView; faction: Faction; tName(t: TechId): string; unlocksOf: Map<TechId, TechCardUnlock[]>; lastTurn: number; arrival: number | null }) {
  const option = r.catalog.find((t) => t.tech === tech);
  if (!option) return null;
  const drawn = drawnPrerequisites(researchCatalog(r));
  const needs = drawn.get(tech) ?? [], leads = [...drawn].filter(([, from]) => from.includes(tech)).map(([to]) => to);
  const known = r.known.includes(tech);
  const list = (title: string, techs: TechId[]) => techs.length > 0 && <div><small>{title}</small>{techs.map((t) => { const first = unlocksOf.get(t)?.[0]; return <span key={t} className={r.known.includes(t) ? 'known' : undefined}>{first && <BenefitArt entry={first} faction={faction} />}{tName(t)}</span>; })}</div>;
  return <div className="tree-slip" ref={ref} role="tooltip" data-testid="tree-slip" data-tech={tech}>
    <h3>{tName(tech)}</h3>
    <p>{known ? 'Researched' : `${thousands(option.cost.total)} Science${arrival ? ` · ${arrivalText(arrival, lastTurn, { tight: true })}` : ''}`}</p>
    <ul>{(unlocksOf.get(tech) ?? []).map((entry, i) => { const chip = entry.kind === 'Effect' ? null : techChip(entry); return <li key={i}><BenefitArt entry={entry} faction={faction} />
      <span><Amounts text={benefitLine(entry)} />{chip && <> <b><Chip chip={chip} /></b></>}{entry.supply && <small><Amounts text={entry.supply} /></small>}</span></li>; })}</ul>
    {(needs.length > 0 || leads.length > 0) && <div className="tree-slip-links">{list('Needs', needs)}{list('Leads to', leads)}</div>}
  </div>;
}
