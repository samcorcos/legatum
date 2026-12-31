// The plain facts and actions a view can offer against a team close to winning: how far it is from the target, who is already at
// War with it, whether you can declare War on it, and which Alliance offers to its enemies you may make. Read from the viewer's
// own PlayerView only; every sentence about a rule comes from the diplomacy actions the engine already validated.
import { isNoGoldPlayer } from './data';
import { headNameIfMet, headNamesIfMet, isTeamAlive, unmetTeam, upkeepPrice, upkeepWaiver } from './empires';
import { incomingOffers, otherTeam, relationWith, warDeclaration } from './diplomacy';
import { pointsText } from './position';
import { thousands } from './score';
import { hasFought } from './vp';
import type { DiplomaticAction, Order, PactPart, PactView, PlayerView, TeamId } from './types';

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

/** Why you can't declare War on `people` now. A reason from the core that already says so is not said twice. */
export const declareBlockedLine = (people: string, reason: string) => /^You can't declare War on /.test(reason) ? reason : `You cannot declare War on ${people} now: ${reason}`;

/** The standing of `team` against its target, from `view`, or null for your own team or one out of the game. */
export function rivalWin(view: PlayerView, team: TeamId): RivalWin | null {
  const standing = view.standings?.find((s) => s.team === team);
  if (!standing || team === view.team || !isTeamAlive(view, team)) return null;
  const relations = view.diplomacy?.relations ?? [];
  const enemies = relations.filter((r) => r.state === 'War' && (r.a === team || r.b === team)).map((r) => (r.a === team ? r.b : r.a)).filter((t) => isTeamAlive(view, t));
  const atWar = [...enemies.filter((t) => t === view.team), ...enemies.filter((t) => t !== view.team)];
  const rel = relationWith(view, team);
  const declare = rel?.state === 'War' || rel?.state === 'Alliance' ? null : warDeclaration(view, team);
  // An empire whose own offer to you waits is left out: another offer would end theirs.
  const offering = incomingOffers(view).map((p) => p.from);
  const offers = enemies.filter((t) => t !== view.team && !offering.includes(t)).flatMap((t) => {
    const action = view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Alliance' && a.order.to === t && !a.blocked_reason);
    return action ? [{ team: t, action }] : [];
  });
  return { team, vp: standing.vp, target: standing.target, left: Math.max(0, standing.target - standing.vp), atWar, declare, offers };
}

