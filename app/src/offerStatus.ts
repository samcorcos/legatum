/**
 * What the Diplomacy panel says about offers between the viewer's team and one empire, from data the
 * app already has (the view and the session's turn reports; no core state): who is hidden until met,
 * why its offers wait, which recent offers were turned down or lapsed, and which queued order a new
 * one would replace (one ordinary order per empire, one reply per call).
 */
import { replyReason, replyScore } from './diplomaticReplies';
import type { Event, Order, PeaceProposal, PlayerView, TeamId } from './types';
import { diplomacySlot, sameDiplomaticAction, treatyLabel } from './diplomacy';
import { declaredWarTeams, empireTitle } from './empires';
import { possessiveName, upperFirst } from './plural';
import { withThe } from './resources';

/**
 * An empire the viewer's team hasn't met is hidden in Diplomacy, as in the rivals table: no row, name or
 * actions, unless the two are at War or the viewer has queued a valid declaration on it. A save from before
 * first contact has no record and treats every empire as met.
 */
export function hiddenEmpire(view: PlayerView, team: TeamId, orders: readonly Order[] = [], errors?: readonly { index: number }[]): boolean {
  const met = view.diplomacy?.met;
  if (!met || met.includes(team) || team === view.team) return false;
  const atWar = view.diplomacy.relations.some((r) => r.state === 'War' && ((r.a === team && r.b === view.team) || (r.b === team && r.a === view.team)));
  return !atWar && !declaredWarTeams(orders, errors).includes(team);
}

/** The offer still waiting between the viewer's team and `team` (core keeps one per pair). */
export function pendingOffer(view: PlayerView, team: TeamId): PeaceProposal | undefined {
  return view.diplomacy.proposals.find((p) => (p.from === view.team && p.to === team) || (p.from === team && p.to === view.team));
}

/**
 * Why `team`'s offers wait while another offer between the two is open, in place of core's bare
 * "You already have an open offer with them": "Waiting for Athens’ answer to your Open Borders
 * offer, due turn 6." Null when no offer is open.
 */
export function pendingOfferReason(view: PlayerView, team: TeamId, phone = false): string | null {
  const p = pendingOffer(view, team);
  if (!p) return null;
  const them = withThe(empireTitle(view, team));
  const kind = treatyLabel(p.kind);
  return p.from === view.team
    ? `Waiting for ${possessiveName(them)} answer to your ${kind} offer, due turn\u00a0${p.respond_by}.`
    // The phone has no Empires list: the offer waits on the empire's own page.
    : phone ? `Answer ${possessiveName(them)} ${kind} offer first.`
      : `${upperFirst(possessiveName(them))} ${kind} offer waits for your answer under Empires, due turn\u00a0${p.respond_by}.`;
}

/** Core's reason for an offer blocked by another open offer between the pair. */
export const OUTSTANDING = 'You already have an open offer with them';

/** How many turns a turned-down or lapsed offer stays on its empire's row. */
export const OUTCOME_TURNS = 5;

export interface OfferOutcome { turn: number; text: string; kind: 'declined' | 'lapsed' | 'ended';
  /** Why an AI declined an Alliance, in one plain line. */ why?: string | null;
  /** The score behind that answer, part by part. */ score?: ReturnType<typeof replyScore> }

/**
 * Our recent offers to `team` that ended without a deal, newest first, from the session's turn reports
 * (`reportHistory`, this seat's events): "Declined your Open Borders offer · turn 5". Each shows for
 * `OUTCOME_TURNS` turns after it, and not once a newer offer of the same kind is open.
 */
export function recentOfferOutcomes(view: PlayerView, reports: readonly { events: Event[][] }[], seat: number, team: TeamId): OfferOutcome[] {
  const out: OfferOutcome[] = [];
  const open = pendingOffer(view, team);
  for (const report of reports) for (const e of report.events[seat] ?? []) {
    if (e.type !== 'ProposalRejected' && e.type !== 'ProposalExpired' && e.type !== 'ProposalInvalidated') continue;
    const p = e.proposal;
    if (p.from !== view.team || p.to !== team || e.effective_turn + OUTCOME_TURNS <= view.turn) continue;
    if (open && open.from === view.team && (open.kind ?? 'Peace') === (p.kind ?? 'Peace')) continue;
    const kind = treatyLabel(p.kind);
    out.push(e.type === 'ProposalRejected' ? { turn: e.effective_turn, kind: 'declined', text: `Declined your ${kind} offer · turn\u00a0${e.effective_turn}`, why: replyReason({ proposal: p, accepted: false }), score: replyScore({ proposal: p, accepted: false }) }
      : e.type === 'ProposalExpired' ? { turn: e.effective_turn, kind: 'lapsed', text: `Didn’t answer your ${kind} offer · turn\u00a0${e.effective_turn}` }
      : { turn: e.effective_turn, kind: 'ended', text: `Your ${kind} offer ended: ${e.type === 'ProposalInvalidated' ? e.reason : 'no deal'} · turn\u00a0${e.effective_turn}` });
  }
  // One line per offer, newest first (a replayed turn's report replaces its old entry, so none repeats).
  return out.sort((a, b) => b.turn - a.turn);
}

/** The words for a queued diplomatic order a new one would replace: "your Open Borders offer". */
function queuedNoun(view: PlayerView, order: Order): string {
  switch (order.type) {
    case 'ProposeTreaty': return `your ${treatyLabel(order.kind)} offer`;
    case 'DeclareWar': return 'your declaration of War';
    case 'BreakTreaty': return order.agreement === 'OpenBorders' ? 'closing the borders' : 'leaving the Alliance';
    case 'RespondToProposal': {
      if (typeof diplomacySlot(view, order) === 'string') return 'your reply to the call to arms';
      const p = view.diplomacy.proposals.find((x) => x.id === order.proposal);
      return `your ${order.accept ? 'acceptance' : 'refusal'} of their ${p ? treatyLabel(p.kind) : 'offer'}${p ? ' offer' : ''}`;
    }
    case 'WithdrawProposal': return 'withdrawing your offer';
    default: return 'your queued order';
  }
}

/**
 * What queuing `order` would replace, as the button's
 * in-place note ("Replaces your Open Borders offer"). Null when nothing toward that empire is queued,
 * or the queued order is this one.
 */
export function replacesText(view: PlayerView, orders: readonly Order[], order: Order): string | null {
  const slot = diplomacySlot(view, order);
  if (slot === null) return null;
  const queued = orders.find((o) => diplomacySlot(view, o) === slot && !sameDiplomaticAction(o, order));
  return queued ? `Replaces ${queuedNoun(view, queued)}` : null;
}
