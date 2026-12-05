// The plain facts and actions a view can offer against a team close to winning: how far it is from the target, who is already at
// War with it, whether you can declare War on it, and which Alliance offers to its enemies you may make. Read from the viewer's
// own PlayerView only; every sentence about a rule comes from the diplomacy actions the engine already validated.
import { headNameIfMet, isTeamAlive, unmetTeam } from './empires';
import { relationWith, warDeclaration } from './diplomacy';
import type { DiplomaticAction, Order, PactView, PlayerView, TeamId } from './types';

/** A team this many VP short of its target is "close": the near-victory warning's threshold. */
export const NEAR_VP = 2;

/**
 * A rival this many VP ahead of the next team gets the "join the coalition" strip on its race row. Measured on 418
 * finished web games (2026-12-04): the first time a team leads the next by 2 VP it goes on to win about 30% of the time,
 * by 3 VP about 70%, by 4 VP about 88%. Three is where a lead starts to decide the game while others can still stop it.
 */
export const COALITION_LEAD = 3;

export interface RivalWin {
  team: TeamId;
  vp: number;
  target: number;
  /** VP left to the target; 0 while it holds it. */
  left: number;
  /** Teams at War with it, you first when you are. */
  atWar: TeamId[];
  /** Declaring War on it: the legal declaration, a reason it is blocked, or null when you are already at War (or it is an ally). */
  declare: { action: DiplomaticAction } | { blocked: string } | null;
  /** Alliance offers to its enemies you may make now. */
  offers: { team: TeamId; action: DiplomaticAction }[];
}

/** The standing of `team` against its target, from `view`, or null for your own team or one out of the game. */
export function rivalWin(view: PlayerView, team: TeamId): RivalWin | null {
  const standing = view.standings?.find((s) => s.team === team);
  if (!standing || team === view.team || !isTeamAlive(view, team)) return null;
  const relations = view.diplomacy?.relations ?? [];
  const enemies = relations.filter((r) => r.state === 'War' && (r.a === team || r.b === team)).map((r) => (r.a === team ? r.b : r.a)).filter((t) => isTeamAlive(view, t));
  const atWar = [...enemies.filter((t) => t === view.team), ...enemies.filter((t) => t !== view.team)];
  const rel = relationWith(view, team);
  const declare = rel?.state === 'War' || rel?.state === 'Alliance' ? null : warDeclaration(view, team);
  const offers = enemies.filter((t) => t !== view.team).flatMap((t) => {
    const action = view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Alliance' && a.order.to === t && !a.blocked_reason);
    return action ? [{ team: t, action }] : [];
  });
  return { team, vp: standing.vp, target: standing.target, left: Math.max(0, standing.target - standing.vp), atWar, declare, offers };
}

/** The leading rival that is close to winning, or already holding its target: the one the race panel warns about. */
export function nearestRival(view: PlayerView): RivalWin | null {
  const close = (view.standings ?? []).filter((s) => s.team !== view.team && s.vp >= s.target - NEAR_VP)
    .sort((a, b) => b.vp - a.vp).map((s) => rivalWin(view, s.team)).filter((r): r is RivalWin => r !== null);
  return close[0] ?? null;
}

/** A rival team's lead in VP over the next living team, counted on a 10-VP race so a two-seat team (target 20) compares fairly. */
function raceLead(view: PlayerView): { team: TeamId; lead: number } | null {
  const scaled = (view.standings ?? []).filter((s) => isTeamAlive(view, s.team) && s.target > 0)
    .map((s) => ({ team: s.team, score: (10 * s.vp) / s.target })).sort((a, b) => b.score - a.score);
  if (scaled.length < 2) return null;
  const lead = Math.floor(scaled[0].score - scaled[1].score + 1e-9);
  return lead > 0 ? { team: scaled[0].team, lead } : null;
}

/** An Alliance offer's Gold: "60 Gold now and 1 Gold a turn" (empty when free). One wording for the strip, the War plate and the alarm. */
export function allianceCost(action: DiplomaticAction): string {
  return [action.cost > 0 ? `${action.cost} Gold now` : '', (action.upkeep ?? 0) > 0 ? `${action.upkeep} Gold a turn` : ''].filter(Boolean).join(' and ');
}

/** The rival the race panel asks you to stand against, with its lead over the next team (0 when none leads by a whole VP). */
export interface CoalitionTarget extends RivalWin { lead: number }

/**
 * The rival the race panel offers a coalition against: one close to winning or holding its target (`nearestRival`), or
 * else the race leader once it leads the next team by `COALITION_LEAD` VP. Never you, your team or an ally.
 */
export function coalitionTarget(view: PlayerView): CoalitionTarget | null {
  const leader = raceLead(view);
  const near = nearestRival(view);
  const rival = near ?? (leader && leader.lead >= COALITION_LEAD ? rivalWin(view, leader.team) : null);
  if (!rival || relationWith(view, rival.team)?.state === 'Alliance') return null;
  return { ...rival, lead: leader?.team === rival.team ? leader.lead : 0 };
}

