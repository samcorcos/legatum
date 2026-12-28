// What the phone's Research page shows, without JSX (docs/design/phone-native/02-spec.md, section 10): the eras as
// lists of technology cards, each card's state and one line, and what Research and + Queue would do to the queue.
// The queue rules are the research screens' own (`ui/eraResearch.ts`), so every screen queues the same way.
import { techName } from '../../../data';
import type { ResearchView, TechId } from '../../../types';
import { arrivalText, eraName, eraNumeral, legalQueue, queueSchedule, queueThrough, researchCatalog, type QueueSlot } from '../../../ui/eraResearch';

export type CardState = 'known' | 'researching' | 'queued' | 'available' | 'locked';

export interface TechCard {
  tech: TechId;
  name: string;
  era: number;
  cost: number;
  state: CardState;
  /** 1-based place in the queue, null when not queued. */
  order: number | null;
  /** The turn a queued technology arrives, null when not queued or with no Science. */
  arrival: number | null;
  /** Direct prerequisites not yet known (a locked card names them). */
  needs: TechId[];
  /** Older-era foundation technologies not yet known. */
  older: TechId[];
}

export interface EraSection {
  era: number;
  /** `VI · Machine Age` */
  title: string;
  numeral: string;
  known: number;
  total: number;
  cards: TechCard[];
}

/** Every era of this empire's catalog, in order, each technology with its state and its place in the queue. */
export function eraSections(r: ResearchView, queue: readonly TechId[], schedule: readonly QueueSlot[], industry = false): EraSection[] {
  const known = new Set(r.known);
  const eras = new Map<number, TechCard[]>();
  for (const t of researchCatalog(r)) {
    const done = known.has(t.tech), n = done ? -1 : queue.indexOf(t.tech);
    const state: CardState = done ? 'known' : n === 0 ? 'researching' : n > 0 ? 'queued' : t.researchable ? 'available' : 'locked';
    const card: TechCard = {
      tech: t.tech, name: techName(t.tech, industry), era: t.era, cost: t.cost.total, state,
      order: n >= 0 ? n + 1 : null, arrival: n >= 0 ? schedule[n]?.arrivalTurn ?? null : null,
      needs: (t.missing_prerequisites ?? []).filter((p) => !known.has(p)),
      older: (t.missing_foundations ?? []).filter((p) => !known.has(p)),
    };
    eras.set(t.era, [...(eras.get(t.era) ?? []), card]);
  }
  return [...eras].sort(([a], [b]) => a - b).map(([era, cards]) => ({
    era, numeral: eraNumeral(era), title: `${eraNumeral(era)} · ${eraName(era)}`,
    known: cards.filter((c) => c.state === 'known').length, total: cards.length, cards,
  }));
}

/** Research: this technology (after any route it needs) goes first; the rest of the queue keeps its order behind it. */
export function researchNow(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], tech: TechId): TechId[] {
  const route = queueThrough(r, [], tech);
  return legalQueue(r, [...route, ...queue.filter((t) => !route.includes(t))]);
}

/** + Queue: this technology at the end, with whatever it still needs just before it. */
export function queueLast(r: Pick<ResearchView, 'catalog' | 'known'>, queue: readonly TechId[], tech: TechId): TechId[] {
  return queueThrough(r, queue, tech);
}

/** When a technology that is not queued would arrive if it were researched now, route included; null with no Science.
 *  `needs` counts that same route (every unknown technology ahead of it, queued or not), so the date and the count it
 *  quotes (`turn 422, counting the 16 it needs`) always describe one route. */
export function arrivalIfStarted(r: ResearchView, tech: TechId, science: number, turn: number, owed: number | null): { turns: number | null; arrival: number | null; needs: number } {
  const route = queueThrough(r, [], tech);
  const slot = queueSchedule(r, route, science, turn, owed).at(-1);
  return { turns: slot?.turns ?? null, arrival: slot?.arrivalTurn ?? null, needs: route.length - 1 };
}

/** The dock's lines: `2 queued` and the names in order; one line when nothing is (the now card says what to do). */
export function dockLines(queue: readonly TechId[], schedule: readonly QueueSlot[], lastTurn: number, complete = false, goal: TechId | null = null, industry = false): { head: string; names: string } {
  if (!queue.length) return { head: complete ? 'Every technology is known' : goal ? `Heading for ${techName(goal, industry)}` : 'Nothing queued', names: '' };
  const last = schedule[queue.length - 1]?.arrivalTurn;
  // A turn after the last one is never named (legatum-ui, issue 2133).
  return { head: `${queue.length} queued${!last ? '' : ` · ${arrivalText(last, lastTurn)}`}`, names: queue.map((t) => techName(t, industry)).join(', ') };
}

/** The ordinal a queued card's open view says (`Queued second`). */
export function queuedWords(order: number): string {
  const words = ['first', 'second', 'third', 'fourth', 'fifth', 'sixth', 'seventh', 'eighth', 'ninth', 'tenth'];
  return order === 1 ? 'Researching now' : `Queued ${words[order - 1] ?? `${order}th`}`;
}
