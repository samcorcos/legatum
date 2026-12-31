// Why an AI empire took or turned down your Alliance offer: one plain line, and its score part by part. The AI saves its
// scoring with the reply (`AllianceExplanation::finish` and `explain_response`, crates/ai/src/diplomacy.rs).
// Each line and name must be true for every way its part of the score can count.
import type { Breakdown, PeaceProposal } from './types';

type Reply = { proposal: Pick<PeaceProposal, 'explanation'>; accepted: boolean };

/** A refusal with a reason of its own, whatever the score. */
const REFUSED: Record<string, string> = {
  'The proposer is too close to victory': 'You are too close to winning.',
  'They betrayed us': 'You betrayed them, so they refuse.',
  'Our plans or treasury prevent this agreement': 'They have other plans, or not enough Gold.',
  'The deal terms prevent this agreement': "They wouldn't agree to those terms.",
};

/** Each part of the AI's score: its name in the table, and what it says when it counted for the offer or against it. */
export const SCORE_LINES: Record<string, { name: string; up?: string; down?: string }> = {
  'Base score': { name: 'Starting score', down: 'They saw too little to gain.' },
  'betrayed another': { name: 'You betrayed another empire', down: 'You betrayed another empire.' },
  'Left a recent Alliance early': { name: 'You left an Alliance early', down: 'You left an Alliance with them soon after signing it.' },
  'Mission partners': { name: 'Their mission needs an ally', up: 'They need an ally for one of their missions.' },
  'Shared enemy': { name: 'You share an enemy', up: 'You are both at War with the same empire.' },
  'Wars joined by either side': { name: 'Wars you would fight together', up: 'They liked the wars you would fight together.', down: "They didn't want to join your wars." },
  'We both fight the leader': { name: 'You both fight a dangerous rival', up: 'You are both at War with a dangerous rival.' },
  'We face the same coalition target': { name: 'Help against another empire', up: 'They want help against another empire.' },
  'Shared threat': { name: 'A strong empire threatens you both', up: 'The same strong empire threatens you both.' },
  'We are in danger': { name: 'They are in danger', up: 'They are in danger and need help.' },
  'Security after the exit discount': { name: 'Safety from your army', up: "They feel safer if your army can't attack them." },
  'Wars we give up': { name: 'Giving up attacks on you', down: 'They want to stay free to attack you.' },
  'Shared vision': { name: 'Sharing sight with you', down: "They didn't want to share sight with you." },
  'Military passage': { name: 'Your units on their land', down: "They didn't want your units on their land." },
  'Alliance with the leader': { name: 'They see you as the main threat', down: 'They see you as the main threat.' },
  'Upkeep cost': { name: 'Alliance upkeep', down: 'An Alliance would cost them too much Gold.' },
  'Alliances held or committed': { name: 'Their other Alliances and offers', down: 'They have other Alliances or open offers.' },
  'Their mission names our city': { name: 'Your mission names their city', down: 'Your mission is to take one of their cities.' },
  'A mission asks one of us to pay the other': { name: 'A mission asks for a payment', down: 'A mission needs one of you to beat the other and be paid for Peace.' },
  'Alliance size': { name: 'Size of the Alliance', down: 'The Alliance would have too many empires.' },
  'Ally against a runaway leader': { name: 'Stopping the empire that is pulling ahead', up: 'You both want to stop the empire that is pulling ahead.' },
  'Coalition against a runaway leader': { name: 'The same strong empire worries you both', up: 'The same strong empire worries you both.' },
  'Unprepared for war': { name: 'They have too few military units', down: 'They have too few military units to join a war.' },
  'The Iron Guard needs this border': { name: 'They plan a war against you', down: 'They are planning a war against you.' },
  'Deal terms': { name: 'The terms', up: 'They liked the terms.', down: 'They wanted better terms.' },
  'Deal terms force refusal': { name: 'The terms', down: "They wouldn't agree to those terms." },
};

/** A scored part as the AI saves it, "Wars we give up: -35". Its other notes carry no signed number. */
const SCORED = /^(.+): ([+-]\d+)$/;

/** The one line under a reply, or null when the AI saved no scoring or its answer doesn't follow from the score. */
export function replyReason(reply: Reply): string | null {
  const { score, reasons } = reply.proposal.explanation ?? { score: null, reasons: [] };
  const refused = reply.accepted ? undefined : reasons.find((r) => r in REFUSED);
  if (refused) return REFUSED[refused];
  // Declined on a passing score: something else stopped it, so no part of the score is the reason.
  if (score === null || reply.accepted !== score >= 0) return null;
  let best: { size: number; line: string } | null = null;
  for (const reason of reasons) {
    const [, label, value] = SCORED.exec(reason) ?? [];
    const line = label && SCORE_LINES[label]?.[reply.accepted ? 'up' : 'down'];
    const size = reply.accepted ? Number(value) : -Number(value);
    // "Base score" is on every Alliance: it is the reason only when nothing else counted against the offer.
    const weight = label === 'Base score' ? 0.5 : size;
    if (line && size > 0 && weight > (best?.size ?? 0)) best = { size: weight, line };
  }
  // A long scoring folds its last parts into one sum. When that outweighs the best listed part, name none.
  const rest = Number(reasons.map((r) => /^Other factors: ([+-]\d+)$/.exec(r)?.[1]).find(Boolean) ?? 0);
  return best && (reply.accepted ? rest : -rest) <= best.size ? best.line : null;
}

/** The AI's score part by part, or null when it saved none, or an older game's parts don't add up. `note` says how the total settled the answer; it is null when it didn't and the line above already says what did. */
export function replyScore(reply: Reply): { table: Breakdown; note: string | null } | null {
  const { score, reasons } = reply.proposal.explanation ?? { score: null, reasons: [] };
  if (score === null) return null;
  const parts = reasons.flatMap((reason): Breakdown['parts'] => {
    const [, label, value] = SCORED.exec(reason) ?? [];
    return label ? [[SCORE_LINES[label]?.name ?? 'Everything else', Number(value)]] : [];
  });
  if (parts.reduce((sum, [, value]) => sum + value, 0) !== score) return null;
  const note = reply.accepted === score >= 0 ? 'They accept at 0 or more.' : replyReason(reply) ? null : 'Something else settled their answer.';
  return { table: { parts, total: score }, note };
}
