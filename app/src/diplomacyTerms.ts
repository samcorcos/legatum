// Diplomacy in words, for every surface that shows it (the Diplomacy panel, deal table, peace
// plates and War plate): what an action is called, what it costs and brings from the
// viewer's side, where you stand with an empire, and answering an offer. Pure: no JSX.
import { answerDecision } from './notice';
import { pendingDecisions } from './turnFlow';
import { useGame } from './store';
import { bringsWar, callEnding, incomingCalls, joinedCall, joinPlannedBy, otherTeam, plannedByTeammate, proposalCounterparty, queueDiplomacy, relationWith, treatyLabel, offerLabel, willJoin } from './diplomacy';
import { bordersOpen, goldForViewer, FOOD_DEAL_TURNS, GPT_DEAL_TURNS, gptForViewer, incomingOfferHeadline, resourcesForViewer } from './deals';
import { empireTitle, isTeamAlive, UNKNOWN_EMPIRE, unitsNearOurs, unmetTeam, upkeepPrice, upkeepWaiver } from './empires';
import { possessiveName, upperFirst, verbFor } from './plural';
import { withThe } from './resources';
import { allianceTerms, TREATY_TERMS } from './treaties';
import { isNoGoldPlayer } from './data';
import { peaceScope, peaceScopeForAction } from './peaceScope';
import { actHeadline, demandName, limitedWarLines, ownedCityCount, settlementTerms } from './limitedWars';
import type { DiplomaticAction, Order, PeaceProposal, PlayerView, Relation, TeamId, WarCall } from './types';

export const treatyName = (p: Pick<PeaceProposal, 'kind'>) => treatyLabel(p.kind);
/** A Peace offer (a missing kind is Peace): the only kind with a pairwise war scope. */
export const isPeace = (p: Pick<PeaceProposal, 'kind'> | undefined) => !!p && (p.kind ?? 'Peace') === 'Peace';

export function actionLabel(action: DiplomaticAction, view: PlayerView): string {
  const o = action.order;
  const peace = peaceScopeForAction(view, action);
  return o.type === 'RespondToProposal' ? (o.accept ? acceptLabel(view.diplomacy.proposals.find((p) => p.id === o.proposal), view) : declineLabel(view.diplomacy.proposals.find((p) => p.id === o.proposal), view))
    : o.type === 'DeclareWar' ? (relationWith(view, o.against)?.state === 'Alliance' ? 'Declare War on your ally' : 'Declare War')
    : o.type === 'ProposeTreaty' ? (peace ? `Offer ${peace.subject}` : `Offer ${treatyLabel(o.kind)}`)
    : o.type === 'BreakTreaty' ? (o.agreement === 'OpenBorders' ? 'Close borders' : 'Leave the Alliance') : 'Withdraw offer';
}

/** What accepting says. */
export function acceptLabel(p: PeaceProposal | undefined, view: PlayerView): string {
  return isPeace(p) ? `Accept ${demandName(view, p!) ?? peaceScope(view, p!).subject}` : p ? `Accept ${treatyName(p)}` : 'Accept Peace';
}
export function declineLabel(p: PeaceProposal | undefined, view: PlayerView): string {
  return isPeace(p) ? `Decline ${demandName(view, p!) ?? peaceScope(view, p!).subject}` : 'Decline';
}

export type ForYou = { tone: 'cost' | 'gain' | 'note'; text: string; icon?: string };


/**
 * What an Alliance with `partner` costs the viewer: its upkeep, stated once as the cost.
 */
export function allianceCosts(action: DiplomaticAction | undefined, view: PlayerView, partner: TeamId | null = action ? otherTeam(view, action.order) : null): ForYou[] {
  if (isNoGoldPlayer(view)) return [];
  const terms = allianceTerms(ownedCityCount(view));
  const upkeep = action?.upkeep ?? terms.upkeep;
  return [{ tone: 'cost', text: `Upkeep ${upkeepPrice(upkeep, upkeepWaiver(view, partner))}`, icon: 'yield-gold' }];
}

