// Why an AI empire took or turned down your Alliance offer, in one plain line. The AI saves its scoring with the reply
// (`AllianceExplanation::finish` and `explain_response`, crates/ai/src/diplomacy.rs); this reads the heaviest part it lists.
// Each line must be true for every way its part of the score can count.
import type { PeaceProposal } from './types';

/** A refusal with a reason of its own, whatever the score. */
const REFUSED: Record<string, string> = {
  'The proposer is too close to victory': 'You are too close to winning.',
  'They broke an alliance with us': 'You broke an Alliance with them, so they refuse.',
  'Our plans or treasury prevent this agreement': 'They have other plans, or not enough Gold.',
  'The deal terms prevent this agreement': "They wouldn't agree to those terms.",
};

/** Each part of the AI's score: what it says when it counted for the offer, and when it counted against it. */
export const SCORE_LINES: Record<string, { up?: string; down?: string }> = {
  'Base score': { down: 'They saw too little to gain.' },
  'Shared enemy': { up: 'You are both at War with the same empire.' },
  'Wars joined by either side': { up: 'They liked the wars you would fight together.', down: "They didn't want to join your wars." },
  'We both fight the leader': { up: 'You are both at War with a dangerous rival.' },
  'We face the same coalition target': { up: 'They want help against another empire.' },
  'Shared threat': { up: 'The same strong empire threatens you both.' },
  'We are in danger': { up: 'They are in danger and need help.' },
  'Security after the exit discount': { up: "They feel safer if your army can't attack them." },
  'Wars we give up': { down: 'They want to stay free to attack you.' },
  'Shared vision': { down: "They didn't want to share sight with you." },
  'Military passage': { down: "They didn't want your units on their land." },
  'Alliance with the leader': { down: 'They see you as the main threat.' },
  'Upkeep cost': { down: 'An Alliance would cost them too much Gold.' },
  'Alliances held or committed': { down: 'They have other Alliances or open offers.' },
  'Alliance size': { down: 'The Alliance would have too many empires.' },
  'Ally against a runaway leader': { up: 'You both want to stop the empire that is pulling ahead.' },
  'Coalition against a runaway leader': { up: 'The same strong empire worries you both.' },
  'Unprepared for war': { down: 'They have too few military units to join a war.' },
  'The Iron Guard needs this border': { down: 'They are planning a war against you.' },
  'Deal terms': { up: 'They liked the terms.', down: 'They wanted better terms.' },
  'Deal terms force refusal': { down: "They wouldn't agree to those terms." },
};

/** The one line under a reply, or null when the AI saved no scoring or its answer doesn't follow from the score. */
export function replyReason(reply: { proposal: Pick<PeaceProposal, 'explanation'>; accepted: boolean }): string | null {
  const { score, reasons } = reply.proposal.explanation ?? { score: null, reasons: [] };
  const refused = reply.accepted ? undefined : reasons.find((r) => r in REFUSED);
  if (refused) return REFUSED[refused];
  // Declined on a passing score: something else stopped it, so no part of the score is the reason.
  if (score === null || reply.accepted !== score >= 0) return null;
  let best: { size: number; line: string } | null = null;
  for (const reason of reasons) {
    const [, label, value] = /^(.+): ([+-]\d+)$/.exec(reason) ?? [];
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
