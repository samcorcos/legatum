// The VP you can score this turn with one click each: the best Age card you can pay (one a turn, core
// `rules::actions::ONE_AGE_CARD_A_TURN`) and a one-time faction act that scores at once (Scorched Earth, the New
// Fire, Share the Learning). The top bar's chip, the end-turn check and the advisor all read this (issue 2107).
import { ageCards, pendingAgePayment, readyCard, type AgeCard } from './ageCards';
import { factionGoalVp } from './data';
import { BROADCAST_OFFER_SLACK, closeToVictory, goalDecisionText } from './goalDecision';
import { pendingAction } from './goalActions';
import type { Order, OrderError, PlayerView } from './types';

/** A faction act that scores its VP the turn it resolves (kept for good). Goals that count toward VP are left out. */
export type InstantGoal = 'Swarm' | 'Broadcast' | 'ScorchedEarth';

export type PointSource =
  | { kind: 'age'; vp: number; card: AgeCard; title: string }
  | { kind: 'goal'; vp: number; action: InstantGoal; title: string };

export interface PointsAvailable {
  /** Every source added up: they can all be ordered in the same turn. */
  vp: number;
  /** The leading source first (most VP, an Age card on a tie): the one the call to action opens. */
  sources: PointSource[];
  /** Ready Age cards beyond the one counted: only one can be paid a turn. */
  moreCards: number;
}

/** Share the Learning hands every rival free technologies, so it counts only once its VP would win: the window the
 *  turn's offer, the advisor and the Hard plan use. */
function instantGoal(view: PlayerView, orders: readonly Order[], vp: number): InstantGoal | null {
  const a = view.actions;
  const kind: InstantGoal | null = a?.scorched_earth && !a.scorched_earth.blocker ? 'ScorchedEarth'
    : a?.swarm && !a.swarm.blocker ? 'Swarm'
      : a?.broadcast && !a.broadcast.blocker && closeToVictory(view, vp, BROADCAST_OFFER_SLACK) ? 'Broadcast' : null;
  return kind && !pendingAction(orders, kind) ? kind : null;
}

/** The points you can still order this turn; empty once each is ordered, and for a finished game or a fallen empire. */
export function pointsAvailable(view: PlayerView, orders: readonly Order[] = [], errors: readonly OrderError[] = []): PointsAvailable {
  const none: PointsAvailable = { vp: 0, sources: [], moreCards: 0 };
  const me = view.players.find((p) => p.id === view.me);
  if (view.finished || !me?.alive) return none;
  const valid = orders.filter((_, i) => !errors.some((e) => e.index === i));
  const sources: PointSource[] = [];
  let moreCards = 0;
  if (!pendingAgePayment(orders, errors)) {
    const cards = ageCards(view, orders, errors);
    const card = readyCard(cards);
    if (card) {
      sources.push({ kind: 'age', vp: card.vp, card, title: `Pay the ${card.name}` });
      moreCards = cards.filter((c) => c.status === 'ready').length - 1;
    }
  }
  const goal = view.faction_goal?.done ? null : instantGoal(view, valid, factionGoalVp(me.faction));
  if (goal) sources.push({ kind: 'goal', vp: factionGoalVp(me.faction), action: goal, title: goalDecisionText(goal, 0).title });
  sources.sort((a, b) => b.vp - a.vp || (a.kind === 'age' ? -1 : 1));
  return { vp: sources.reduce((n, s) => n + s.vp, 0), sources, moreCards };
}

/** "+2 VP available": the chip's words. */
export const availableWords = (vp: number): string => `+${vp} VP available`;

/** "pay the Tribute (1 VP) and enact Scorched Earth (2 VP)": each source and its worth, mid-sentence. */
export function sourceList(points: PointsAvailable): string {
  return points.sources.map((s) => `${s.title.charAt(0).toLowerCase()}${s.title.slice(1)} (${s.vp} VP)`).join(' and ');
}

/** One key per set of sources, so the end-turn check flags a new chance once and does not ask again every turn. */
export const pointsKey = (points: PointsAvailable): string =>
  points.sources.map((s) => (s.kind === 'age' ? `age:${s.card.era}` : `goal:${s.action}`)).sort().join('|');