const NEAR_VICTORY_VP = 2;

function teamNearVictory(view: PlayerView, team: TeamId): boolean {
  if (!isTeamAlive(view, team)) return false;
  const standing = view.standings.find((s) => s.team === team);
  return !!standing && (standing.victory_hold != null || standing.vp + NEAR_VICTORY_VP >= standing.target);
}

/**
 * Whether betraying `victim` exposes your team to third-party AI Alliance and loan penalties.
 * Public facts only, matching `crates/ai/src/diplomacy.rs::betrayal_reputation_exposed`.
 */
export function thirdPartyBetrayalExposed(view: PlayerView, victim: TeamId): boolean {
  if (teamNearVictory(view, victim) || view.diplomacy.pact?.target === victim) return false;
  const met = view.diplomacy.met;
  return view.standings.some((s) => {
    if (s.team === view.team || s.team === victim) return false;
    if (!isTeamAlive(view, s.team) || (met !== undefined && !met.includes(s.team))) return false;
    const rel = view.diplomacy.relations.find((r) => (r.a === s.team && r.b === victim) || (r.a === victim && r.b === s.team));
    return rel?.state !== 'War';
  });
}

/** Shared third-party betrayal warning for diplomacy forecasts and the Declare War plate. */
export function thirdPartyBetrayalLine(action: DiplomaticAction, view: PlayerView): string | null {
  if (!action.betrayal) return null;
  const team = otherTeam(view, action.order);
  const victims = action.betrayed_teams?.length ? action.betrayed_teams : team === null ? [] : [team];
  if (!victims.some((victim) => thirdPartyBetrayalExposed(view, victim))) return null;
  const { betrayalTurns } = allianceTerms(ownedCityCount(view));
  return `Other AI empires will ask more for an Alliance and won't lend you Gold for ${betrayalTurns} turns.`;
}

/** Betraying an ally: what it costs and who stops allying with you, in red. */
function betrayalLines(action: DiplomaticAction, view: PlayerView): ForYou[] {
  const team = otherTeam(view, action.order);
  const them = action.betrayed_teams?.length ? names(view, action.betrayed_teams)
    : team === null ? 'They' : withThe(empireTitle(view, team));
  const { protectedTurns, betrayalTurns } = allianceTerms(ownedCityCount(view));
  const lines: ForYou[] = [];
  if (action.cost > 0 && (action.order.type === 'DeclareWar' || action.order.type === 'BreakTreaty')) lines.push({ tone: 'cost', text: `Costs ${action.cost} Gold: inside the ${protectedTurns}-turn protected window`, icon: 'yield-gold' });
  if (action.betrayal) {
    lines.push({ tone: 'cost', text: `Betrayal: ${them} won't ally with you for ${betrayalTurns} turns`, icon: 'ui-alert' });
    const thirdParty = thirdPartyBetrayalLine(action, view);
    if (thirdParty) lines.push({ tone: 'cost', text: thirdParty, icon: 'ui-alert' });
  }
  return lines;
}

/** Empires in a sentence. The ones this seat has not met go last, unnamed: "Rome and an unknown empire", "2 unknown empires". */
export const names = (view: PlayerView, teams: TeamId[]): string => {
  const all = [...new Set(teams)], met = all.filter((t) => !unmetTeam(view, t)), hidden = all.length - met.length;
  return [...met.map((t) => withThe(empireTitle(view, t))), ...(hidden ? [hidden === 1 ? UNKNOWN_EMPIRE : `${hidden} unknown empires`] : [])].join(' and ');
};
/** The same at the start of a sentence: "An unknown empire". */
export const leadNames = (view: PlayerView, teams: TeamId[]): string => upperFirst(names(view, teams));

/**
 * The wars an action starts besides the one it names, from the viewer's side: the allies who
 * defend at once (core `DiplomaticAction.new_wars`) and the calls to arms it raises
 * (`DiplomaticAction.calls`: each ally may decline). Nothing is worked out here.
 */
