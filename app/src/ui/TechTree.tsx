// The tech tree (Civ style) over the strict era gate: every era a column of its technologies, linked by
// the real upgrade lines (each unit class's line and each building line), your era open to research,
// later eras visible but locked. Every unknown technology has its own Queue button. A later one queues
// behind every technology of the eras before it (core `eras::queue_gap`): picking it first marks the ones
// still missing in red and offers to queue them all in order. An old research goal (Player::research_goal)
// still shows, with a button to clear it. Rules: legatum-rules research-and-eras.
import { useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent } from 'react';
import { BUILDING_STATS, TECH_NAME, UNIT_STATS, effectiveTurnLimit, unitClass } from '../data';
import type { BuildingKind, Faction, PlayerView, TechId, TechOption, UnitKind } from '../types';
import { eraName, eraNumeral, missingBefore, queueRemovalHint, turnsText, type QueueSlot } from './eraResearch';
import { techCardUnlocks, type TechCardUnlock } from './techCardUnlocks';
import { unitCardUrl } from '../unitArt';
import { itemArtUrl, unlockEntryArt } from '../unlockArt';
import { Icon } from './bits';
import { Tip } from './Tip';
import { useCombatFx } from '../feel';
import { useReducedMotion } from './useReducedMotion';
import { motionStill } from './motion';
import { BenefitLedger } from './BenefitLedger';
import { useCoarsePointer } from './useCoarsePointer';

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

const W = 200, GAP = 64;