/** "The Swiss lead the race by 3 VP." / "The Swiss are 2 VP from winning." (peoples are plural, as in the alarms' headlines). */
export function coalitionLine(view: PlayerView, r: CoalitionTarget): string {
  if (r.left > NEAR_VP) {
    const name = unmetTeam(view, r.team) ? 'An unknown empire' : headNameIfMet(view, r.team).replace(/^the /, 'The ');
    return `${name} ${unmetTeam(view, r.team) ? 'leads' : 'lead'} the race by ${r.lead} VP.`;
  }
  return rivalLine(view, r);
}

/** "The Swiss are 2 VP from winning." / "The Swiss have 10 VP and are holding it." (peoples are plural, as in the alarms' headlines). */
export function rivalLine(view: PlayerView, r: RivalWin): string {
  // An empire you haven't met stays unnamed (`unmetTeam`), and takes the singular verb.
  if (unmetTeam(view, r.team)) return r.left > 0 ? `An unknown empire is ${r.left} VP from winning.` : `An unknown empire has ${r.vp} VP and is holding it.`;
  const name = headNameIfMet(view, r.team).replace(/^the /, 'The ');
  return r.left > 0 ? `${name} are ${r.left} VP from winning.` : `${name} have ${r.vp} VP and are holding it.`;
}

/** "At war with them: you, the Celts." (null when nobody is). */
export function atWarLine(view: PlayerView, r: RivalWin): string | null {
  return r.atWar.length ? `At war with them: ${r.atWar.map((t) => (t === view.team ? 'you' : headNameIfMet(view, t))).join(', ')}.` : null;
}

/** The coalition against `team` (core `DiplomacyView::pact`, rules 95), or null when there is none to show. */
export function pactAgainst(view: PlayerView, team: TeamId): PactView | null {
  const pact = view.diplomacy?.pact;
  return pact && pact.target === team ? pact : null;
}

/** "410 of 1,160": the pact's army points near the target against the launch line, kept on one line. */
export function pactFigure(pact: PactView): string {
  const need = Math.ceil((pact.target_strength * pact.launch_percent) / 100);
  return `${pact.strength.toLocaleString('en-US')} of ${need.toLocaleString('en-US')}`.replace(/ /g, '\u00a0');
}

/**
 * The coalition's facts in one line, or null before anyone joins: "Coalition: you, the Celts. Army points near them:
 * 820 of 1,160." / "...: 410 of 1,160. Army points only count with two members." / "The coalition is at War with them: you, the Celts."
 * The rule itself is in the Join button's tooltip and in the Guide.
 */
export function pactLine(view: PlayerView, pact: PactView): string | null {
  if (!pact.members.length) return null;
  const names = pact.members.map((t) => (t === view.team ? 'you' : headNameIfMet(view, t))).join(', ');
  if (pact.launched !== undefined) return `The coalition is at War with them: ${names}.`;
  return `Coalition: ${names}. Army points near them: ${pactFigure(pact)}.${pact.members.length < 2 ? ' Army points only count with two members.' : ''}`;
}

/**
 * The coalition strip's declare button label, shared with the advisor so it never names a button that isn't there:
 * "Join the coalition" only when the click really adds you to the pact, else what it does.
 */
export function joinButtonLabel(view: PlayerView, team: TeamId, allies: readonly TeamId[], orders: readonly Order[]): string {
  if (!allies.length) return `Declare War on ${headNameIfMet(view, team)}`;
  if (pledgesWithWar(view, team, allies) && !orders.some((o) => o.type === 'Coalition')) return 'Join the coalition';
  return allies.length > 1 ? 'Declare War and offer Alliances' : 'Declare War and offer an Alliance';
}

/** Joining the coalition on the ally path pledges too (rules 95): the pact against `team` is open to the viewer. */
export function pledgesWithWar(view: PlayerView, team: TeamId, allies: readonly TeamId[]): boolean {
  const pact = view.diplomacy?.pact;
  return allies.length > 0 && !!pact && pact.target === team && !pact.members.includes(view.team) && !pact.join_blocked;
}

/**
 * The coalition against the viewer's own team, for the race panel: who has joined (the headline) and how close it is to
 * War (the second line), or null when nobody has joined. Launched, only the headline.
 */
export function pactAgainstYouLine(view: PlayerView, pact: PactView): { head: string; detail: string | null } | null {
  if (pact.target !== view.team || !pact.members.length) return null;
  const names = pact.members.map((t) => headNameIfMet(view, t)).join(', ');
  if (pact.launched !== undefined) return { head: `The coalition is at War with you: ${names}.`, detail: null };
  return {
    head: `Coalition against you: ${names}.`,
    detail: `Their army points near you: ${pactFigure(pact)}.${pact.members.length < 2 ? ' Army points only count with two members.' : ''}`,
  };
}

/** When the coalition against you declares War, for the tooltip on its figure. */
export const PACT_AGAINST_YOU_RULE = 'They declare War on you together when their army points near you match yours, or when you start holding your victory target.';

/** What joining promises, for the Join button's tooltip. */
export function pactRule(view: PlayerView, pact: PactView): string {
  const people = headNameIfMet(view, pact.target);
  const have = /^an? /i.test(people) ? 'has' : 'have';
  return `Free. Members declare War on ${people} together once they have as many army points near ${people} as ${people} ${have}.`;
}