export function warLines(action: DiplomaticAction, view: PlayerView, withJoin = true): ForYou[] {
  const wars = action.new_wars ?? [], calls = action.calls ?? [];
  const o = action.order;
  const target = o.type === 'DeclareWar' ? o.against : null;
  const lines: ForYou[] = [];
  if (action.betrayal && o.type !== 'DeclareWar') lines.push(...betrayalLines(action, view));
  // "an ally of Rome", but "an ally of theirs" when Rome is not met yet: the title already calls it an unknown empire.
  const whose = target === null ? 'them' : unmetTeam(view, target) ? 'theirs' : withThe(empireTitle(view, target));
  const you = wars.filter((w) => w.team === view.team).map((w) => w.enemy);
  const againstYou = wars.filter((w) => w.enemy === view.team).map((w) => w.team);
  const helpers = wars.filter((w) => w.team !== view.team && w.enemy !== view.team);
  if (you.length && withJoin) lines.push({ tone: 'cost', icon: 'unit-spearman', text: `You would join the war against ${names(view, you)}, which attacked your new ally` });
  if (againstYou.length) lines.push({ tone: 'cost', icon: 'unit-spearman', text: o.type === 'DeclareWar'
    ? `${leadNames(view, againstYou)}, ${againstYou.length > 1 ? 'allies' : 'an ally'} of ${whose}, would defend them and be at War with you at once`
    : `${leadNames(view, againstYou)}, ${againstYou.length > 1 ? 'allies' : 'an ally'} of ${whose}, would also be at War with you at once` });
  if (helpers.length) lines.push({ tone: 'gain', icon: 'unit-spearman', text: `${leadNames(view, helpers.map((w) => w.team))} would join your war against ${names(view, helpers.map((w) => w.enemy))}` });
  const askedMe = calls.filter((c) => c.team === view.team), asked = calls.filter((c) => c.team !== view.team);
  if (askedMe.length) lines.push({ tone: 'note', text: `You would be asked to join the war on ${names(view, askedMe.map((c) => c.enemy))}. You may decline` });
  if (asked.length) lines.push({ tone: 'note', text: o.type === 'DeclareWar'
    ? `${leadNames(view, asked.map((c) => c.team))}, your ${asked.length > 1 ? 'allies' : 'ally'}, would be asked to join this war. ${asked.length > 1 ? 'Each' : 'They'} may decline.`
    : `${leadNames(view, asked.map((c) => c.team))} would be asked to join your war on ${names(view, asked.map((c) => c.enemy))}. They may decline` });
  return lines;
}

/** An Alliance offer's lead line, right under its button: the war it brings you into ("Joins you to the war against Sparta"). */
export function joinWarLine(action: DiplomaticAction, view: PlayerView): string | null {
  const you = (action.new_wars ?? []).filter((w) => w.team === view.team).map((w) => w.enemy);
  return you.length ? `Joins you to the war against ${names(view, you)}` : null;
}

/** Name the single pairwise war this Peace ends and any wars that continue. */
function agreeLines(action: DiplomaticAction, view: PlayerView): ForYou[] {
  const o = action.order;
  // Only a Peace ends wars: an Alliance or any other offer never prints the Peace rule.
  const kind = o.type === 'ProposeTreaty' ? o.kind
    : o.type === 'RespondToProposal' ? (view.diplomacy.proposals.find((p) => p.id === o.proposal)?.kind ?? 'Peace') : null;
  if (kind !== 'Peace') return [];
  const p = o.type === 'RespondToProposal' ? view.diplomacy.proposals.find((offer) => offer.id === o.proposal) : undefined;
  const scope = p ? peaceScope(view, p) : peaceScopeForAction(view, action);
  if (!scope) return [];
  return [{ tone: 'note', text: [scope.title + '.', scope.reason, 'Both teams must agree.'].filter(Boolean).join(' ') }];
}

