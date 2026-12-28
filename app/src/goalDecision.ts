import { missionsOn } from './missions/model';
import { FACTION_GOAL, factionGoalVp } from './data';
import { pendingAction, pendingRetire } from './goalActions';
import type { Order, PlayerView, UnitId } from './types';
import { atFullHealth, COLONIA_LEVEL, COLONIA_REACH } from './goalCities';

/** Rome's first veteran for the Colonia Victrix with no founding order yet, one at full health first (a wounded one can't found), or null. */
export function coloniaFounder(view: PlayerView, orders: readonly Order[]): UnitId | null {
  const free = view.actions?.colonia?.founders.filter((u) => !orders.some((o) => o.type === 'FoundCity' && o.unit === u)) ?? [];
  return free.find((u) => atFullHealth(view, u)) ?? free[0] ?? null;
}

export type GoalDecisionKind = 'Swarm' | 'Sakoku' | 'Broadcast' | 'CallTheWild' | 'Retire' | 'Colonia' | 'ScorchedEarth';

/** The action's own name (the primary's title) and what it scores (its line): the VP is kept for good for a one-time act, and counts toward a goal that takes several.
 *  `again`: a retirement is already ordered this turn, so the title names the next one as the sidebar's button does. */
export function goalDecisionText(kind: GoalDecisionKind, vp: number, siteKnown: boolean | null = null, again = false): { title: string; line: string; act?: string } {
  // Rome's veteran reached the founding level: the offer selects him (his card holds Found Colonia Victrix, the Settle lens its rings).
  if (kind === 'Colonia') return { title: 'Veteran ready: Colonia Victrix', act: 'Select the veteran',
    line: siteKnown === false ? `No site known yet: explore within ${COLONIA_REACH} tiles of a rival's land` : `Level ${COLONIA_LEVEL} melee veteran · +${vp} VP while you hold it` };
  const title = kind === 'Swarm' ? 'Kindle the New Fire' : kind === 'ScorchedEarth' ? 'Enact Scorched Earth' : kind === 'Retire' ? (again ? 'Retire another veteran' : 'Retire a veteran') : kind === 'Sakoku' ? 'Close the country' : kind === 'CallTheWild' ? 'Raise the Warbands' : 'Share the Learning';
  return { title, line: kind === 'Swarm' || kind === 'Broadcast' || kind === 'ScorchedEarth' ? `+${vp} VP, kept for good` : `Counts toward +${vp} VP` };
}

/** Timing calls wait in the sidebar until they pay, the windows the Hard AI uses (`goal_actions.rs`). Raise the Warbands: a camp's tile yields nothing, rivals come to clear it, and a city founded later breaks the goal, so it is offered once its VP would bring the team within 1 VP of victory (`wild_window`, `WILD_PLAYBOOK_SLACK`). Share the Learning hands every rival free technologies, so it is offered only once its VP would reach the victory target (`rite_pays`). */
export const WILD_OFFER_SLACK = 1;
export const BROADCAST_OFFER_SLACK = 0;
export function closeToVictory(view: PlayerView, vp: number, slack: number): boolean {
  const s = view.standings.find((t) => t.team === view.team);
  return !!s && s.vp + vp + slack >= s.target;
}

/** The first available goal action is offered once; the sidebar remains its permanent home. */
export function readyGoalAction(view: PlayerView, orders: readonly Order[], seen: Record<number, boolean>, selectedUnit: UnitId | null = null): { kind: GoalDecisionKind; name: string; vp: number; again: boolean } | null {
  // In a missions game the act is a deed of the mission that asks for it, never an offer of VP.
  if (view.finished || seen[view.me] || missionsOn(view)) return null;
  const me = view.players.find((p) => p.id === view.me);
  if (!me?.alive || view.faction_goal?.done) return null;
  const a = view.actions;
  const kind: GoalDecisionKind | null = a?.swarm && !a.swarm.blocker ? 'Swarm'
    : a?.scorched_earth && !a.scorched_earth.blocker && closeToVictory(view, factionGoalVp(me.faction), BROADCAST_OFFER_SLACK) ? 'ScorchedEarth'
      : a?.sakoku && !a.sakoku.closed && !a.sakoku.blocker ? 'Sakoku'
      : a?.broadcast && !a.broadcast.blocker && closeToVictory(view, factionGoalVp(me.faction), BROADCAST_OFFER_SLACK) ? 'Broadcast'
        : a?.wild && !a.wild.blocker && closeToVictory(view, factionGoalVp(me.faction), WILD_OFFER_SLACK) ? 'CallTheWild'
          : a?.retire?.veterans.some((v) => !v.blocker && !pendingRetire(orders, v.unit)) ? 'Retire'
            // Once the veteran is selected his card's Found Colonia Victrix is the one primary: the offer steps aside.
            // Only a veteran at full health can found, so the offer waits for him to heal.
            : atFullHealth(view, coloniaFounder(view, orders)) && !view.actions?.colonia?.founders.includes(selectedUnit ?? -1) ? 'Colonia' : null;
  if (!kind || (kind !== 'Retire' && kind !== 'Colonia' && pendingAction(orders, kind))) return null;
  const again = kind === 'Retire' && !!a?.retire?.veterans.some((v) => pendingRetire(orders, v.unit));
  return { kind, name: kind === 'Sakoku' ? 'Sakoku' : FACTION_GOAL[me.faction].name, vp: factionGoalVp(me.faction), again };
}

/** Leaving the first ready turn also dismisses the offer; the sidebar action stays available. */
export function seenGoalsAfterTurn(previous: readonly PlayerView[], seen: Record<number, boolean>): Record<number, boolean> {
  const next = { ...seen };
  for (const view of previous) if (readyGoalAction(view, [], next)) next[view.me] = true;
  return next;
}