/** The leading rival that is close to winning, or already holding its target: the one the race panel warns about. */
export function nearestRival(view: PlayerView): RivalWin | null {
  // As the core's `pact::pact_target`: a team holding its target first (the longest hold), then the fewest VP left to
  // win, then the lower team id, so a two-seat team's raw VP never outranks a solo holder.
  const held = (s: { victory_hold?: { turns_held: number } | null }) => s.victory_hold?.turns_held ?? 0;
  const close = (view.standings ?? []).filter((s) => s.team !== view.team && (held(s) > 0 || s.vp >= s.target - NEAR_VP))
    .sort((a, b) => held(b) - held(a) || (a.target - a.vp) - (b.target - b.vp) || a.team - b.team)
    .map((s) => rivalWin(view, s.team)).filter((r): r is RivalWin => r !== null);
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

/** An Alliance offer's Gold: "60 Gold now and 1 Gold a turn" (empty when free). One wording for the strip, the War plate and the alarm.
 * `upkeep` off leaves the upkeep out, for a caller that says it in a note of its own (`waiverNote`).
 * The Inca use no Gold, so they never owe any. */
export function allianceCost(action: DiplomaticAction, view: PlayerView, upkeep = true): string {
  return [action.cost > 0 ? `${thousands(action.cost)} Gold now` : '', upkeep && !isNoGoldPlayer(view) && (action.upkeep ?? 0) > 0 ? upkeepPrice(action.upkeep!, upkeepWaiver(view, otherTeam(view, action.order))) : ''].filter(Boolean).join(' and ');
}

/** Why these Alliance offers cost no upkeep now, and what each costs later, when one War covers them all and they cost the same; else null.
 * The caller then leaves the upkeep out of each offer's cost (`allianceCost`), so no line states a price and then denies it. */
export function waiverNote(view: PlayerView, offers: readonly { team: TeamId; action: DiplomaticAction }[]): string | null {
  if (isNoGoldPlayer(view)) return null;
  const enemies = offers.map(({ team, action }) => ((action.upkeep ?? 0) > 0 ? view.diplomacy.upkeep_waivers?.find(([partner]) => partner === team)?.[1] : undefined));
  const enemy = enemies[0];
  if (enemy === undefined || enemies.some((e) => e !== enemy)) return null;
  // Two enemies you have not met may be two different ones, so each offer says its own.
  if (enemy === null && enemies.length > 1) return null;
  const upkeep = offers[0]!.action.upkeep;
  if (offers.some(({ action }) => action.upkeep !== upkeep)) return null;
  return enemies.length > 1
    ? `No upkeep for now: you or those empires are at War with ${headNameIfMet(view, enemy)}. Later, each Alliance costs ${upkeep} Gold a turn.`
    : `No upkeep for now: one of you is at War with ${headNameIfMet(view, enemy)}. Later, the Alliance costs ${upkeep} Gold a turn.`;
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
  // Limited wars: a conqueror unites its neighbours before a mere leader does, as in the core's `pact_target`.
  const conqueror = view.diplomacy?.pact?.conquest != null ? view.diplomacy.pact.target : null;
  const rival = near ?? (conqueror !== null ? rivalWin(view, conqueror) : leader && leader.lead >= COALITION_LEAD ? rivalWin(view, leader.team) : null);
  if (!rival || relationWith(view, rival.team)?.state === 'Alliance') return null;
  return { ...rival, lead: leader?.team === rival.team ? leader.lead : 0 };
}

/** "The Swiss lead the race by 3 VP." / "The Swiss are 2 VP from winning." (peoples are plural, as in the alarms' headlines). */
export function coalitionLine(view: PlayerView, r: CoalitionTarget): string {
  const conquest = pactAgainst(view, r.team)?.conquest;
  if (r.left > NEAR_VP && conquest != null) {
    const name = headNameIfMet(view, r.team).replace(/^(the|an) /, (m) => m[0]!.toUpperCase() + m.slice(1));
    const memory = view.diplomacy.limited?.memory ?? 0;
    return `${name} ${unmetTeam(view, r.team) ? 'has' : 'have'} ${pointsText(conquest)} conquest points from the last ${memory} turns.`;
  }
  if (r.left > NEAR_VP) {
    const name = unmetTeam(view, r.team) ? 'An unknown empire' : headNameIfMet(view, r.team).replace(/^the /, 'The ');
    return `${name} ${unmetTeam(view, r.team) ? 'leads' : 'lead'} the race by ${r.lead} VP.`;
  }
  return rivalLine(view, r);
}

/** "The Swiss are 2 VP from winning." / "The Swiss have 10 VP and are holding it." (peoples are plural, as in the alarms' headlines).
 * A team that has not fought a rival can neither win nor hold: "The Swiss have 10 VP. They can't win yet: they have not fought a rival." */
export function rivalLine(view: PlayerView, r: RivalWin): string {
  // An empire you haven't met stays unnamed (`unmetTeam`), and takes the singular verb.
  const unmet = unmetTeam(view, r.team), name = unmet ? 'An unknown empire' : headNameIfMet(view, r.team).replace(/^the /, 'The ');
  const standing = view.standings.find((s) => s.team === r.team);
  if (standing && !hasFought(standing)) return `${name} ${unmet ? 'has' : 'have'} ${r.vp} VP. ${unmet ? 'It can’t win yet: it has' : 'They can’t win yet: they have'} not fought a rival.`;
  if (r.left > 0) return `${name} ${unmet ? 'is' : 'are'} ${r.left} VP from winning.`;
  return `${name} ${unmet ? 'has' : 'have'} ${r.vp} VP and ${unmet ? 'is' : 'are'} holding it.`;
}

/** "At War with them: you, the Celts." (null when nobody is). */
export function atWarLine(view: PlayerView, r: RivalWin): string | null {
  return r.atWar.length ? `At War with them: ${headNamesIfMet(view, r.atWar, 'you').join(', ')}.` : null;
}

/** The coalition against `team` (core `DiplomacyView::pact`, rules 97), or null when there is none to show. */
export function pactAgainst(view: PlayerView, team: TeamId): PactView | null {
  const pact = view.diplomacy?.pact;
  return pact && pact.target === team ? pact : null;
}

/** The pact's members at War with its target, and those still to declare (admitted after the launch). */
function splitAtWar(view: PlayerView, pact: PactView): [TeamId[], TeamId[]] {
  const war = (t: TeamId) => (view.diplomacy?.relations ?? []).some((r) => ((r.a === t && r.b === pact.target) || (r.b === t && r.a === pact.target)) && r.state === 'War');
  return [pact.members.filter(war), pact.members.filter((t) => !war(t))];
}

/** "410 of 1,160": the pact's army points near the target against the launch line, kept on one line. */
export function pactFigure(pact: PactView): string {
  const need = Math.ceil((pact.target_strength * pact.launch_percent) / 100);
  return `${pact.strength.toLocaleString('en-US')} of ${need.toLocaleString('en-US')}`.replace(/ /g, '\u00a0');
}

/**
 * What the pact's army points say when an empire in it is unmet (#4644), or null when you know them all. The core's figures
 * include hidden armies, so nothing here reads `strength`: a figure adds up only the members you have met, "at least 820 of
 * 1,160". With the leader unmet there is none at all: its army is the other half, and the points near it tell how far away it is.
 */
export function pactUnknownArmies(view: PlayerView, pact: PactView): string | null {
  if (unmetTeam(view, pact.target)) return "You haven't met the leader. Its army strength is unknown.";
  const met = pact.members.filter((t) => !unmetTeam(view, t));
  if (met.length === pact.members.length) return null;
  const known = pact.parts?.filter((p) => met.includes(p.team)) ?? [];
  const figure = known.length ? `at least ${pactFigure({ ...pact, strength: known.reduce((n, p) => n + p.points, 0) })}` : 'unknown';
  return `Pledged army points near ${pact.target === view.team ? 'you' : 'them'}: ${figure}. You haven't met ${met.length ? 'every' : 'any'} member.`
    + (pact.members.length < 2 ? pactTwoNote(pact) : '');
}

/** Under a breakdown with an unmet empire in it: what is missing, in place of a total. Not how close a War is: a victory hold can start it whatever the armies. */
export const PACT_UNKNOWN_MEMBER = "Only army points from members you've met are shown.";
export const PACT_UNKNOWN_LEADER = "You haven't met the leader, so its army strength is unknown.";

/**
 * The pact figure's breakdown (pillar 5): one row per member, "The Celts: 600 army points, 12 tiles away" with the points it
 * adds, then the total against the launch line. Null with no rows (before anyone joins, or after the launch).
 * With an unmet empire in it there is no total (#4644): unmet members share one last row without a number, and an unmet
 * leader leaves out the launch line and every distance, so each row is a member's whole army.
 */
export function pactBreakdown(view: PlayerView, pact: PactView): { rows: [string, number | null][]; total: number | null; need: number | null } | null {
  if (!pact.parts?.length) return null;
  const leaderUnmet = unmetTeam(view, pact.target);
  const met = pact.parts.filter((p) => !unmetTeam(view, p.team));
  const strangers = pact.parts.length - met.length;
  const name = (t: TeamId) => (t === view.team ? 'You' : headNameIfMet(view, t).replace(/^the /, 'The '));
  // Why a row's points differ from its army, on the row itself (pillar 5).
  const why = (p: PactPart) => {
    const them = pact.target === view.team ? 'you' : 'them';
    if (!p.counted) return `can't declare War on ${them} yet`;
    if (p.no_city !== undefined) return p.no_city === p.team ? (p.team === view.team ? 'have no cities' : 'has no cities') : `${them === 'you' ? 'you have' : 'they have'} no cities`;
    // An exact distance only between the bands, where the percent already gives it away.
    if (p.reach >= 100) return 'within 8 tiles, counts in full';
    if (p.reach <= 0 || p.distance === undefined) return '16 or more tiles away, too far to count';
    return `${p.distance} tiles away, counts ${p.reach}%`;
  };
  return {
    rows: [
      ...met.map((p): [string, number] => (leaderUnmet ? [name(p.team), p.army] : [`${name(p.team)}: ${p.army.toLocaleString('en-US')}, ${why(p)}`, p.points])),
      ...(strangers ? [[`${strangers > 1 ? `${strangers} unknown empires` : 'An unknown empire'}: army strength unknown`, null] as [string, null]] : []),
    ],
    total: leaderUnmet || strangers ? null : pact.strength,
    need: leaderUnmet ? null : Math.ceil((pact.target_strength * pact.launch_percent) / 100),
  };
}

/** Why a figure can be enough and still wait: a launch on army points needs two members at War with the target or able to declare it. */
export function pactTwoNote(pact: PactView): string {
  if (pact.members.length < 2) return ' Army points only count with two members.';
  const able = pact.parts ? pact.parts.filter((p) => p.counted).length : pact.members.length;
  return able < 2 ? ' Army points only count with two members who are fighting or can declare War.' : '';
}

/** Under the breakdown: how distance scales a member's army (core `pact::FULL_REACH` and `NO_REACH`). */
export const pactReachRule = (againstYou: boolean) =>
  `An army counts in full from a city within 8 tiles of ${againstYou ? 'yours' : 'theirs'}, less with distance, and not at all from 16 tiles.`;

/**
 * The coalition's facts in one line, or null before anyone joins: "Coalition: you, the Celts. Pledged army points near them:
 * 820 of 1,160." / "...: 410 of 1,160. Army points only count with two members." / "The coalition is at War with them: you, the Celts."
 * With an empire you haven't met: "...: at least 820 of 1,160. You haven't met every member." (`pactUnknownArmies`).
 * No line promises that another member declares: its own units inside the target's land can hold it back, and you aren't told.
 * The rule itself is in the Join button's tooltip and in the Guide.
 */
export function pactLine(view: PlayerView, pact: PactView): string | null {
  if (!pact.members.length) return null;
  const list = (ts: TeamId[]) => headNamesIfMet(view, ts, 'you').join(', ');
  if (pact.launched !== undefined) {
    // A member admitted after the launch declares as this turn ends: it is listed, but not as at War yet.
    const [fighting, joining] = splitAtWar(view, pact);
    const others = joining.filter((t) => t !== view.team);
    const blocked = view.diplomacy.actions.some((a) => a.order.type === 'DeclareWar' && a.order.against === pact.target && !a.order.breach && a.blocked_reason);
    return [fighting.length ? `The coalition is at War with them: ${list(fighting)}.` : '',
      others.length ? `Still to declare War: ${list(others)}.` : '',
      view.finished || others.length === joining.length ? '' : blocked ? "You can't declare War on them yet." : 'You declare War this turn.'].filter(Boolean).join(' ');
  }
  return `Coalition: ${list(pact.members)}. ${pactUnknownArmies(view, pact) ?? `Pledged army points near them: ${pactFigure(pact)}.${pactTwoNote(pact)}`}`;
}

/** The declare button's label when the click also adds you to the pact: it declares War, so it says so first. */
export const DECLARE_AND_JOIN = 'Declare War and join';

/**
 * The coalition strip's declare button label, shared with the advisor so it never names a button that isn't there:
 * "Declare War and join" only when the click really adds you to the pact, else what it does. A move that declares War
 * always starts "Declare War".
 */
export function joinButtonLabel(view: PlayerView, team: TeamId, allies: readonly TeamId[], orders: readonly Order[]): string {
  if (!allies.length) return `Declare War on ${headNameIfMet(view, team)}`;
  if (pledgesWithWar(view, team, allies, orders)) return DECLARE_AND_JOIN;
  return allyWarLabel(allies.length);
}

/** "Declare War and offer an Alliance" (the strip and the War plate). */
export function allyWarLabel(allies: number): string {
  // Whole labels, so tests and the e2e-strings gate can find each one.
  return allies > 1 ? 'Declare War and offer Alliances' : 'Declare War and offer an Alliance';
}

/** The hover text of the strip's Declare War button when it also offers Alliances: what one click does, in short sentences. */
export function declareWithAlliesHint(people: string, allies: readonly string[], joins: boolean): string {
  return `Declare War on ${people} and offer ${allies.length > 1 ? 'Alliances' : 'an Alliance'} to ${andList(allies)}.${joins ? ' You also join the coalition.' : ''}`;
}

/** "the Celts", "the Celts and the Mongols", "the Celts, the Mongols and the Swiss". A team of two is already
 * "the Swiss and the Indians", so a list with one takes a comma before its own "and": "the Swiss and the Indians, and the Celts". */
export function andList(names: readonly string[]): string {
  if (names.length < 2) return names.join('');
  const last = names.some((n) => n.includes(' and ')) ? ', and ' : ' and ';
  return `${names.slice(0, -1).join(', ')}${last}${names[names.length - 1]}`;
}

/**
 * Joining the coalition on the ally path pledges too (rules 97): the pact against `team` is open to the viewer and no
 * pledge is queued yet (one per turn). The strip, the alarm, the War plate, the toast and the command all ask this, so
 * none promises a pledge that the command won't add.
 */
export function pledgesWithWar(view: PlayerView, team: TeamId, allies: readonly TeamId[], orders: readonly Order[]): boolean {
  const pact = view.diplomacy?.pact;
  return allies.length > 0 && !!pact && pact.target === team && !pact.members.includes(view.team) && !pact.join_blocked
    && !orders.some((o) => o.type === 'Coalition');
}

/**
 * The coalition against the viewer's own team, for the race panel: who has joined (the headline) and how close it is to
 * War (the second line), or null when nobody has joined.
 */
export function pactAgainstYouLine(view: PlayerView, pact: PactView): { head: string; detail: string | null } | null {
  if (pact.target !== view.team || !pact.members.length) return null;
  const list = (ts: TeamId[]) => headNamesIfMet(view, ts).join(', ');
  if (pact.launched !== undefined) {
    const [fighting, joining] = splitAtWar(view, pact);
    return fighting.length
      ? { head: `The coalition is at War with you: ${list(fighting)}.`, detail: joining.length ? `Still to declare War: ${list(joining)}.` : null }
      : { head: `Coalition against you: ${list(joining)}.`, detail: view.finished ? null : 'Members who can declare War will do so this turn.' };
  }
  return {
    head: `Coalition against you: ${list(pact.members)}.`,
    detail: pactUnknownArmies(view, pact) ?? `Their pledged army points near you: ${pactFigure(pact)}.${pactTwoNote(pact)}`,
  };
}

/**
 * For the Declare War plate: declaring War on a member of the coalition against you launches it (rules 97), so every
 * other member who can declare War does so in the same turn. Null when `team` is not a member or the coalition has launched.
 */
export function pactLaunchLine(view: PlayerView, team: TeamId): string | null {
  const others = pactLaunchTeams(view, team);
  return others.length ? `The coalition against you also includes ${andList(headNamesIfMet(view, others))}. Members who can declare War will join the fight.` : null;
}

/** The other members of the coalition against you that declaring War on member `team` brings in (none once it has launched). */
export function pactLaunchTeams(view: PlayerView, team: TeamId): TeamId[] {
  const pact = view.diplomacy?.pact;
  if (!pact || pact.target !== view.team || pact.launched !== undefined || !pact.members.includes(team)) return [];
  return pact.members.filter((t) => t !== team);
}

/** When the coalition against you declares War, for the tooltip on its figure. */
export const PACT_AGAINST_YOU_RULE = 'Members who can declare War do so together when the coalition’s nearby army points match yours or you start holding your victory target.';

/** `joining`: you have already given the order to join. */
export function pactBetrayal(view: PlayerView, pact: PactView, joining = false): string | null {
  return pact.betrayal_through === undefined ? null
    : `${joining || pact.members.includes(view.team) ? '' : 'If you join, '}War on ${headNameIfMet(view, pact.target)} by turn ${pact.betrayal_through} is a betrayal.`;
}

/** What joining promises, for the Join button's tooltip. */
export const pactRule = (pact: PactView) =>
  `${pact.betrayal_through === undefined ? 'Joining is free. ' : ''}Members who can declare War do so together when the coalition’s nearby army points match the leader’s.`;
