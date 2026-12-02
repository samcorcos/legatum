// Inspect a technology, trace its core-exported prerequisites, then commit its research path.
import { useLayoutEffect, useMemo, useRef, useState } from 'react';
import { TECH_NAME, effectiveTurnLimit } from '../data';
import type { Faction, PlayerView, TechId, TechOption } from '../types';
import { eraName, eraNumeral, missingBefore, queueRemovalHint, queueThrough, queueSchedule, researchCatalog, turnsText, type QueueSlot } from './eraResearch';
import { techCardUnlocks } from './techCardUnlocks';
import { unlockEntryArt } from '../unlockArt';
import { Icon } from './bits';
import { BenefitLedger, benefitLine } from './BenefitLedger';
import { Amount, Amounts } from './Amounts';
import type { AmountUnit } from './amountParts';
import { YIELD_LABEL } from './yieldKeys';
import { BreakdownTable } from './bits';
import { UnlockDetail } from './TechDetail';
import { techTreeLayout, TREE_CARD_WIDTH as W, TREE_CARD_HEIGHT as H, TREE_COLUMN_STEP } from './techTreeLayout';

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
  /** Queue it at the end, with every technology it waits for just before it. */
  onQueue(t: TechId): void;
  onRemove(t: TechId): void;
  onClearQueue?(): void;
  onGoal(t: TechId | null): void;
}

const duration = (turns: number | null) => turns === null ? 'Needs Science' : turnsText(turns);


