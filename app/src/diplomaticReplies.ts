// Why an AI empire took or turned down your Alliance offer, in one plain line. The AI saves its scoring with the reply
// (`AllianceExplanation::finish` and `explain_response`, crates/ai/src/diplomacy.rs); this reads the heaviest part of it.
import type { PeaceProposal } from './types';

/** A refusal with a reason of its own, whatever the score. */
const REFUSED: Record<string, string> = {
  'The proposer is too close to victory': 'You are too close to winning.',
  'They broke an alliance with us': "They don't trust you after a broken Alliance.",
  'Our plans or treasury prevent this agreement': "It didn't fit their plans or their Gold.",
  'The deal terms prevent this agreement': "They wouldn't agree to those terms.",
};

/** Each part of the AI's score: what it says when it counted for the offer, and when it counted against it. */
export const SCORE_LINES: Record<string, { up?: string; down?: string }> = {
  'Base score': { down: 'They saw too little to gain.' },
  'Shared enemy': { up: 'You are both at War with the same empire.' },
  'Wars joined by either side': { up: 'You would help them in their wars.', down: "They didn't want to join your wars." },
  'We both fight the leader': { up: 'You both fight the empire closest to winning.' },
  'We face the same coalition target': { up: 'You both want to stop the same empire.' },
  'Shared threat': { up: 'The same strong empire threatens you both.' },
  'We are in danger': { up: 'They are in danger and need help.' },
  'Security after the exit discount': { up: 'They feel safer with your army on their side.' },
  'Wars we give up': { down: 'They want to stay free to attack you.' },
  'Shared vision': { down: "They didn't want you to see what they see." },
  'Military passage': { down: "They didn't want your units on their land." },
  'Alliance with the leader': { down: 'You lead the victory race.' },
  'Upkeep cost': { down: 'The upkeep cost them too much.' },
  'Alliances held or committed': { down: 'They already have other Alliances.' },
  'Alliance size': { down: 'The Alliance would have too many empires.' },
  'Ally against a runaway leader': { up: 'You both want to stop the empire that is pulling ahead.' },
  'Coalition against a runaway leader': { up: 'You both want to stop the empire that is pulling ahead.' },
  'Unprepared for war': { down: 'They have too few units to join a war.' },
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
  return best?.line ?? null;
}