/** The plain consequences of an empire-row action, shown beside its button (never collapsed). */
export function actionLines(action: DiplomaticAction, view: PlayerView): ForYou[] {
  const o = action.order;
  switch (o.type) {
    case 'ProposeTreaty':
      // Open Borders and Trade: the definition above the button already says what they do.
      if (o.kind === 'OpenBorders' || o.kind === 'Trade') return [];
      return o.kind === 'Alliance' ? [...warLines(action, view, false), ...allianceCosts(action, view)]
        : [...agreeLines(action, view), { tone: 'note', text: `If accepted, Peace starts the turn after, guaranteed for ${TREATY_TERMS.guaranteeTurns} turns. Borders close.` }];
    case 'BreakTreaty':
      if (o.agreement === 'OpenBorders') return [{ tone: 'note', text: 'No betrayal. Units inside may stay, but can’t attack, heal or fortify there.' }];
      // Leaving at no cost is said once, in the Alliance's own lines above (allianceLines).
      return [...betrayalLines(action, view),
        { tone: 'note', text: `The Alliance ends turn ${action.effective_turn}: no more shared sight or open borders` },
        { tone: 'cost', text: `If you leave, starting or choosing to join a war against them through turn ${action.effective_turn + 9} is a betrayal` }];
    case 'DeclareWar': {
      const allied = relationWith(view, o.against)?.state === 'Alliance';
      return action.betrayal
        ? [
            ...betrayalLines(action, view),
            ...warLines(action, view),
            {
              tone: 'note',
              text: allied
                ? `War starts turn ${action.effective_turn}; the Alliance ends`
                : action.effective_turn === view.turn
                  ? 'War starts now: attacks you order this turn happen this turn; active deals end'
                  : `War starts turn ${action.effective_turn}; active deals end`,
            },
          ]
        : [...warLines(action, view), { tone: 'note', text: action.effective_turn === view.turn ? 'War starts now: attacks you order this turn happen this turn' : `War starts turn ${action.effective_turn}` }];
    }
    default:
      return [];
  }
}

/**
 * How your other plans change a call to arms: `ended` when a war, an exit or an earlier Join settles it before you can
 * join, `why`, and the `line` that says so to someone still answering.
 */
