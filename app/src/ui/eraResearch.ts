import { ERA_NAMES, RULES } from '../data';
import type { ResearchView, TechId, TechOption } from '../types';

// Prerequisite branches and rolling two-era foundation, as the research screens see them (core `eras`):
// researching an era-E technology requires its direct prerequisites plus every technology of era E - 2 and earlier.

const ERA_NUMERALS = ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX'] as const;
export const eraName = (era: number) => ERA_NAMES[era] ?? `Era ${era + 1}`;
export const eraNumeral = (era: number) => ERA_NUMERALS[era] ?? String(era + 1);

/** The techs this empire's research screens show: every tech but those its faction skips (they give it nothing). */
export function researchCatalog(r: ResearchView): TechOption[] {
  const skipped = new Set(r.skipped ?? []);
  return r.catalog.filter((t) => !skipped.has(t.tech));
}

/** Every technology this faction researches is known: nothing is left to choose. */
export const allResearched = (r: ResearchView): boolean => researchCatalog(r).every((t) => r.known.includes(t.tech));

// ---- Queue forecast --------------------------------------------------------------------------

export interface QueueSlot {
  tech: TechId;
  cost: number;
  /** Turns from now until it is known (counting the techs before it); null with no Science income. */
  turns: number | null;
  /** The turn it is known from, `turn + turns`; null with no Science income. */
  arrivalTurn: number | null;
}

/**
 * Where each queued tech arrives, in queue order, at today's Science and prices. Core's `research.schedule`
 * is the same sum (cumulative cost less stored Science over income); this version also keeps arrivals
 * strictly increasing because the engine finishes at most one tech per turn, and it follows an unsent
 * reorder of the queue rather than only the saved one.
 */
export function queueSchedule(r: ResearchView, queue: readonly TechId[], science: number, turn: number): QueueSlot[] {
  const price = new Map(r.catalog.map((t) => [t.tech, t.cost.total]));
  // Again after the last technology, at its own flat price.
  if (r.again) price.set('RecursiveAi', r.again.cost);
  let cumulative = 0;
  let last = 0;
  let stuck = false;
  return queue.map((tech): QueueSlot => {
    const cost = price.get(tech) ?? 0;
    cumulative += cost;
    const remaining = cumulative - r.progress;
    const needed = remaining <= 0 ? 1 : science > 0 ? Math.ceil(remaining / science) : null;
    if (needed === null || stuck) { stuck = true; return { tech, cost, turns: null, arrivalTurn: null }; }
    last = Math.max(needed, last + 1);
    return { tech, cost, turns: last, arrivalTurn: turn + last };
  });
}

type ForecastView = { research: ResearchView; turn: number; economy: { science_per_turn: { total: number } } };

/** Turns until one tech is known if researched next: the same forecast as a one-tech queue, so every screen agrees. */
export function techTurns(view: ForecastView, tech: TechId): number | null {
  return queueSchedule(view.research, [tech], view.economy.science_per_turn.total, view.turn)[0]?.turns ?? null;
}

export const turnsText = (n: number) => `${n} turn${n === 1 ? '' : 's'}`;

// ---- Queue edits -----------------------------------------------------------------------------

/** The tech to the front, the rest keeping their order behind it. */
export function researchFirst(queue: readonly TechId[], tech: TechId): TechId[] {
  return [tech, ...queue.filter((t) => t !== tech)];
}

// ---- Queueing with prerequisites & rolling two-era foundation -------------------------------
// Mirrors core `eras::researchable_with`, `eras::queue_blocker`, and `eras::research_path`:
// an era-E technology needs its direct prerequisites plus every technology of era E - 2 and earlier.

const RULES_TECH_PREREQS = (RULES.techs as unknown as Partial<Record<TechId, { prerequisites?: TechId[] }>>);

function techPrereqs(r: Pick<ResearchView, 'catalog'>, tech: TechId): TechId[] {
  const opt = r.catalog.find((t) => t.tech === tech);
  return opt?.prerequisites ?? RULES_TECH_PREREQS[tech]?.prerequisites ?? [];
}

