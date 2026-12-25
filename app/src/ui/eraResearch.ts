import { ERA_NAMES, RULES } from '../data';
import { pendingAgePayment } from '../ageCards';
import type { AgePrice, Order, OrderError, ResearchView, TechId, TechOption } from '../types';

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
export function queueSchedule(r: ResearchView, queue: readonly TechId[], science: number, turn: number, owed: number | null = null): QueueSlot[] {
  const price = new Map(r.catalog.map((t) => [t.tech, t.cost.total]));
  // A Treatise being paid takes the bank and each turn's Science first; any overpayment returns to the
  // bank and research resumes the turn after it fills (core `process_research`, `objectives::finish_treatise`).
  // An active Treatise already paid in full (it filled on a turn another Age scored) still takes one
  // more turn, and its overpayment (negative `owed`) returns to the bank.
  const fill = treatiseTurns(r.progress, owed, science);
  const floor = fill === null ? null : fill + 1;
  let cumulative = 0;
  let last = 0;
  let stuck = false;
  return queue.map((tech): QueueSlot => {
    const cost = price.get(tech) ?? 0;
    cumulative += cost;
    const remaining = (owed ?? 0) + cumulative - r.progress;
    const needed = floor === null ? null : remaining <= 0 ? floor : science > 0 ? Math.max(floor, Math.ceil(remaining / science)) : null;
    if (needed === null || stuck) { stuck = true; return { tech, cost, turns: null, arrivalTurn: null }; }
    last = Math.max(needed, last + 1);
    return { tech, cost, turns: last, arrivalTurn: turn + last };
  });
}

/** Turns a running Treatise still takes all Science, counting the bank it is paid first: 0 with none, null if it never fills.
 *  An active Treatise always takes at least this turn, even one already paid in full. */
export function treatiseTurns(progress: number, owed: number | null, science: number): number | null {
  if (owed === null) return 0;
  if (progress >= owed) return 1;
  return science > 0 ? Math.ceil((owed - progress) / science) : null;
}

/** Science this empire's active Treatise still needs (price less paid; negative once overpaid), null with none. */
export function unpaidTreatise(view: { me: number | string; players: readonly { id: number | string; treatise?: { price: number; paid: number } | null }[] }): number | null {
  const t = view.players.find((p) => p.id === view.me)?.treatise;
  return t ? t.price - t.paid : null;
}

type ForecastView = Parameters<typeof unpaidTreatise>[0] & { research: ResearchView; turn: number; economy: { science_per_turn: { total: number } } };

type OrderedView = ForecastView & {
  players: readonly { id: number | string; treatise?: { era?: number; price: number; paid: number } | null }[];
  eras?: readonly { era: number; objectives: readonly { price?: AgePrice | null }[] }[];
};

/**
 * The view every research forecast reads, with this turn's Treatise order applied. A valid Pay order for a
 * Science Age card resolves before research (core `objectives::pay`, then `process_research`): the stored
 * Science pays it first. If the bank covers the price the card scores at once and research goes on with
 * what is left; otherwise the Treatise starts with the whole bank and takes this turn's Science too.
 * A refused order, or none, leaves the view unchanged, so cancelling the order restores the old dates.
 */
export function withOrderedTreatise<V extends OrderedView>(view: V, orders: readonly Order[] = [], errors: readonly OrderError[] = []): V {
  const queued = pendingAgePayment(orders, errors);
  if (!queued || unpaidTreatise(view) !== null) return view;
  const price = view.eras?.find((e) => e.era === queued.action.era)?.objectives[0]?.price;
  if (price?.price !== 'Science') return view;
  const bank = Math.max(0, view.research.progress);
  if (bank >= price.amount) return { ...view, research: { ...view.research, progress: bank - price.amount } };
  const treatise = { era: queued.action.era, price: price.amount, paid: bank };
  return { ...view, research: { ...view.research, progress: 0 }, players: view.players.map((p) => (p.id === view.me ? { ...p, treatise } : p)) };
}

/** Turns until one tech is known if researched next: the same forecast as a one-tech queue, so every screen agrees. */
export function techTurns(view: ForecastView, tech: TechId): number | null {
  return queueSchedule(view.research, [tech], view.economy.science_per_turn.total, view.turn, unpaidTreatise(view))[0]?.turns ?? null;
}

/** Stored Science that will count toward research: what is left once the running Treatise is paid from the bank. */
export function researchProgress(view: ForecastView): number {
  return Math.max(0, view.research.progress - (unpaidTreatise(view) ?? 0));
}

/** The running Treatise's pause: how many more turns it takes all Science (null if it never fills), or null with none. */
export function treatisePause(view: ForecastView): { turns: number | null; resumes: number | null } | null {
  const owed = unpaidTreatise(view);
  if (owed === null) return null;
  const turns = treatiseTurns(view.research.progress, owed, view.economy.science_per_turn.total);
  return { turns, resumes: turns === null ? null : view.turn + turns };
}

/** The one-line Treatise notice for research screens, null with no Treatise being paid. */
export function treatiseNotice(view: ForecastView, watching = false): string | null {
  const pause = treatisePause(view);
  if (!pause) return null;
  const n = pause.turns, whose = watching ? 'The' : 'Your';
  if (n === null) return `${whose} Treatise takes all Science; research waits until it is paid.`;
  return `${whose} Treatise takes all Science ${n === 1 ? 'this turn' : `for ${n} more turns`}; research resumes on turn ${pause.resumes}.`;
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