export function callOutlook(call: WarCall, view: PlayerView, forecastView: PlayerView, declining: boolean): { ended: boolean; why: string | null; line: string | null } {
  const ally = withThe(empireTitle(view, call.ally)), target = withThe(empireTitle(view, call.target));
  const settled = (why: string, declined: string) => ({ ended: true, why, line: `${why}${declining ? declined : ' You don’t need to reply.'}` });
  const ending = callEnding(view, forecastView.diplomacy.queued, call);
  if (ending) {
    const mate = plannedByTeammate(forecastView, ending);
    if (ending.type === 'BreakTreaty' && mate) {
      return settled(`${allyExit(mate, ally)} before you can join.`, ' Your decline takes effect first.');
    }
    return settled(ending.type === 'DeclareWar' && ending.against !== call.ally
      ? `${mate ? upperFirst(possessiveName(mate)) : 'Your'} declaration ${ending.against === call.target ? 'starts the war' : 'puts you at War'} with ${target} before you can join.`
      : `Your Alliance with ${ally} ends before you can join.`, ' Your decline takes effect first.');
  }
  const other = joinedCall(forecastView, call);
  // A later Join adds nothing once this call's own Join is queued: this one brings the war.
  if (!other || (other.id > call.id && willJoin(forecastView, call))) return { ended: false, why: null, line: null };
  const war = `${possessiveName(withThe(empireTitle(view, other.ally)))} war on ${withThe(empireTitle(view, other.target))}`;
  const mate = joinPlannedBy(forecastView, other);
  const why = other.target === call.target ? `${mate ? `${upperFirst(mate)} already ${verbFor(mate, 'plan')}` : 'You already plan'} to join ${war}.` : `${mate ? upperFirst(possessiveName(mate)) : 'Your'} plan to join ${war} also puts you at War with ${target}.`;
  return other.id < call.id ? settled(why, '') : { ended: false, why, line: why };
}
/** "The Mongols call you to war with Athens". */
export function callHeadline(call: WarCall, view: PlayerView): string {
  const caller = empireTitle(view, call.ally);
  return `${upperFirst(withThe(caller))} ${verbFor(caller, 'call')} you to war with ${withThe(empireTitle(view, call.target))}`;
}
/** What a call to arms means for you: the war joining starts, the target's allies it brings, and what declining keeps. */
export function callLines(call: WarCall, view: PlayerView, forecastView: PlayerView): ForYou[] {
  const join = view.diplomacy.actions.find((a) => a.order.type === 'RespondToProposal' && a.order.proposal === call.id && a.order.accept);
  const ally = withThe(empireTitle(view, call.ally)), target = withThe(empireTitle(view, call.target));
  // An Alliance you plan to accept can bring that war too; another call is `joinedCall`'s.
  const other = joinedCall(forecastView, call);
  const peaceEnds = !!other || forecastView.diplomacy.queued.some(({ order }) => order.type === 'RespondToProposal' && order.accept
    && !incomingCalls(forecastView).some((c) => c.id === order.proposal) && bringsWar(forecastView, order, call.target));
  const defenders = (join?.new_wars ?? []).map((w) => w.team);
  const keeps: ForYou = { tone: 'gain', icon: 'ui-check', text: peaceEnds ? `Declining keeps your Alliance with ${ally}` : `Declining keeps your Alliance with ${ally} and your Peace with ${target}` };
  return [
    ...(join?.betrayal && (!other || willJoin(forecastView, call)) ? betrayalLines(join, view) : []),
    // Another Join already brings this War: it is no cost of this one, unless this one is queued too and comes first.
    ...(other && !willJoin(forecastView, call) ? [] : [{ tone: 'cost' as const, icon: 'unit-spearman' as const, text: `Joining puts you at War with ${target} from turn ${join?.effective_turn ?? view.turn + 1}` }]),
    ...(defenders.length ? [{ tone: 'cost' as const, icon: 'unit-spearman', text: `${leadNames(view, defenders)}, ${defenders.length > 1 ? 'allies' : 'an ally'} of ${target}, would be at War with you too` }] : []),
    keeps,
  ];
}


/** Peace closes borders, except where a Yam Relay Station's holder opens its land to every empire. */
export function peaceBorders(relation: Relation, view: PlayerView): string {
  const other = relation.a === view.team ? relation.b : relation.a;
  const holds = (team: number) => (view.courier_halls ?? []).some((h) => view.players.find((p) => p.id === h.holder)?.team === team);
  const theirs = holds(other), ours = holds(view.team);
  // The Open Borders mark beside the relation already names the treaty: the sentence gives only its effect.
  if (bordersOpen(view, other)) return 'borders open both ways';
  return theirs && ours ? 'borders open both ways (Yam Relay Stations)'
    : theirs ? 'their land is open to you (their Yam Relay Station), yours stays closed'
      : ours ? 'your land is open to them (your Yam Relay Station), theirs stays closed' : 'closed borders';
}

/** Where you stand with an empire, in one or two plain sentences. */
/** `security: false` leaves out an Alliance's leaving terms, for a page that says them once on Leave the Alliance. */
export function relationText(relation: Relation, view: PlayerView, options: { security?: boolean } = {}): string[] {
  return [...stateText(relation, view, options), ...limitedWarLines(view, relation.a === view.team ? relation.b : relation.a)];
}