function techFoundationEra(era: number): number | null {
  return era >= 2 ? era - 2 : null;
}

function isLegalWith(r: Pick<ResearchView, 'catalog'>, ahead: ReadonlySet<TechId>, tech: TechId): boolean {
  const opt = r.catalog.find((t) => t.tech === tech);
  if (!opt || ahead.has(tech)) return false;
  for (const p of techPrereqs(r, tech)) if (!ahead.has(p)) return false;
  const fEra = opt.foundation_era !== undefined ? opt.foundation_era : techFoundationEra(opt.era);
  if (fEra !== null) {
    for (const c of r.catalog) if (c.era <= fEra && !ahead.has(c.tech)) return false;
  }
  return true;
}

/** Retain only entries legal in order under prerequisites and E - 2 foundations (mirrors core `normalize_research`). */
export function legalQueue(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[]): TechId[] {
  const ahead = new Set<TechId>(r.known);
  const kept: TechId[] = [];
  for (const tech of queue) {
    if (isLegalWith(r, ahead, tech)) {
      kept.push(tech);
      ahead.add(tech);
    }
  }
  return kept;
}

/** The unknown, unqueued direct prerequisites and E - 2 foundations needed before `tech`, in valid topological order (era, then cheapest first). */
export function missingBefore(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], tech: TechId): TechId[] {
  const target = r.catalog.find((t) => t.tech === tech);
  if (!target) return [];
  const have = new Set<TechId>([...r.known, ...queue]);
  const byTech = new Map(r.catalog.map((t, i) => [t.tech, { t, i }]));
  const needed = new Set<TechId>();
  const collectDeps = (t: TechId) => {
    const entry = byTech.get(t);
    if (!entry) return;
    for (const p of techPrereqs(r, t)) visit(p);
    const fEra = entry.t.foundation_era !== undefined ? entry.t.foundation_era : techFoundationEra(entry.t.era);
    if (fEra !== null) {
      for (const c of r.catalog) if (c.era <= fEra) visit(c.tech);
    }
  };
  const visit = (t: TechId) => {
    if (have.has(t) || needed.has(t) || t === tech) return;
    needed.add(t);
    collectDeps(t);
  };
  collectDeps(tech);
  const result: TechId[] = [];
  const ahead = new Set<TechId>(have);
  while (needed.size > 0) {
    const ready = [...needed]
      .filter((t) => isLegalWith(r, ahead, t))
      .map((t) => byTech.get(t)!)
      .sort((a, b) => a.t.era - b.t.era || a.t.cost.total - b.t.cost.total || a.i - b.i);
    const firstReady = ready[0];
    if (!firstReady) break;
    const pick = firstReady.t.tech;
    needed.delete(pick);
    ahead.add(pick);
    result.push(pick);
  }
  return result;
}

/** Queue `tech` at the end, with every missing prerequisite and foundation technology queued just before it. */
export function queueThrough(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], tech: TechId): TechId[] {
  if (queue.includes(tech) || r.known.includes(tech)) return [...queue];
  return [...queue, ...missingBefore(r, queue, tech), tech];
}

/** Take `tech` out of the queue, and any queued technology that depended on it. */
export function removeFromQueue(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], tech: TechId): TechId[] {
  return legalQueue(r, queue.filter((t) => t !== tech));
}

export function queueRemovalHint(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], tech: TechId): string {
  return queue.length - removeFromQueue(r, queue, tech).length > 1
    ? 'Remove from the queue, including technologies that need it.'
    : 'Remove from the queue';
}

/** When a technology lands: "done turn 12", or that the game ends first. A date after the last turn is never shown.
 * `tight` keeps the three words on one line where the text sits in a narrow column. */
export function arrivalText(arrival: number, lastTurn: number, opts: { capital?: boolean; tight?: boolean } = {}): string {
  if (arrival > lastTurn) return opts.capital ? 'After the game ends' : 'after the game ends';
  const text = opts.capital ? `Done turn ${arrival}` : `done turn ${arrival}`;
  return opts.tight ? text.replaceAll(' ', '\u00a0') : text;
}
