// One research plan: inspect a technology, then commit its action. Upgrade lines are not prerequisites.
import { useLayoutEffect, useMemo, useRef, useState } from 'react';
import { BUILDING_STATS, TECH_NAME, UNIT_STATS, effectiveTurnLimit, unitClass } from '../data';
import type { BuildingKind, Faction, PlayerView, TechId, TechOption, UnitKind } from '../types';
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

/** Row order inside each era, so the lines run straight: the spear line, the bow and gun line, the horse
 * and armour line, then aircraft and the buildings. A technology missing here goes to the end of its era. */
const ROW_ORDER: TechId[] = [
  'Irrigation', 'Masonry', 'BronzeWorking', 'Currency', 'Writing',
  'Mathematics', 'Engineering', 'IronWorking', 'CodeOfLaws', 'Philosophy',
  'Feudalism', 'Machinery', 'Chivalry', 'CropRotation', 'Education',
  'Gunpowder', 'MilitaryEngineering', 'Metallurgy', 'Banking', 'PrintingPress',
  'Rifling', 'Cannonry', 'MilitaryScience', 'Industrialization', 'Railways',
  'ReplaceableParts', 'Steel', 'Combustion', 'Flight', 'Electricity',
  'MassMobilisation', 'Rocketry', 'ArmouredWarfare', 'AirPower', 'Electronics',
  'MechanisedWarfare', 'GuidedMissiles', 'CompositeArmour', 'JetEngines', 'GreenRevolution',
  'Robotics', 'AutonomousSystems', 'FusionPower', 'StealthTechnology', 'RecursiveAi',
] as TechId[];

export type TreeLine = 'Melee' | 'Ranged' | 'Mounted' | 'Air' | 'Economy';
export interface TreeLink { from: TechId; to: TechId; line: TreeLine }

/** The upgrade lines between technologies: a unit's technology to the technology of the unit it upgrades to,
 * a building's technology to its successor's. Links inside one era are left out (there are no prerequisites
 * inside an era). */
export function treeLinks(eraOf: (t: TechId) => number | undefined): TreeLink[] {
  const out = new Map<string, TreeLink>();
  const add = (from: TechId | null, to: TechId | null, line: TreeLine) => {
    if (!from || !to || from === to) return;
    const a = eraOf(from), b = eraOf(to);
    if (a === undefined || b === undefined || a >= b) return;
    if (!out.has(`${from}>${to}`)) out.set(`${from}>${to}`, { from, to, line });
  };
  for (const [kind, s] of Object.entries(UNIT_STATS) as [UnitKind, (typeof UNIT_STATS)[UnitKind]][]) {
    if (s.upgradesTo) add(s.requires, UNIT_STATS[s.upgradesTo].requires, unitClass(s.upgradesTo) ?? unitClass(kind) ?? 'Melee');
  }
  for (const b of Object.values(BUILDING_STATS)) {
    if (b.predecessor) add(BUILDING_STATS[b.predecessor as BuildingKind].requires, b.requires, 'Economy');
  }
  return [...out.values()];
}

/** The technologies of each era in row order. */
export function treeColumns(catalog: readonly TechOption[]): TechId[][] {
  const cols: TechId[][] = [];
  for (const t of catalog) (cols[t.era] ??= []).push(t.tech);
  const rank = (t: TechId) => { const i = ROW_ORDER.indexOf(t); return i < 0 ? ROW_ORDER.length : i; };
  return Array.from(cols, (c) => (c ?? []).sort((a, b) => rank(a) - rank(b)));
}