function stateText(relation: Relation, view: PlayerView, { security = true }: { security?: boolean }): string[] {
  if (relation.state === 'War') {
    const other = relation.a === view.team ? relation.b : relation.a;
    return [`War since turn ${relation.effective_turn}. Combat, captures and entry into this team’s territory are allowed.`,
      ...(relation.declarers.includes(other) && !relation.declarers.includes(view.team) ? [`${upperFirst(withThe(empireTitle(view, other)))} started it.`] : [])];
  }
  if (relation.state === 'Peace') {
    return [`No combat or captures; ${peaceBorders(relation, view)}. ${relation.guarantee_until > view.turn
      ? `Peace guaranteed through turn ${relation.guarantee_until - 1}. Earliest War: turn ${relation.guarantee_until}.`
      : 'Declaring War starts it at once.'}`];
  }
  const noGold = isNoGoldPlayer(view);
  const other = relation.a === view.team ? relation.b : relation.a;
  const { breachCost } = allianceTerms(ownedCityCount(view));
  const s = relation.security;
  const waiver = upkeepWaiver(view, other);
  const upkeep = noGold ? '.' : waiver ? ` (${waiver.replace(/^none/, 'no upkeep')}).` : '; you pay 1 Gold a turn for each of your own cities.';
  const lines = [`Shared sight, open borders and mutual defence${upkeep}`];
  if (s && security) {
    // Leaving costs Gold while the exit (next turn) would land before protected_until.
    lines.push(view.turn + 1 < s.protected_until
      ? (noGold
          ? `Protected until turn ${s.protected_until}: leaving is unavailable until then, and declaring War is a betrayal.`
          : `Protected until turn ${s.protected_until}: leaving before then costs ${breachCost} Gold and, like declaring War, is a betrayal.`)
      : 'You can leave now at no cost, but declaring War is a betrayal.');
  }
  if (relation.guarantee_until > view.turn) {
    lines.push(`Peace truce with ${withThe(empireTitle(view, other))} remains guaranteed through turn ${relation.guarantee_until - 1}, even if this Alliance ends.`);
  }
  return lines;
}


/** Deals: an offer's Gold, Gold/turn and materials as terms for the viewer. */
export function goldTerm(p: PeaceProposal, view: PlayerView): ForYou[] {
  const g = goldForViewer(view, p);
  const gpt = gptForViewer(view, p);
  const out: ForYou[] = [];
  if (g > 0) out.push({ tone: 'gain', text: `You get ${g} Gold.`, icon: 'yield-gold' });
  else if (g < 0) out.push({ tone: 'cost', text: `You pay ${-g} Gold.`, icon: 'yield-gold' });
  if (gpt > 0) out.push({ tone: 'gain', text: `You get ${gpt} Gold a turn for ${GPT_DEAL_TURNS} turns.`, icon: 'yield-gold' });
  else if (gpt < 0) out.push({ tone: 'cost', text: `You pay ${-gpt} Gold a turn for ${GPT_DEAL_TURNS} turns.`, icon: 'yield-gold' });
  const food = (p.from === view.team ? -1 : 1) * (p.food_per_turn ?? 0);
  if (food) out.push({ tone: food > 0 ? 'gain' : 'cost', text: `You ${food > 0 ? 'get' : 'supply'} ${Math.abs(food)} Food a turn for ${FOOD_DEAL_TURNS} turns.`, icon: 'yield-food' });
  for (const r of resourcesForViewer(view, p)) {
    if (r.amount > 0) out.push({ tone: 'gain', text: `You get ${r.amount} ${r.resource}.` });
    else if (r.amount < 0) out.push({ tone: 'cost', text: `You give ${-r.amount} ${r.resource}.` });
  }
  return out;
}

/**
 * The concrete consequences for the viewer, costs first (red −: the Gold, the promise not to
 * attack, the protected window), then gains (green +).
 */
