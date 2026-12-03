import { ERA_NAMES, RULES, TECH_NAME } from '../data';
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
  let cumulative = 0;
  let last = 0;
  let stuck = false;
  return queue.map((tech): QueueSlot => {
    const cost = price.get(tech) ?? 0;
    cumulative += cost;
    const remaining = cumulative - r.progress;
    const needed = remaining <= 0 ? 1 : science > 0 ? Math.max(1, Math.ceil(remaining / science)) : null;
    if (needed === null || stuck) { stuck = true; return { tech, cost, turns: null, arrivalTurn: null }; }
    last = Math.max(needed, last + 1);
    return { tech, cost, turns: last, arrivalTurn: turn + last };
  });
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
    if (!ready.length) break;
    const pick = ready[0].t.tech;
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

/** Shift+click: `tech` and everything it waits for move to the front, the rest of the queue keeping its order behind.
 * Path technologies already queued keep the player's order, so the one being researched never changes needlessly. */
export function queueFirst(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], tech: TechId): TechId[] {
  const path = queueThrough(r, [], tech);
  const kept = queue.filter((t) => path.includes(t));
  return legalQueue(r, [...kept, ...path.filter((t) => !kept.includes(t)), ...queue.filter((t) => !path.includes(t))]);
}

/** The tree plans one era ahead, never two: the technologies of `tech`'s foundation eras (E - 2 and
 * earlier) that are neither known nor already queued. Empty when a click may queue its path. */
export function tooFarBlockers(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], tech: TechId): TechId[] {
  const opt = r.catalog.find((t) => t.tech === tech);
  if (!opt || r.known.includes(tech) || queue.includes(tech)) return [];
  const fEra = opt.foundation_era !== undefined ? opt.foundation_era : techFoundationEra(opt.era);
  if (fEra === null) return [];
  const have = new Set<TechId>([...r.known, ...queue]);
  return r.catalog.filter((c) => c.era <= fEra && !have.has(c.tech)).map((c) => c.tech);
}

/** Why a click on `tech` queues nothing, in one short line; null when it can be queued. */
export function tooFarReason(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], tech: TechId): string | null {
  const left = tooFarBlockers(r, queue, tech);
  if (!left.length) return null;
  const eraOf = (t: TechId) => r.catalog.find((c) => c.tech === t)!.era;
  const target = eraName(eraOf(tech)), last = Math.max(...left.map(eraOf));
  if (left.some((t) => eraOf(t) !== last)) {
    return `Too far ahead. ${target} technologies need every technology through the ${eraName(last)} era first: ${left.length} technologies are left.`;
  }
  const names = left.map((t) => TECH_NAME[t]);
  const list = names.length === 1 ? names[0] : names.length <= 4 ? `${names.slice(0, -1).join(', ')} and ${names.at(-1)}` : `${names.slice(0, 3).join(', ')} and ${names.length - 3} more`;
  return `Too far ahead. ${target} technologies need every ${eraName(last)} technology first: ${list} ${names.length === 1 ? 'is' : 'are'} left.`;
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

/** " (Medieval era)" when `tech` lies beyond the viewer's current era, so a locked build says how far off it is; empty otherwise. */
export function requiresEra(view: { research: Pick<ResearchView, 'era' | 'catalog'> }, tech: TechId): string {
  const era = view.research.catalog.find((t) => t.tech === tech)?.era;
  return era !== undefined && era > view.research.era ? ` (${eraName(era)} era)` : '';
}
