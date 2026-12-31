// Plain one-line definitions of the diplomatic states, shown first wherever a player meets them
// (offer rows and the answering table, Offer buttons, relation headers, the Guide), with the full rules one click further.
// Numbers come from the core snapshot (rules.generated.json).
import { RULES } from './data';
import type { PlayerView, TeamId } from './types';

const { Alliance, guaranteeTurns } = RULES.treaty;

/** Alliance terms: upkeep for each city of the smallest empire in it, and the early-exit cost. */
export function allianceTerms() {
  return {
    upkeep: Alliance.upkeep,
    breachCost: Alliance.breachCost,
    protectedTurns: Alliance.protectedTurns,
    betrayalTurns: Alliance.betrayalTurns,
  };
}

/**
 * Gold a turn an Alliance between your team and `partner` costs each empire, before any waiver: the engine's own quote on the
 * Alliance action it lists for every living empire you have met, allies included. Undefined when it lists none.
 */
export function allianceUpkeep(view: Pick<PlayerView, 'diplomacy'>, partner: TeamId): number | undefined {
  return view.diplomacy?.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Alliance' && a.order.to === partner)?.upkeep;
}

export const ALLIANCE_SHARES = 'Allies defend each other at once, and each ally chooses whether to join the other’s wars. They share sight and can cross each other’s borders.';

export const TREATY_DEFINITION = {
  Peace: `You can’t attack each other. Peace signed after a War starts a ${guaranteeTurns}-turn truce; neither side can declare War or be pulled into War with the other during it. After it ends, a declaration starts War at once.`,
  /** No price: each place shows the reader's own beside it, and the Inca pay none. How to Play holds the rule. */
  Alliance: ALLIANCE_SHARES,
  War: `You can attack each other, and so can the allies who joined each side. A Peace treaty ends only the war between its two teams once both agree, then starts a ${guaranteeTurns}-turn truce for that pair. Other wars continue.`,
  /** Deals only (rules 61). */
  OpenBorders: 'Your units may enter each other’s land. Either side can close the borders for free.',
  /** Deals only (rules 107). */
  Trade: 'Trade needs a road. Trade Gold or resources once, or Gold or Food a turn for 30 turns.',
} as const;

export type DefinedTreaty = keyof typeof TREATY_DEFINITION;

export const treatyDefinition = (kind: string | null | undefined): string | null =>
  kind && kind in TREATY_DEFINITION ? TREATY_DEFINITION[kind as DefinedTreaty] : null;

/** Alliance terms and the peace guarantee, for copy that states them. */
export const TREATY_TERMS = { Alliance, guaranteeTurns };