export function offerForecast(p: PeaceProposal, view: PlayerView, accept: DiplomaticAction | undefined): ForYou[] {
  const noGold = isNoGoldPlayer(view);
  if (p.kind === 'Trade') {
    const terms = goldTerm(p, view);
    return [
      ...(terms.length ? terms : [{ tone: 'note' as const, text: 'No terms specified' }]),
      { tone: 'note', text: 'Diplomatic relations do not change; no truce is created' },
    ];
  }
  if (p.kind === 'OpenBorders') return [
    ...goldTerm(p, view),
    { tone: 'gain', text: 'Your units may enter their land', icon: 'mark-move' },
    { tone: 'note', text: 'Their units may enter yours. Either side can close the borders for free' },
  ];
  if (p.kind === 'Alliance') {
    const { breachCost, protectedTurns } = allianceTerms(ownedCityCount(view));
    const costs = allianceCosts(accept, view);
    return [
      ...goldTerm(p, view),
      // The wars it brings you into come first, then the upkeep and benefits.
      ...(accept ? warLines(accept, view) : []),
      ...costs.filter((l) => l.tone === 'gain'),
      ...costs.filter((l) => l.tone === 'cost'),
      noGold
        ? { tone: 'cost', text: `Protected for ${protectedTurns} turns (leaving is unavailable until then)`, icon: 'ui-alert' }
        : { tone: 'cost', text: `Leaving within ${protectedTurns} turns costs ${breachCost} Gold and is a betrayal`, icon: 'yield-gold' },
      ...costs.filter((l) => l.tone === 'note'),
      { tone: 'gain', text: 'You see everything they see, and your units may enter their land', icon: 'effect-insight' },
      { tone: 'gain', text: 'Neither side can attack the other', icon: 'fortify' },
    ];
  }
  const lines: ForYou[] = [];
  const other = proposalCounterparty(view, p, view.team);
  if (relationWith(view, other)?.state !== 'Alliance') {
    const near = unitsNearOurs(view, other);
    const closest = near[0];
    if (closest) lines.push({ tone: 'cost', text: `You can’t attack their ${closest.unit} ${closest.tiles <= 1 ? 'next to' : `${closest.tiles} tiles from`} ${closest.near}${near.length > 1 ? ` (or their ${near.length - 1} other unit${near.length > 2 ? 's' : ''} nearby)` : ''}`, icon: 'unit-spearman' });
  }
  // Limited wars: the cities come first, they are what this Peace is about.
  lines.unshift(...settlementTerms(view, p));
  const gold = goldTerm(p, view);
  if (gold.length) lines.push(...gold);
  else if (!noGold && !p.settlement) lines.push({ tone: 'note' as const, text: 'Costs no Gold' });
  lines.push({ tone: 'gain', text: `Peace guaranteed through turn ${view.turn + TREATY_TERMS.guaranteeTurns}; after that either side may declare War`, icon: 'fortify' });
  return lines;
}

/** The offer's headline names its proposer; the scope line gives the pairwise effect. */
export function offerHeadline(p: PeaceProposal, view: PlayerView): string {
  return actHeadline(view, p) ?? incomingOfferHeadline(empireTitle(view, p.from), p);
}

export const TEAMMATE_RULE = "Teammates share diplomacy. If teammates give conflicting orders, the lower-numbered seat's order is used and the other is dropped.";
export const RESOLUTION_RULE = 'Your choices take effect when the turn ends. The turn report then shows what happened.';

/**
 * G17: answering completes the decision. Queue the reply, confirm it over the map with Undo, then
 * open the next offer still awaiting a reply, or close the inbox so the map shows.
 */
export function respondToOffer(p: PeaceProposal, action: DiplomaticAction, forecastView: PlayerView, chain = true): void {
  const accepting = action.order.type === 'RespondToProposal' && action.order.accept;
  const what = offerLabel(p);
  const other = proposalCounterparty(forecastView, p, forecastView.team);
  const scope = isPeace(p) ? peaceScope(forecastView, p) : null;
  const subject = scope && (demandName(forecastView, p) ?? scope.subject);
  const done = answerDecision(scope ? [accepting ? `Accepted ${subject}; when both teams agree, it ${scope.ending}.` : `Declined ${subject}; your wars continue.`, scope.reason].filter(Boolean).join(' ') : `${what} from ${withThe(empireTitle(forecastView, other))} ${accepting ? 'accepted' : 'declined'}`,
    (orders) => queueDiplomacy(orders, action.order, forecastView), p.id);
  if (done && chain) goToNextAnswer();
}

