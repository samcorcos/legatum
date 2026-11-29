import { ERA_NAMES, TECH_DIFFUSION_MAX, TECH_DIFFUSION_PER_EMPIRE } from '../data';
import type { Breakdown, PlayerId, ResearchView, TechId, TechOption } from '../types';

// Research presentation and unsent queue projections consume the requirements exported by core.

const ERA_NUMERALS = ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX'] as const;
export const eraName = (era: number) => ERA_NAMES[era] ?? `Era ${era + 1}`;
export const eraNumeral = (era: number) => ERA_NUMERALS[era] ?? String(era + 1);

type EraState = 'past' | 'current' | 'locked';
export interface EraRow {
  era: number;
  name: string;
  numeral: string;
  total: number;
  known: number;
  state: EraState;
  /** The era's techs in research order, for the read-only peek at a later era. */
  techs: TechId[];
}

/** The techs this empire's research screens show: every tech but those its faction skips (they give it nothing). */
export function researchCatalog(r: ResearchView): TechOption[] {
  const skipped = new Set(r.skipped ?? []);
  return r.catalog.filter((t) => !skipped.has(t.tech));
}

/** One row per era: Ancient first. The current era is the first that still has an unknown tech. */
export function eraRows(r: ResearchView): EraRow[] {
  const known = new Set(r.known);
  const byEra = new Map<number, TechOption[]>();
  for (const t of researchCatalog(r)) byEra.set(t.era, [...(byEra.get(t.era) ?? []), t]);
  const eras = [...new Set([...byEra.keys(), r.era])].sort((a, b) => a - b);
  return eras.map((era): EraRow => {
    const techs = (byEra.get(era) ?? []).map((t) => t.tech);
    return {
      era, name: eraName(era), numeral: eraNumeral(era),
      total: era === r.era && r.era_total ? r.era_total : techs.length,
      known: techs.filter((t) => known.has(t)).length,
      state: era < r.era ? 'past' : era === r.era ? 'current' : 'locked',
      techs,
    };
  });
}

/** The current era's cards: every tech of the era, known ones included, in research order. */
export function currentEraTechs(r: ResearchView): TechOption[] {
  return researchCatalog(r).filter((t) => t.era === r.era);
}

/** Who entered each era first, as the empire's id: `era_firsts` is public. */
export function eraFirst(r: ResearchView, era: number): PlayerId | null {
  return r.era_firsts.find(([e]) => e === era)?.[1] ?? null;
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

/** "Turn 24 · in 6 turns", the forecast line of a queued tech. */
export function arrivalText(slot: Pick<QueueSlot, 'turns' | 'arrivalTurn'>, noScience = false): string {
  if (slot.turns === null || slot.arrivalTurn === null) return noScience ? 'No Science yet' : 'Needs Science';
  return `Turn ${slot.arrivalTurn} · in ${turnsText(slot.turns)}`;
}

// ---- Queue edits -----------------------------------------------------------------------------

/** Swap an entry with its neighbour (`by` is -1 to move earlier, +1 later). Out-of-range moves change nothing. */
export function moveInQueue<T>(queue: readonly T[], index: number, by: -1 | 1): T[] {
  const to = index + by;
  if (index < 0 || index >= queue.length || to < 0 || to >= queue.length) return [...queue];
  const next = [...queue];
  [next[index], next[to]] = [next[to], next[index]];
  return next;
}

/** The tech to the front, the rest keeping their order behind it. */
export function researchFirst(queue: readonly TechId[], tech: TechId): TechId[] {
  return [tech, ...queue.filter((t) => t !== tech)];
}

/** Add to the end unless it is already queued. */
export function appendToQueue(queue: readonly TechId[], tech: TechId): TechId[] {
  return queue.includes(tech) ? [...queue] : [...queue, tech];
}

// ---- Queueing across eras -------------------------------------------------------------------
// Core `eras::queue_gap`: a later-era tech may be queued only behind every unknown tech of the eras before
// it, so the queue is researched in era order and the strict gate still holds when each one comes up.

/** The first era with an unknown tech, for an empire knowing `known`. */
function openEra(r: Pick<ResearchView, 'catalog'>, known: ReadonlySet<TechId>): number {
  let era = Infinity;
  for (const t of r.catalog) if (!known.has(t.tech) && t.era < era) era = t.era;
  return era === Infinity ? Math.max(0, ...r.catalog.map((t) => t.era)) : era;
}

/** The era `queue[index]` must wait behind (it breaks the gate there), or null when it is legal at its place. */
export function queueGap(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], index: number): number | null {
  const ahead = new Set([...r.known, ...queue.slice(0, index)]);
  const option = r.catalog.find(t => t.tech === queue[index]);
  if (option?.prerequisites !== undefined) {
    const missing = [...option.prerequisites, ...(option.missing_foundations ?? [])].find(t => !ahead.has(t));
    return missing ? r.catalog.find(t => t.tech === missing)?.era ?? 0 : null;
  }
  const era = r.catalog.find((t) => t.tech === queue[index])?.era ?? 0;
  const open = openEra(r, ahead);
  return era > open ? open : null;
}