// The thumbs are 34 px or smaller: the 64 px files, which `artWarm.ts` has already fetched.
function unlockArt(entry: TechCardUnlock, faction: Faction): string | null {
  const unit = entry.upgrades[0]?.to ?? (entry.unlock?.item && typeof entry.unlock.item === 'object' && 'Unit' in entry.unlock.item ? (entry.unlock.item as { Unit: UnitKind }).Unit : undefined);
  if (unit) return unitCardUrl(unit, faction) ?? itemArtUrl({ Unit: unit } as never, faction, 64);
  if (entry.icon.startsWith('resource-')) return null;
  return unlockEntryArt(entry.unlock?.item, entry.label, entry.tech, faction, 64);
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

export function TechTree({ view, faction, queue, schedule, goal, locked, open = true, pending = false, onResearchNow, onQueue, onRemove, onClearQueue, onGoal }: Props) {
  const r = view.research;
  const scroller = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState(520);
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setHeight(el.clientHeight));
    ro.observe(el);
    setHeight(el.clientHeight);
    return () => ro.disconnect();
  }, []);
  // Open on your era, with the one before it in view. A closed dialog has no layout, so this runs on every
  // opening, after the frame that lays it out.
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el || !open) return;
    const toEra = () => { el.scrollLeft = Math.max(0, (r.era - 1) * (W + GAP) - 12); el.scrollTop = 0; };
    toEra();
    const frame = requestAnimationFrame(toEra);
    return () => cancelAnimationFrame(frame);
  }, [open, r.era]);
  // The technology just picked (or 'path' for a goal just set): only it plays the pick glow, never a reopening.
  const [fresh, setFresh] = useState<TechId | 'path' | null>(null);
  useLayoutEffect(() => { if (!open) setFresh(null); }, [open]);
  const [peek, setPeek] = useState<{ t: TechId; rect: DOMRect } | null>(null);
  // A later technology picked while its earlier eras are unfinished: the ones still missing show in red,
  // and one button queues them all in order with it.
  const [ask, setAsk] = useState<TechId | null>(null);
  useLayoutEffect(() => { if (!open) setAsk(null); }, [open]);
  const [edge, setEdge] = useState({ left: false, right: true });
  const onScroll = () => {
    const el = scroller.current;
    if (el) setEdge({ left: el.scrollLeft > 4, right: el.scrollLeft + el.clientWidth < el.scrollWidth - 4 });
    setPeek(null);
  };
  const columns = useMemo(() => treeColumns(r.catalog), [r.catalog]);
  const rows = Math.max(1, ...columns.map((c) => c.length));
  const short = height < 520;
  const RG = short ? 8 : 14, HEAD = short ? 50 : 58, PAD = short ? 10 : 18;
  const H = Math.max(short ? 58 : 68, Math.min(104, Math.floor((height - HEAD - PAD * 2 - (rows - 1) * RG - 4) / rows)));
  const compact = H < 86;
  const tight = H < 68;
  const pos = useMemo(() => {
    const m = new Map<TechId, { x: number; y: number; era: number }>();
    columns.forEach((col, era) => col.forEach((t, row) => m.set(t, { x: PAD + era * (W + GAP), y: HEAD + PAD + row * (H + RG), era })));
    return m;
  }, [columns, H, RG, HEAD, PAD]);
  const links = useMemo(() => treeLinks((t) => pos.get(t)?.era), [pos]);
  const known = new Set(r.known);
  const skipped = new Set(r.skipped ?? []);
  const queuedPos = new Map(queue.map((t, i) => [t, i]));
  const forecast = goal && !known.has(goal) ? goalForecast(view, goal, columns) : null;
  const goalEra = goal ? pos.get(goal)?.era ?? -1 : -1;
  const onPath = (t: TechId) => !!forecast && !known.has(t) && (t === goal || (pos.get(t)?.era ?? 99) < goalEra);
  const missing = ask && !known.has(ask) && !queue.includes(ask) ? missingBefore(r, queue, ask) : [];
  const asking = ask && missing.length ? ask : null;
  const needed = new Set(asking ? missing : []);
  const missingEras = [...new Set(missing.map((t) => pos.get(t)?.era ?? 0))].sort((a, b) => a - b);
  const queueTech = (t: TechId) => {
    if (locked || known.has(t) || queue.includes(t)) return;
    if (missingBefore(r, queue, t).length) { setAsk(t); return; }
    setAsk(null); setFresh(t); onQueue(t);
  };
  const confirmAsk = () => { if (!asking) return; setAsk(null); setFresh('path'); onQueue(asking); };
  // Bring the first missing technology into view when it is off to the left.
  useLayoutEffect(() => {
    const el = scroller.current;
    const first = asking ? missing[0] : null;
    const at = first ? pos.get(first) : undefined;
    if (!el || !at) return;
    if (at.x < el.scrollLeft) el.scrollLeft = Math.max(0, at.x - 24);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [asking]);
  const width = PAD * 2 + columns.length * W + (columns.length - 1) * GAP;
  const total = HEAD + PAD * 2 + rows * H + (rows - 1) * RG;
  const path = (k: TreeLink) => {
    const a = pos.get(k.from)!, b = pos.get(k.to)!;
    const x1 = a.x + W, y1 = a.y + H / 2, x2 = b.x, y2 = b.y + H / 2;
    if (b.era - a.era === 1) { const mx = (x1 + x2) / 2; return `M ${x1} ${y1} C ${mx} ${y1}, ${mx} ${y2}, ${x2} ${y2}`; }
    // A line that skips eras runs in the lane between rows, so it never seems to pass through a technology.
    const lane = Math.min(a.y, b.y) - RG / 2;
    const ex = x1 + GAP / 2, sx = x2 - GAP / 2;
    return `M ${x1} ${y1} C ${ex} ${y1}, ${ex} ${y1}, ${ex} ${(y1 + lane) / 2} L ${ex} ${lane + 6} Q ${ex} ${lane} ${ex + 6} ${lane} L ${sx - 6} ${lane} Q ${sx} ${lane} ${sx} ${lane + 6} L ${sx} ${(y2 + lane) / 2} C ${sx} ${y2}, ${sx} ${y2}, ${x2} ${y2}`;
  };
  const eraState = (era: number) => era < r.era ? 'past' : era === r.era ? 'current' : 'future';
  const touch = useCoarsePointer();
  const still = motionStill(useReducedMotion(), useCombatFx((st) => st.enabled));
  const lastSlot = schedule.at(-1);
  const idle = queue.length === 0;
  const keys = <>
    <span className="tree-key-note">Lines show unit &amp; building upgrade paths.</span>
    <span className="tree-key"><i className="ln melee" />Spear line</span>
    <span className="tree-key"><i className="ln ranged" />Bow and gun line</span>
    <span className="tree-key"><i className="ln mounted" />Horse and armour line</span>
    <span className="tree-key"><i className="ln air" />Aircraft line</span>
    <span className="tree-key"><i className="ln economy" />Building line</span>
  </>;
  return <div className={`tech-tree${compact ? ' compact' : ''}${tight ? ' tight' : ''}${still ? ' still' : ''}${idle ? ' is-idle' : ''}`} data-testid="tech-tree">
    <div className="tree-legend">
      <Tip className="tree-key-tip" content={<div className="tree-key-list">{keys}</div>}><span className="tree-key-button">Lines key</span></Tip>
      {asking ? <span className="tree-ask" role="alert" data-testid="tree-ask">
        <span className="tree-ask-text"><b>{TECH_NAME[asking]}</b> is in the {eraName(pos.get(asking)?.era ?? 0)} era. Finish the {missingEras.map(eraName).join(' and ')} era{missingEras.length === 1 ? '' : 's'} first: {missing.length === 1 ? 'the technology' : `the ${missing.length} technologies`} in red.</span>
        <button type="button" className="btn primary tree-ask-go" data-primary-action data-testid="tree-ask-queue" onClick={confirmAsk}>Queue all {missing.length + 1} in order</button>
        <button type="button" className="btn quiet tree-ask-cancel" onClick={() => setAsk(null)}>Cancel</button>
      </span>
      : goal && forecast ? <span className="tree-goal" data-testid="tree-goal">
        <span className="tree-goal-text">Goal: <b>{TECH_NAME[goal]}</b>{forecast.before ? `, after ${forecast.before} more technolog${forecast.before === 1 ? 'y' : 'ies'}` : ''}. {forecast.arrival === null ? 'Needs Science.' : forecast.arrival > effectiveTurnLimit(view.turn_limit) ? 'The game ends before you get there at your current Science.' : <b>About turn {forecast.arrival}</b>}</span>
        <button type="button" className="tree-goal-x" disabled={locked} onClick={() => onGoal(null)} aria-label={`Clear the goal ${TECH_NAME[goal]}`} title="Clear the goal"><Icon name="ui-cross" size={11} /></button>
      </span>
      : idle ? <span className="tree-status idle" data-testid="tree-status">
        {touch ? 'Tap a highlighted technology in your era to begin researching.' : 'Click a highlighted technology in your era to begin researching.'}
      </span>
      : <span className="tree-status active" data-testid="tree-status">
        <span className="tree-status-text">
          Researching <b>{TECH_NAME[queue[0]]}</b>
          {queue.length > 1 ? ` · ${queue.length} queued` : ''}
          {lastSlot?.arrivalTurn != null ? ` · ${queue.length > 1 ? 'All done' : 'Done'} T${lastSlot.arrivalTurn}` : ''}
        </span>
        {pending && <span className="tree-pending"><span className="pending-dot" aria-hidden="true" /><span className="pending-label" title="Pending until Ready">pending</span></span>}
        {queue.length > 1 && onClearQueue && <button type="button" className="btn quiet tree-clear-queue" disabled={locked} aria-label="Clear research queue" onClick={onClearQueue}>Clear queue</button>}
      </span>}
    </div>
    <div className={`tree-scroll${edge.left ? ' more-left' : ''}${edge.right ? ' more-right' : ''}`} ref={scroller} tabIndex={-1} onScroll={onScroll}
      onWheel={(e) => { const el = e.currentTarget; if (el.scrollHeight <= el.clientHeight && Math.abs(e.deltaY) > Math.abs(e.deltaX)) el.scrollLeft += e.deltaY; }}>
      <div className="tree-canvas" style={{ width, height: total }}>
        {columns.map((col, era) => {
          const state = eraState(era);
          const eraKnown = col.filter((t) => known.has(t)).length;
          const pct = col.length ? (eraKnown / col.length) * 100 : 0;
          return <div key={era} className={`tree-era ${state}`} data-era={era} style={{ left: Math.max(0, PAD + era * (W + GAP) - GAP / 2 + 6), width: W + GAP - 12 - Math.max(0, -(PAD + era * (W + GAP) - GAP / 2 + 6)), height: total }}>
            <div className="tree-era-head">
              <span className="tree-era-numeral">{state === 'past' ? <Icon name="ui-check" size={12} /> : eraNumeral(era)}</span>
              <span className="tree-era-name">{eraName(era)}</span>
              <span className="tree-era-state">{state === 'past' ? `Done · ${eraKnown}/${col.length}` : state === 'current' ? `Your era · ${eraKnown}/${col.length}` : `After ${eraName(era - 1)}`}</span>
              {state !== 'future' && <span className="tree-era-bar" aria-hidden="true"><i style={{ width: `${pct}%` }} /></span>}
            </div>
          </div>;
        })}
        <svg className="tree-links" width={width} height={total} aria-hidden="true">
          {links.map((k) => {
            const fromLit = known.has(k.from);
            const toQueued = queuedPos.has(k.to);
            const fromQueued = queuedPos.has(k.from);
            const isQueuedLink = toQueued && (fromLit || (fromQueued && queuedPos.get(k.from)! < queuedPos.get(k.to)!));
            const isNeededLink = (needed.has(k.from) && (needed.has(k.to) || asking === k.to)) || (fromLit && asking === k.to);
            return <path key={`${k.from}>${k.to}`} d={path(k)} className={`tl ${k.line.toLowerCase()}${fromLit ? ' lit' : ''}${isQueuedLink ? ' queued-link' : ''}${isNeededLink ? ' needed-link' : ''}`} />;
          })}
        </svg>
        {columns.flatMap((col) => col).map((t) => <TreeNode key={t} t={t} view={view} faction={faction} pos={pos.get(t)!} w={W} h={H} compact={compact} tight={tight}
          queueIndex={queue.indexOf(t)} slot={schedule[queue.indexOf(t)]} goal={goal === t} onPath={onPath(t) && goal !== t} skipped={skipped.has(t)} locked={locked} touch={touch}
          needed={needed.has(t)} asked={asking === t} removeHint={queueRemovalHint(r, queue, t)}
          fresh={fresh === t || (fresh === 'path' && queue.includes(t) && !known.has(t))}
          onResearchNow={(x) => { setAsk(null); setFresh(x); onResearchNow(x); }} onQueue={queueTech} onRemove={(x) => { setAsk(null); onRemove(x); }}
          onPeek={(rect) => setPeek(rect ? { t, rect } : null)} />)}
      </div>
    </div>
    <button type="button" className="tree-edge left" aria-label="Earlier eras" tabIndex={edge.left ? 0 : -1} onClick={() => scroller.current?.scrollBy({ left: -(W + GAP), behavior: still ? 'auto' : 'smooth' })}><span className="tree-edge-box"><Icon name="ui-chevron-down" size={18} /></span></button>
    <button type="button" className="tree-edge right" aria-label="Later eras" tabIndex={edge.right ? 0 : -1} onClick={() => scroller.current?.scrollBy({ left: W + GAP, behavior: still ? 'auto' : 'smooth' })}><span className="tree-edge-box"><Icon name="ui-chevron-down" size={18} /></span></button>
    {peek && <TreePeek t={peek.t} rect={peek.rect} view={view} faction={faction} queueIndex={queue.indexOf(peek.t)} slot={schedule[queue.indexOf(peek.t)]} />}
  </div>;
}