/** After an answer: open the next offer or call awaiting a reply, or close the inbox so the map shows. */
export function goToNextAnswer() {
  const s = useGame.getState();
  const view = s.views?.[s.seat];
  const next = view && pendingDecisions(view, s.orders[s.seat] ?? [], s.errors[s.seat] ?? [], s).find((d) => d.kind === 'diplomacy');
  s.set(next?.kind === 'diplomacy' ? { diplomacyTakeover: { mode: 'offer', id: next.id } } : { diplomacyOpen: false });
}

/** Your queued answer to a call to arms, as its line names it. */
export const queuedCallText = (joining: boolean, call: WarCall, view: PlayerView): string =>
  `${joining ? 'Join' : 'Decline'} the war on ${withThe(empireTitle(view, call.target))}`;

/** Answer a call to arms: Join or Decline, confirmed over the map with Undo like an offer. */
export function respondToCall(call: WarCall, action: DiplomaticAction, forecastView: PlayerView): void {
  const joining = action.order.type === 'RespondToProposal' && action.order.accept;
  const ally = withThe(empireTitle(forecastView, call.ally)), target = withThe(empireTitle(forecastView, call.target));
  const done = answerDecision(joining ? `Joining ${possessiveName(ally)} war on ${target}` : `Declined the war on ${target}`,
    (orders) => queueDiplomacy(orders, action.order, forecastView), call.id);
  if (done) goToNextAnswer();
}


const allyExit = (mate: string, ally: string) => `${upperFirst(mate)} ${verbFor(mate, 'leave')} the Alliance with ${ally}`;

/** Why an offer needs no reply: the queued order toward its sender that ends it. `mate`: the teammate whose plan it is. */
export function endingText(o: Order, empire: string, mate: string | null): string {
  const them = withThe(empire);
  if (o.type !== 'DeclareWar') return mate ? allyExit(mate, them) : `Ended by leaving the Alliance with ${them}`;
  return mate ? `Ended by ${possessiveName(mate)} War on ${them}` : `Ended by your War on ${them}`;
}


/** The empire-row actions that fit the relation: one way to War, one way to change the treaty. */
export function fitsRelation(a: DiplomaticAction, relation: Relation, view: PlayerView): boolean {
  const o = a.order;
  const other = relation.a === view.team ? relation.b : relation.a;
  // Deals: Open Borders are offered at Peace while closed, and closed while open.
  if (o.type === 'ProposeTreaty' && o.kind === 'OpenBorders') return relation.state === 'Peace' && !bordersOpen(view, other);
  if (o.type === 'BreakTreaty' && o.agreement === 'OpenBorders') return bordersOpen(view, other);
  if (o.type === 'ProposeTreaty') return o.kind === 'Peace' ? relation.state === 'War' : o.kind === 'Alliance' && relation.state === 'Peace';
  // At Peace a plain declaration; with an ally only the explicit betrayal (the plain one is refused).
  if (o.type === 'DeclareWar') return relation.state !== 'War' && !!o.breach === (relation.state === 'Alliance');
  if (o.type === 'BreakTreaty') return relation.state === 'Alliance';
  return true;
}

/** Bring `el` to the top of the panel's scroll area. scrollIntoView also scrolls overflow-hidden
 * ancestors (the game screen), which shifted the whole UI up at 1000x600: put those back. */
export function scrollToTopWithin(el: Element | null | undefined) {
  el?.scrollIntoView?.({ block: 'start' });
  for (let a = el?.parentElement; a; a = a.parentElement) if (a.scrollTop && !/auto|scroll/.test(getComputedStyle(a).overflowY)) a.scrollTop = 0;
}