/** The queue cut at the first tech that breaks the gate: what is left after a removal or a move. */
export function legalQueue(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[]): TechId[] {
  if (r.catalog.every(t => t.prerequisites !== undefined)) {
    const result: TechId[] = [];
    for (const tech of queue) if (!r.known.includes(tech) && !result.includes(tech) && queueGap(r, [...result, tech], result.length) === null) result.push(tech);
    return result;
  }
  const cut = queue.findIndex((_, i) => queueGap(r, queue, i) !== null);
  return cut < 0 ? [...queue] : queue.slice(0, cut);
}

/** The unknown, unqueued techs of the eras before `tech`'s, in era order and cheapest first in each era:
 * what must be queued before it. Empty for a tech of the current era. */
export function missingBefore(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], tech: TechId): TechId[] {
  const option = r.catalog.find(t => t.tech === tech);
  if (option?.prerequisites !== undefined) {
    // Traverse metadata, not game rules: Rust chooses both direct edges and older foundations.
    // Pending orders are not in ResearchView, so preserve the actual local queue rather than a saved prefix.
    const have = new Set([...r.known, ...queue]);
    const visiting = new Set<TechId>();
    const path: TechId[] = [];
    const visit = (id: TechId) => {
      if (have.has(id)) return;
      if (visiting.has(id)) throw new Error('Cyclic research requirements');
      const item = r.catalog.find(t => t.tech === id);
      if (!item) throw new Error(`Unknown research requirement: ${id}`);
      visiting.add(id);
      for (const before of [...(item.missing_foundations ?? []), ...(item.prerequisites ?? [])]) visit(before);
      visiting.delete(id); have.add(id); path.push(id);
    };
    visit(tech);
    return path.filter(t => t !== tech);
  }
  const era = r.catalog.find((t) => t.tech === tech)?.era ?? 0;
  const have = new Set([...r.known, ...queue]);
  return r.catalog.filter((t) => t.era < era && !have.has(t.tech))
    .map((t, i) => ({ t, i }))
    .sort((a, b) => a.t.era - b.t.era || a.t.cost.total - b.t.cost.total || a.i - b.i)
    .map(({ t }) => t.tech);
}

/** Queue `tech` at the end, with every tech it must wait behind queued just before it. */
export function queueThrough(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], tech: TechId): TechId[] {
  if (queue.includes(tech) || r.known.includes(tech)) return [...queue];
  return [...queue, ...missingBefore(r, queue, tech), tech];
}

/** Take `tech` out of the queue, and any later-era tech that was waiting behind it. */
export function removeFromQueue(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], tech: TechId): TechId[] {
  return legalQueue(r, queue.filter((t) => t !== tech));
}

export function queueRemovalHint(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], tech: TechId): string {
  return queue.length - removeFromQueue(r, queue, tech).length > 1
    ? 'Remove from the queue, including technologies that need it.'
    : 'Remove from the queue';
}

/** The auto-order: every researchable tech, cheapest first (discounted ones lead), ties in the era's order. */
export function cheapestFirst(r: ResearchView): TechId[] {
  return researchCatalog(r).filter((t) => t.researchable)
    .map((t, i) => ({ t, i }))
    .sort((a, b) => a.t.cost.total - b.t.cost.total || a.i - b.i)
    .map(({ t }) => t.tech);
}

// ---- Cost text -------------------------------------------------------------------------

export interface CostParts {
  total: number;
  /** The listed price before diffusion. */
  base: number;
  diffusion: { percent: number; empires: number } | null;
}

/** Read the cost breakdown the core sends: "Listed cost", "Tech diffusion (N empires know it)". */
export function costParts(cost: Breakdown): CostParts {
  const part = (label: RegExp) => cost.parts.find(([l]) => label.test(l));
  const base = part(/^Listed cost/)?.[1] ?? cost.total;
  const diffusion = part(/^Tech diffusion/);
  const empires = Number(diffusion?.[0].match(/\((\d+) empires? know/)?.[1] ?? 0);
  // The rule's own percent, not the rounded Science it took off: a 16-Science tech at 20% loses 4, which is 25% of it.
  const percent = diffusion && diffusion[1] < 0 ? Math.min(empires * TECH_DIFFUSION_PER_EMPIRE, TECH_DIFFUSION_MAX) : 0;
  return {
    total: cost.total, base,
    diffusion: empires > 0 && percent > 0 ? { percent, empires } : null,
  };
}

/** "−30%: known by 3 empires" for the card's discount line. */
export function diffusionLine(p: CostParts): string | null {
  return p.diffusion ? `−${p.diffusion.percent}%: known by ${p.diffusion.empires} empire${p.diffusion.empires === 1 ? '' : 's'}` : null;
}

/** " (Medieval era)" when `tech` lies beyond the viewer's current era, so a locked build says how far off it is; empty otherwise. */
export function requiresEra(view: { research: Pick<ResearchView, 'era' | 'catalog'> }, tech: TechId): string {
  const era = view.research.catalog.find((t) => t.tech === tech)?.era;
  return era !== undefined && era > view.research.era ? ` (${eraName(era)} era)` : '';
}