function TreeNode({ t, view, faction, pos, w, h, compact, tight, queueIndex, slot, goal, onPath, skipped, locked, touch, needed, asked, removeHint, fresh, onResearchNow, onQueue, onRemove, onPeek }: {
  t: TechId; view: PlayerView; faction: Faction; pos: { x: number; y: number; era: number }; w: number; h: number; compact: boolean; tight: boolean;
  queueIndex: number; slot: QueueSlot | undefined; goal: boolean; onPath: boolean; skipped: boolean; locked: boolean; touch: boolean;
  needed: boolean; asked: boolean; removeHint: string; fresh: boolean;
  onResearchNow(t: TechId): void; onQueue(t: TechId): void; onRemove(t: TechId): void; onPeek(rect: DOMRect | null): void;
}) {
  const r = view.research;
  const isKnown = r.known.includes(t);
  const option = r.catalog.find((c) => c.tech === t);
  const current = !isKnown && pos.era === r.era;
  const later = !isKnown && pos.era > r.era;
  const researching = queueIndex === 0 && !isKnown;
  const state = isKnown ? 'known' : researching ? 'researching' : queueIndex > 0 ? 'queued' : current ? 'available' : 'locked';
  const entries = techCardUnlocks(r, t, faction);
  const turns = slot?.turns ?? option?.turns ?? null;
  const cost = option?.cost.total ?? 0;
  const progress = researching ? Math.min(r.progress, cost) : 0;
  const pct = cost ? Math.min(100, (progress * 100) / cost) : 0;
  const queued = queueIndex >= 0 && !isKnown;
  const act = (shift: boolean) => {
    if (locked || isKnown) return;
    if (current) { if (shift) onQueue(t); else onResearchNow(t); }
    else if (later && !queued) onQueue(t);
  };
  const onClick = (e: MouseEvent<HTMLButtonElement>) => act(e.shiftKey);
  const onKeyDown = (e: KeyboardEvent<HTMLButtonElement>) => { if (e.key === 'Enter') { e.preventDefault(); act(e.shiftKey); } };
  const status = isKnown ? (skipped ? 'Not needed by your people' : 'Researched') : researching ? 'Researching #1' : queueIndex > 0 ? `Queued #${queueIndex + 1}` : current ? 'Available' : goal ? 'Your goal' : `Locked until the ${eraName(pos.era - 1)} era is done`;
  const press = touch ? 'Tap' : 'Click';
  const action = current && !researching ? `${press} to research now.` : later && !queued ? `${press} to queue it.` : '';
  const qx = pos.x + w - 6, qy = pos.y + h - 5;
  return <>
  <button type="button" className={`tree-node ${state}${goal ? ' goal' : ''}${onPath ? ' on-path' : ''}${skipped ? ' skipped' : ''}${needed ? ' needed' : ''}${asked ? ' asked' : ''}${isKnown ? '' : ' has-q'}${fresh ? ' fresh' : ''}`}
    style={{ left: pos.x, top: pos.y, width: w, height: h }} data-tech={t} data-state={state}
    aria-disabled={isKnown || locked || (later && queued) || undefined}
    aria-label={`${TECH_NAME[t]}. ${status}. Unlocks ${entries.map((e) => e.label).join('; ') || 'nothing new'}.${action ? ` ${action}` : ''}`}
    onClick={onClick} onKeyDown={onKeyDown} onMouseDown={(e) => { if (e.shiftKey) e.preventDefault(); }}
    onMouseEnter={(e) => onPeek(e.currentTarget.getBoundingClientRect())} onMouseLeave={() => onPeek(null)}
    onFocus={(e) => onPeek(e.currentTarget.getBoundingClientRect())} onBlur={() => onPeek(null)}>
    <span className="tn-head">
      <b className="tn-name">{TECH_NAME[t]}</b>
      {isKnown ? <span className="tn-mark" aria-hidden="true"><Icon name="ui-check" size={11} /></span>
        : researching ? <span className="tn-badge active" data-testid="tree-order-badge"><span className="tn-badge-num">1</span>{!tight && <span className="tn-badge-label">Active</span>}</span>
        : queueIndex > 0 ? <span className="tn-badge queued" data-testid="tree-order-badge"><span className="tn-badge-num">{queueIndex + 1}</span></span>
        : goal ? <span className="tn-goal">Goal</span> : null}
    </span>
    <span className="tn-art">
      {entries.slice(0, 3).map((e, i) => { const url = unlockArt(e, faction); return <span key={i} className="tn-thumb">{url ? <img src={url} alt="" width={34} height={34} decoding="async" draggable={false} /> : <Icon name={e.icon} size={compact ? 16 : 20} />}</span>; })}
      {entries.length > 3 && <span className="tn-more">+{entries.length - 3}</span>}
    </span>
    {researching && <span className="tn-bar" role="progressbar" aria-label={`${TECH_NAME[t]} research progress`} aria-valuemin={0} aria-valuemax={cost} aria-valuenow={progress}><i style={{ width: `${pct}%` }} /></span>}
    <span className="tn-foot">{isKnown ? (skipped ? 'Not needed' : 'Researched')
      : researching ? <span className="tn-progress-text">{progress}/{cost} · {turns === null ? 'Needs Science' : turnsText(turns)}</span>
      : queueIndex > 0 ? (slot?.arrivalTurn ? `Turn ${slot.arrivalTurn}` : `${cost} Science`)
      : current ? `${cost} Science · ${turns === null ? 'Needs Science' : turnsText(turns)}`
      : `${cost} Science`}</span>
  </button>
  {!isKnown && <button type="button" className={`tn-queue${queued ? ' on' : ''}`} data-testid="tree-queue" data-tech={t} disabled={locked}
    style={{ left: qx, top: qy }}
    title={queued ? removeHint : undefined}
    aria-label={queued ? `Remove ${TECH_NAME[t]} from the queue` : `Queue ${TECH_NAME[t]}`}
    onClick={() => (queued ? onRemove(t) : onQueue(t))}>
    {queued ? <><Icon name="ui-cross" size={10} />Remove</> : '+ Queue'}</button>}
  </>;
}