/** What reaching a goal takes: the unknown technologies of every era before it, then the goal. */
export function goalForecast(view: PlayerView, goal: TechId, columns: TechId[][]): { before: number; turns: number | null; arrival: number | null } {
  const r = view.research;
  const known = new Set(r.known);
  const goalEra = r.catalog.find((t) => t.tech === goal)?.era ?? r.era;
  const before = columns.flatMap((col, era) => (era < goalEra ? col : [])).filter((t) => !known.has(t));
  const cost = [...before, goal].reduce((sum, t) => sum + (r.catalog.find((c) => c.tech === t)?.cost.total ?? 0), 0);
  const science = view.economy.science_per_turn.total;
  if (science <= 0) return { before: before.length, turns: null, arrival: null };
  // At most one technology a turn, so it is never sooner than the count.
  const turns = Math.max(before.length + 1, Math.ceil(Math.max(0, cost - r.progress) / science));
  return { before: before.length, turns, arrival: view.turn + turns };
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
const W = 250, STEP = 596, HEAD = 62, PAD = 24, GAP = 18;

export function TechTree({ view, faction, queue, schedule, goal, locked, open = true, pending = false, onResearchNow, onQueue, onRemove, onClearQueue, onGoal }: Props) {
  const r = view.research;
  const scroller = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState(500);
  const [selected, select] = useState<TechId | null>(null);
  const columns = useMemo(() => treeColumns(researchCatalog(r)), [r.catalog, r.skipped]);
  const choice = selected && r.catalog.some((t) => t.tech === selected) ? selected : queue[0] ?? r.catalog.find((t) => t.researchable && !r.known.includes(t.tech))?.tech ?? r.catalog[0]?.tech;
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setHeight(el.clientHeight));
    ro.observe(el); setHeight(el.clientHeight);
    return () => ro.disconnect();
  }, []);
  useLayoutEffect(() => {
    if (!open) { select(null); return; }
    const frame = requestAnimationFrame(() => { if (scroller.current) { scroller.current.scrollLeft = r.era * STEP; scroller.current.scrollTop = 0; } });
    return () => cancelAnimationFrame(frame);
  }, [open, r.era]);
  const H = Math.max(126, Math.min(164, Math.floor((height - HEAD - 24 - GAP * 2) / 3)));
  const total = HEAD + 3 * H + GAP * 2 + 24;
  const width = columns.length * STEP;
  const pos = new Map<TechId, { x: number; y: number; era: number }>();
  columns.forEach((col, era) => col.forEach((t, row) => pos.set(t, { x: era * STEP + PAD + (row >= 3 ? W + 32 : 0), y: HEAD + (row >= 3 ? row - 3 + .5 : row) * (H + GAP), era })));
  const links = treeLinks((t) => pos.get(t)?.era);
  const option = r.catalog.find((t) => t.tech === choice);
  const unlock = r.unlocks.find((u) => u.tech === choice);
  const entries = choice ? techCardUnlocks(r, choice, faction) : [];
  const index = choice ? queue.indexOf(choice) : -1;
  const known = !!choice && r.known.includes(choice);
  const missing = choice && index < 0 && !known ? missingBefore(r, queue, choice) : [];
  const slot = schedule[index];
  const pathSchedule = choice && !known && index < 0 ? queueSchedule(r, queueThrough(r, queue, choice), view.economy.science_per_turn.total, view.turn) : [];
  const arrival = pathSchedule.at(-1)?.arrivalTurn;
  const forecast = goal && !r.known.includes(goal) ? goalForecast(view, goal, columns) : null;
  const focusEra = (era: number) => { if (scroller.current) scroller.current.scrollLeft = era * STEP; };
  return <div className="tech-tree" data-testid="tech-tree">
    <div className="tree-toolbar">
      <span data-testid="tree-status">{queue.length ? <><b>Researching {TECH_NAME[queue[0]]}</b>{schedule[0]?.turns != null ? ` · ${turnsText(schedule[0].turns)}` : ''}{pending ? ' · Pending Ready' : ''}</> : 'Choose a technology to begin researching.'}</span>
      <nav aria-label="Browse eras"><button className="btn quiet" onClick={() => scroller.current?.scrollBy({ left: -STEP })} aria-label="Earlier eras">←</button><button className="btn quiet" onClick={() => focusEra(r.era)}>Your era</button><button className="btn quiet" onClick={() => scroller.current?.scrollBy({ left: STEP })} aria-label="Later eras">→</button></nav>
    </div>
    <div className="tree-workspace">
      <div className="tree-scroll" ref={scroller} tabIndex={0} aria-label="Technology tree, scroll horizontally to browse eras">
        <div className="tree-canvas" style={{ width, height: total }}>
          {columns.map((col, era) => <section key={era} className={`tree-era ${era === r.era ? 'current' : era < r.era ? 'past' : 'future'}`} data-era={era} style={{ left: era * STEP, width: STEP, height: total }}>
            <div className="tree-era-head"><b>{eraNumeral(era)} · {eraName(era)}</b><span>{era === r.era ? `${col.filter((t) => r.known.includes(t)).length}/${col.length} known · Finish this era to advance` : era < r.era ? 'Completed' : `After all ${eraName(era - 1)} technologies`}</span></div>
          </section>)}
          <svg className="tree-links" width={width} height={total} aria-hidden="true">{links.filter((k) => k.from === choice || k.to === choice).map((k) => {
            const a = pos.get(k.from)!, b = pos.get(k.to)!;
            const x = a.x + W, y = a.y + H / 2, endY = b.y + H / 2;
            return <path key={`${k.from}-${k.to}`} d={`M ${x} ${y} C ${x + 44} ${y}, ${b.x - 44} ${endY}, ${b.x} ${endY}`} />;
          })}</svg>
          {columns.flat().map((t) => {
            const at = pos.get(t)!;
            const opt = r.catalog.find((c) => c.tech === t)!;
            const done = r.known.includes(t), n = done ? -1 : queue.indexOf(t);
            const state = done ? 'known' : n === 0 ? 'researching' : n > 0 ? 'queued' : opt.researchable ? 'available' : 'locked';
            const benefits = techCardUnlocks(r, t, faction);
            const first = benefits[0];
            const art = first ? unlockEntryArt(first.unlock?.item, first.label, first.tech, faction, 128) : null;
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
              <span className="tn-benefit">{art && <img src={art} alt="" width={48} height={48} />}<span>{first ? <Amounts text={benefitLine(first)} /> : 'No new unlocks'}{first?.yields.length ? <small>{first.yields.map(([k, v]) => <Amount key={k} n={v} sign={v > 0 ? '+' : undefined} unit={YIELD_LABEL[k] as AmountUnit} />)}</small> : null}{benefits.length > 1 && <small>+{benefits.length - 1} more benefit{benefits.length > 2 ? 's' : ''}</small>}</span></span>
              <span className="tn-foot">{done ? 'Researched' : n === 0 ? `Researching · ${duration(schedule[0]?.turns ?? opt.turns)}` : n > 0 ? `Queued · ${schedule[n]?.arrivalTurn ? `Turn ${schedule[n].arrivalTurn}` : 'Needs Science'}` : opt.researchable ? `${duration(opt.turns)} · Available now` : `${opt.cost.total} Science`}</span>
              {n === 0 && <span className="tn-bar" role="progressbar" aria-label={`${TECH_NAME[t]} research progress`} aria-valuemin={0} aria-valuemax={opt.cost.total} aria-valuenow={progress}><i style={{ width: `${opt.cost.total ? progress / opt.cost.total * 100 : 0}%` }} /></span>}
            </button>;
          })}
        </div>
      </div>
      {choice && option && <aside className="tree-inspector" aria-label="Selected technology" data-tech={choice}>
        <div className="tree-detail-head"><span>{known ? 'Researched' : index === 0 ? 'Researching now · 1' : index > 0 ? `Research order · ${index + 1}` : option.researchable ? 'Available to research' : `${eraName(option.era)} era`}</span><h3>{TECH_NAME[choice]}</h3>
          {!known && <p>{option.cost.total} Science · {duration(slot?.turns ?? option.turns)}{!option.researchable && index < 0 ? ' once started' : ''}{slot?.arrivalTurn ? ` · Turn ${slot.arrivalTurn}` : ''}</p>}
        {!!missing.length && <p className="tree-path-notice">Requires {missing.length} earlier technologies. {arrival ? `Path completes about turn ${arrival}.` : 'Needs Science to finish.'} Preview only.</p>}
        </div>
        <div className="tree-detail-scroll">
          <h4>What you gain</h4><BenefitLedger entries={entries} faction={faction} />
          {!!missing.length && <div className="tree-path-preview" data-testid="tree-ask"><h4>Before you can research this</h4><p>Finish {missing.length} earlier technologies. This path is not queued yet.</p><p>{missing.map((t) => TECH_NAME[t]).join(' → ')} → <b>{TECH_NAME[choice]}</b></p></div>}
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
    <div className="tree-note">Lines show upgrades, not prerequisites. Complete every technology in an era to advance.</div>
  </div>;
}