export function TechTree({ view, faction, queue, schedule, goal, locked, open = true, pending = false, onResearchNow, onQueue, onRemove, onClearQueue, onGoal }: Props) {
  const r = view.research;
  const scroller = useRef<HTMLDivElement>(null);

  const [selected, select] = useState<TechId | null>(null);
  const layout = useMemo(() => techTreeLayout(researchCatalog(r)), [r.catalog, r.skipped]);
  const { positions: pos, bands, links, width, height: total } = layout;
  const columns = bands.map(b => b.techs);
  const branching = r.catalog.every(t => t.prerequisites !== undefined);
  const focusEra = (era: number) => { if (scroller.current) scroller.current.scrollLeft = bands.find(b => b.era === era)?.x ?? 0; };
  const choice = selected && r.catalog.some((t) => t.tech === selected) ? selected : queue[0] ?? r.catalog.find((t) => t.researchable && !r.known.includes(t.tech))?.tech ?? r.catalog[0]?.tech;
  useLayoutEffect(() => {
    if (!open) { select(null); return; }
    const frame = requestAnimationFrame(() => {
      if (scroller.current) { scroller.current.scrollLeft = bands.find(b => b.era === r.era)?.x ?? 0; scroller.current.scrollTop = 0; }
    });
    return () => cancelAnimationFrame(frame);
  }, [open, r.era, layout]);
  const option = r.catalog.find((t) => t.tech === choice);
  const unlock = r.unlocks.find((u) => u.tech === choice);
  const entries = choice ? techCardUnlocks(r, choice, faction) : [];
  const index = choice ? queue.indexOf(choice) : -1;
  const known = !!choice && r.known.includes(choice);
  const missing = choice && index < 0 && !known ? missingBefore(r, queue, choice) : [];
  const missingText = `${missing.length} earlier ${missing.length === 1 ? 'technology' : 'technologies'}`;
  const slot = schedule[index];
  const pathSchedule = choice && !known && index < 0 ? queueSchedule(r, queueThrough(r, queue, choice), view.economy.science_per_turn.total, view.turn) : [];
  const arrival = pathSchedule.at(-1)?.arrivalTurn;
  const forecast = goal && !r.known.includes(goal) ? goalForecast(view, goal, columns) : null;
  const highlighted = new Set<TechId>(choice ? [choice] : []);
  const trace = (id: TechId) => { for (const p of r.catalog.find(t => t.tech === id)?.prerequisites ?? []) if (!highlighted.has(p)) { highlighted.add(p); trace(p); } };
  if (choice) trace(choice);
  const directMissing = (option?.missing_prerequisites ?? []).filter(t => !r.known.includes(t));
  const foundationsMissing = (option?.missing_foundations ?? []).filter(t => !r.known.includes(t));
  return <div className="tech-tree" data-testid="tech-tree">
    <div className="tree-toolbar">
      <span data-testid="tree-status">{queue.length ? <><b>Researching {TECH_NAME[queue[0]]}</b>{schedule[0]?.turns != null ? ` · ${turnsText(schedule[0].turns)}` : ''}{pending ? ' · Pending Ready' : ''}</> : 'Choose a technology to begin researching.'}</span>
      <nav aria-label="Browse eras"><button className="btn quiet" onClick={() => scroller.current?.scrollBy({ left: -TREE_COLUMN_STEP })} aria-label="Earlier eras">←</button><button className="btn quiet" onClick={() => focusEra(r.era)}>Your era</button><button className="btn quiet" onClick={() => scroller.current?.scrollBy({ left: TREE_COLUMN_STEP })} aria-label="Later eras">→</button></nav>
    </div>
    <div className="tree-workspace">
      <div className="tree-scroll" ref={scroller} tabIndex={0} aria-label="Technology tree, scroll horizontally to browse eras">
        <div className="tree-canvas" style={{ width, height: total }}>
          {bands.map(({ techs: col, era, x, width: eraWidth }) => <section key={era} className={`tree-era ${era === r.era ? 'current' : 'future'}`} data-era={era} style={{ left: x, width: eraWidth, height: total }}>
            <div className="tree-era-head"><b>{eraNumeral(era)} · {eraName(era)}</b><span>{col.filter(t => r.known.includes(t)).length}/{col.length} known{branching && era >= 2 ? ` · Requires all ${eraName(era - 2)} discoveries` : branching ? ' · Follow the prerequisite lines' : era > r.era ? ` · After all ${eraName(era - 1)} technologies` : ''}</span></div>
          </section>)}
          <svg className={`tree-links${choice ? ' tracing' : ''}`} width={width} height={total} aria-hidden="true">{links.map(k => <path key={`${k.from}-${k.to}`} className={highlighted.has(k.from) && highlighted.has(k.to) ? 'selected-path' : ''} d={k.path} />)}</svg>
          {columns.flat().map((t) => {
            const at = pos.get(t)!;
            const opt = r.catalog.find((c) => c.tech === t)!;
            const done = r.known.includes(t), n = done ? -1 : queue.indexOf(t);
            const state = done ? 'known' : n === 0 ? 'researching' : n > 0 ? 'queued' : opt.researchable ? 'available' : 'locked';
            const benefits = techCardUnlocks(r, t, faction);
            const first = benefits[0];
            // By density: 64 px at 1x, 128 px at 2x, 256 px at 3x. `artWarm.ts` fetches the 1x and 2x sets in the
            // background, so the tree's first open loads no pictures on a laptop.
            const art = first ? unlockEntryArt(first.unlock?.item, first.label, first.tech, faction, 64) : null;
            const art2 = first ? unlockEntryArt(first.unlock?.item, first.label, first.tech, faction, 128) : null;
            const art3 = first ? unlockEntryArt(first.unlock?.item, first.label, first.tech, faction, 256) : null;
            const progress = Math.min(r.progress, opt.cost.total);
            return <button key={t} type="button" className={`tree-node ${state}${choice === t ? ' selected' : ''}`} style={{ left: at.x, top: at.y, width: W, height: H }} data-tech={t} data-state={state} data-enter-activates tabIndex={choice === t ? 0 : -1} aria-pressed={choice === t} aria-label={`${TECH_NAME[t]}. ${n >= 0 ? `Research order ${n + 1}` : state}. View benefits`} onClick={() => select(t)} onKeyDown={(e) => {
              const axis = e.key === 'ArrowLeft' || e.key === 'ArrowRight' ? 'x' : e.key === 'ArrowUp' || e.key === 'ArrowDown' ? 'y' : null;
              if (!axis) return;
              e.preventDefault();
              const other = axis === 'x' ? 'y' : 'x', direction = e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 1;
              const next = [...pos].filter(([, p]) => (p[axis] - at[axis]) * direction > 0)
                .sort(([, a], [, b]) => Math.abs(a[axis] - at[axis]) + 4 * Math.abs(a[other] - at[other]) - Math.abs(b[axis] - at[axis]) - 4 * Math.abs(b[other] - at[other]))[0]?.[0];
              if (next) { select(next); scroller.current?.querySelector<HTMLButtonElement>(`[data-tech="${next}"]`)?.focus(); }
            }}>
              {n >= 0 && <span className="tn-badge" data-testid="tree-order-badge" aria-label={`Research order ${n + 1}`}>{n + 1}</span>}
              <span className="tn-head"><b>{TECH_NAME[t]}</b>{done && <Icon name="ui-check" size={14} />}</span>
              <span className="tn-benefit">{art && <img src={art} srcSet={`${art} 1x, ${art2 ?? art} 2x, ${art3 ?? art2 ?? art} 3x`} alt="" width={48} height={48} />}<span>{first ? <Amounts text={benefitLine(first)} /> : 'No new unlocks'}{first?.yields.length ? <small>{first.yields.map(([k, v]) => <Amount key={k} n={v} sign={v > 0 ? '+' : undefined} unit={YIELD_LABEL[k] as AmountUnit} />)}</small> : null}{benefits.length > 1 && <small>+{benefits.length - 1} more benefit{benefits.length > 2 ? 's' : ''}</small>}</span></span>
              <span className="tn-foot">{done ? 'Researched' : n === 0 ? `Researching · ${duration(schedule[0]?.turns ?? opt.turns)}` : n > 0 ? `Queued · ${schedule[n]?.arrivalTurn ? `Turn ${schedule[n].arrivalTurn}` : 'Needs Science'}` : opt.researchable ? `${duration(opt.turns)} · Available now` : `${opt.cost.total} Science`}</span>
              {n === 0 && <span className="tn-bar" role="progressbar" aria-label={`${TECH_NAME[t]} research progress`} aria-valuemin={0} aria-valuemax={opt.cost.total} aria-valuenow={progress}><i style={{ width: `${opt.cost.total ? progress / opt.cost.total * 100 : 0}%` }} /></span>}
            </button>;
          })}
        </div>
      </div>
      {choice && option && <aside className="tree-inspector" aria-label="Selected technology" data-tech={choice}>
        <div className="tree-detail-head"><span>{known ? 'Researched' : index === 0 ? 'Researching now · 1' : index > 0 ? `Research order · ${index + 1}` : option.researchable ? 'Available to research' : `${eraName(option.era)} era`}</span><h3>{TECH_NAME[choice]}</h3>
          {!known && <p>{option.cost.total} Science · {duration(slot?.turns ?? option.turns)}{!option.researchable && index < 0 ? ' once started' : ''}{slot?.arrivalTurn ? ` · Turn ${slot.arrivalTurn}` : ''}</p>}
          {!!missing.length && <p className="tree-path-notice">Requires {missingText}. {arrival ? `The path finishes around turn ${arrival}.` : 'The path needs Science to finish.'}</p>}
        </div>
        <div className="tree-detail-scroll">
          <h4>What you gain</h4><BenefitLedger entries={entries} faction={faction} />
          {!!directMissing.length && <section className="tree-requirements"><h4>Needs these discoveries</h4><p>{directMissing.map(t => TECH_NAME[t]).join(', ')}</p></section>}
          {!!foundationsMissing.length && <details className="tree-requirements"><summary>Complete {foundationsMissing.length} older discoveries</summary><p>{foundationsMissing.map(t => TECH_NAME[t]).join(', ')}</p></details>}
          {!!missing.length && <div className="tree-path-preview" data-testid="tree-ask"><h4>Before you can research this</h4><p>Finish {missingText}. This path is not queued yet.</p><ol start={queue.length + 1}>{[...missing, choice].map(t => <li key={t}>{TECH_NAME[t]}</li>)}</ol></div>}
          {!known && <details><summary>Research cost</summary><BreakdownTable b={option.cost} title="Research cost" unit="Science" /><p>Forecasts use today’s Science and discounts. Stored Science carries over; at most one technology finishes per turn.</p></details>}
          {unlock && <details className="research-detail"><summary>Build and upgrade forecasts</summary><UnlockDetail view={view} unlock={unlock} turns={known ? null : slot ? slot.turns : option.researchable ? option.turns : pathSchedule.at(-1)?.turns ?? null} /></details>}
          {!!queue.length && <details className="tree-plan"><summary>Your research order · {queue.length}</summary><ol>{queue.map((t, i) => <li key={t}><button onClick={() => { select(t); focusEra(pos.get(t)?.era ?? r.era); }}>{TECH_NAME[t]}</button><small>{schedule[i]?.arrivalTurn ? `T${schedule[i].arrivalTurn}` : 'Needs Science'}</small></li>)}</ol>{onClearQueue && <button className="btn quiet" disabled={locked} aria-label="Clear research queue" onClick={onClearQueue}>Clear queue</button>}</details>}
          {goal && forecast && <div data-testid="tree-goal">Goal: {TECH_NAME[goal]}. {forecast.arrival === null ? 'Needs Science.' : forecast.arrival > effectiveTurnLimit(view.turn_limit) ? 'The game ends before you get there at your current Science.' : `About turn ${forecast.arrival}`}<button disabled={locked} className="btn quiet" onClick={() => onGoal(null)}>Clear goal</button></div>}
        </div>
        <div className="tree-action" aria-live="polite" data-enter-activates>
          {locked ? <p>Viewing only</p> : known ? <p>This technology is already researched.</p> : index === 0 ? <><b>Researching · {duration(slot?.turns ?? option.turns)}</b><button className="btn quiet" title={queueRemovalHint(r, queue, choice)} onClick={() => onRemove(choice)} aria-label={`Remove ${TECH_NAME[choice]} from the queue`}>Remove from queue</button></> : <>
            <button type="button" className="btn primary" data-primary-action data-tech={choice} disabled={index > 0 && !option.researchable} data-testid={missing.length ? 'tree-ask-queue' : option.researchable ? 'research-now' : 'tree-queue'} onClick={() => option.researchable ? onResearchNow(choice) : onQueue(choice)}>{option.researchable ? index > 0 ? `Research ${TECH_NAME[choice]} now` : `Research ${TECH_NAME[choice]}` : index > 0 ? `Queued · ${index + 1}` : missing.length ? `Queue path · ${missing.length + 1} technologies` : `Queue ${TECH_NAME[choice]}`}</button>
            {index > 0 ? <button className="btn quiet" title={queueRemovalHint(r, queue, choice)} onClick={() => onRemove(choice)} aria-label={`Remove ${TECH_NAME[choice]} from the queue`}>Remove from queue</button> : option.researchable && queue.length > 0 ? <button className="btn quiet" data-testid="tree-queue" data-tech={choice} onClick={() => onQueue(choice)}>Add to queue · {queue.length + 1}</button> : null}
          </>}
        </div>
      </aside>}
    </div>
    <div className="tree-note">{branching ? 'Lines show prerequisites. Before entering an era, finish every technology from two eras earlier.' : 'Complete every technology in an era to advance.'}</div>
  </div>;
}