/** What a technology gives, with the era card's big art, beside the node under the pointer or focus. It never
 * takes the pointer, so moving across the tree is not interrupted. */
function TreePeek({ t, rect, view, faction, queueIndex, slot }: { t: TechId; rect: DOMRect; view: PlayerView; faction: Faction; queueIndex: number; slot: QueueSlot | undefined }) {
  const r = view.research;
  const option = r.catalog.find((c) => c.tech === t);
  const isKnown = r.known.includes(t);
  const entries = techCardUnlocks(r, t, faction);
  const width = 320;
  const right = rect.right + 12 + width <= innerWidth - 8;
  const left = right ? rect.right + 12 : Math.max(8, rect.left - 12 - width);
  const top = Math.max(8, Math.min(rect.top, innerHeight - 8 - 320));
  const cost = option?.cost.total ?? 0;
  const statusLine = isKnown ? 'Researched'
    : queueIndex === 0 ? `Researching (#1) · ${Math.min(r.progress, cost)}/${cost} Science${slot?.turns != null ? ` · ${turnsText(slot.turns)}` : ''}`
    : queueIndex > 0 ? `Queued #${queueIndex + 1}${slot?.arrivalTurn != null ? ` · arrives Turn ${slot.arrivalTurn}` : ''}`
    : option ? `Era ${eraNumeral(option.era)} · ${eraName(option.era)} · ${cost} Science` : '';
  return <div className="tree-peek" role="tooltip" style={{ left, top, width }}>
    <div className="tree-peek-head"><b>{TECH_NAME[t]}</b>{statusLine && <span>{statusLine}</span>}</div>
    {entries.length ? <BenefitLedger entries={entries} faction={faction} /> : <p className="muted">Nothing new for your people.</p>}
  </div>;
}
