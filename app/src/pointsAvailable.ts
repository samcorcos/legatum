// The VP you can score this turn with one click each: the recommended Age card when it scores as this turn resolves
// (one a turn, core `rules::actions::ONE_AGE_CARD_A_TURN`) and a one-time faction act that scores at once (Scorched
// Earth, the New Fire, Share the Learning). The top bar's chip, the end-turn check and the advisor all read this, and
// `recommendedCard` is the one choice of Age card behind all three (issue 2107).
import { missionsOn } from './missions/model';
import { ageCards, pendingAgePayment, tributeFoodPerTurn, type AgeCard } from './ageCards';
import { advisorOrders } from './automation';
import { factionGoalVp } from './data';
import { BROADCAST_OFFER_SLACK, closeToVictory, goalDecisionText } from './goalDecision';
import { pendingAction } from './goalActions';
import { payDanger } from './payDanger';
import { treatiseTurns } from './ui/eraResearch';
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

/**
 * Turns until paying this card scores: 1 when it scores as this turn resolves, null when it would never fill. A Gold,
 * Veterans, Supply or People price scores at once. A Treatise takes the stored Science and then all research
 * (`eraResearch.ts::treatiseTurns`); a Food Tribute takes the cities' surplus Food each turn (rules 136).
 */
export function turnsToScore(view: PlayerView, card: AgeCard): number | null {
  const p = card.price;
  if (p?.price === 'Science') return treatiseTurns(card.current, p.amount, view.economy.science_per_turn.total);
  if (p?.price === 'Food') {
    const perTurn = tributeFoodPerTurn(view);
    return perTurn > 0 ? Math.max(1, Math.ceil(p.amount / perTurn)) : null;
  }
  return 1;
}

/** The Age a Pay order names (core `Action::PayAgeCard`), or null for any other order. */
const payEra = (o: Order): number | null => (o.type === 'Action' && o.action.action === 'PayAgeCard' ? o.action.era : null);

/**
 * The one Age card to pay, for the top bar's chip, the end-turn check and the advisor alike: the card the Hard plan
 * pays this turn, else the oldest ready card that scores this turn, else the oldest ready card. Null when none is ready.
 */
export function recommendedCard(view: PlayerView, cards: readonly AgeCard[], plan?: readonly Order[] | null): AgeCard | null {
  const ready = cards.filter((c) => c.status === 'ready').sort((a, b) => a.era - b.era);
  if (!ready.length) return null;
  const planned = ((plan === undefined ? advisorOrders(view) : plan) ?? []).map(payEra).find((era) => era !== null) ?? null;
  return ready.find((c) => c.era === planned) ?? ready.find((c) => turnsToScore(view, c) === 1) ?? ready[0] ?? null;
}

/** Scorched Earth destroys your improvements and Share the Learning hands every rival free technologies, so each counts
 *  only once its VP would win: the window the turn's offer, the advisor and the Hard plan use (`goalDecision.ts`). */
function instantGoal(view: PlayerView, orders: readonly Order[], vp: number): InstantGoal | null {
  if (missionsOn(view)) return null;
  const a = view.actions;
  const kind: InstantGoal | null = a?.scorched_earth && !a.scorched_earth.blocker && closeToVictory(view, vp, BROADCAST_OFFER_SLACK) ? 'ScorchedEarth'
    : a?.swarm && !a.swarm.blocker ? 'Swarm'
      : a?.broadcast && !a.broadcast.blocker && closeToVictory(view, vp, BROADCAST_OFFER_SLACK) ? 'Broadcast' : null;
  return kind && !pendingAction(orders, kind) ? kind : null;
}

/** The points you can still order this turn; empty once each is ordered, and for a finished game or a fallen empire.
 *  `plan` is the Hard plan for this view (read from the loaded engine by default). */
export function pointsAvailable(view: PlayerView, orders: readonly Order[] = [], errors: readonly OrderError[] = [], plan?: readonly Order[] | null): PointsAvailable {
  const none: PointsAvailable = { vp: 0, sources: [], moreCards: 0 };
  const me = view.players.find((p) => p.id === view.me);
  if (view.finished || !me?.alive) return none;
  const valid = orders.filter((_, i) => !errors.some((e) => e.index === i));
  const sources: PointSource[] = [];
  let moreCards = 0;
  if (!pendingAgePayment(orders, errors)) {
    const cards = ageCards(view, orders, errors);
    // The Hard plan is read only when there is a card to choose between.
    const hard = cards.some((c) => c.status === 'ready') ? (plan === undefined ? advisorOrders(view) : plan) : null;
    const card = recommendedCard(view, cards, hard);
    // "Available" means this turn: a Treatise or Food Tribute the stores cannot cover yet scores turns later. While
    // exposed (`payDanger`) the advisor says to wait, so the card counts only when the Hard plan pays it anyway.
    const planned = (hard ?? []).map(payEra).find((era) => era !== null) ?? null;
    if (card && turnsToScore(view, card) === 1 && (planned === card.era || !payDanger(view))) {
      sources.push({ kind: 'age', vp: card.vp, card, title: `Pay the ${card.name}` });
      moreCards = cards.filter((c) => c !== card && c.status === 'ready' && turnsToScore(view, c) === 1).length;
    }
  }
  const goal = view.faction_goal?.done ? null : instantGoal(view, valid, factionGoalVp(me.faction));
  if (goal) sources.push({ kind: 'goal', vp: factionGoalVp(me.faction), action: goal, title: goalDecisionText(goal, 0).title });
  sources.sort((a, b) => b.vp - a.vp || (a.kind === 'age' ? -1 : 1));
  return { vp: sources.reduce((n, s) => n + s.vp, 0), sources, moreCards };
}

/** "+2 VP available": the chip's words. */
export const availableWords = (vp: number): string => `${vpWords(vp)} available`;
/** "+2 VP", the number and its unit kept together on one line (a non-breaking space). */
export const vpWords = (vp: number): string => `+${vp}\u00a0VP`;

/** "pay the Tribute (1 VP) and enact Scorched Earth (2 VP)": each source and its worth, mid-sentence. */
export function sourceList(points: PointsAvailable): string {
  return points.sources.map((s) => `${s.title.charAt(0).toLowerCase()}${s.title.slice(1)} (${s.vp} VP)`).join(' and ');
}

/** One key per set of sources, so the end-turn check flags a new chance once and does not ask again every turn. */
export const pointsKey = (points: PointsAvailable): string =>
  points.sources.map((s) => (s.kind === 'age' ? `age:${s.card.era}` : `goal:${s.action}`)).sort().join('|');
