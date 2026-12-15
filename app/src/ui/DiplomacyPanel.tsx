import { useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { isReadOnlyObserver, useGame } from '../store';
import { describeOrder, errorsWhere } from '../orders';
import { betrayalsBy, blockedByContact, callEnding, endsCall, endsOffers, incomingCalls, incomingOffers, notMetText, offerLabel, otherTeam, proposalCounterparty, queueDiplomacy, relationWith, teamName, treatyLabel, withLocalDiplomacy, withoutOrdersTo, sameDiplomaticAction } from '../diplomacy';
import { activeGptDealsWith, activeResourceDealsWith, bordersOpen, canGiftTo, clampDealGold, clampDealGpt, dealsOn, freeGold, freeGpt, giftRecipient, goldForViewer, GPT_DEAL_TURNS, gptForViewer, incomingOfferHeadline, RESOURCE_DEAL_TURNS, resourcesForViewer, sentOfferGold, withDealTerms } from '../deals';
import type { DiplomaticAction, Order, PeaceProposal, PlayerView, Relation, ResourceTerm, TeamId, TreatyKind, WarCall } from '../types';
import './DiplomacyPanel.css';
import { CostChip, GainChip, diplomacySpends } from './CostChip';
import { answerDecision } from '../notice';
import { pendingDecisions } from '../turnFlow';
import { topDismissible } from '../gameplayKeys';
import { closeTips, Tip } from './Tip';
import { Icon, Kbd } from './bits';
import { useCoarsePointer } from './useCoarsePointer';
import { usePhoneLayout } from './usePhoneLayout';
import { empireMembers, empireOfPlayer, empireTitle, isTeamAlive, unitsNearOurs } from '../empires';
import { playerColor, playerInk } from '../theme';
import { EmpireMark, EmpireWhere } from './EmpireIdentity';
import { ALLIANCE_SHARES, allianceTerms, TREATY_TERMS, treatyDefinition } from '../treaties';
import { FACTION_INFO, isNoGoldPlayer } from '../data';
import { YIELD_COLORS } from '../theme';
import { PortraitFrame, PortraitRoundel, StarDivider } from './premium';
import { RelationBadge, RingMedallion, TreatyEmblem } from './ringMedallion';
import { Amount, Amounts } from './Amounts';
import { GIFT_RIVAL_RULE, GiftControl, TeamGifts } from './GiveGold';
import { QueuedDiplomacyLine, useJustQueued } from './QueuedDiplomacyLine';
import { shownAiLevel } from '../aiLevel';
import { publicRelationsModel } from '../relations';
import { peaceScope, peaceScopeForAction } from '../peaceScope';
import { hiddenEmpire, OUTSTANDING, pendingOfferReason, recentOfferOutcomes, replacesText } from '../offerStatus';
import { firstDealKind, TRADE_TREATIES } from '../quickTrade';
import { QuickTradeView, TradeCell, useTradeRows } from './QuickTradeView';
import { VpPips } from './vpParts';

const treatyName = (p: Pick<PeaceProposal, 'kind'>) => treatyLabel(p.kind);
/** A Peace offer (a missing kind is Peace): the only kind with a pairwise war scope. */
const isPeace = (p: Pick<PeaceProposal, 'kind'> | undefined) => !!p && (p.kind ?? 'Peace') === 'Peace';

function actionLabel(action: DiplomaticAction, view: PlayerView): string {
  const o = action.order;
  const peace = peaceScopeForAction(view, action);
  return o.type === 'RespondToProposal' ? (o.accept ? acceptLabel(view.diplomacy.proposals.find((p) => p.id === o.proposal), view) : declineLabel(view.diplomacy.proposals.find((p) => p.id === o.proposal), view))
    : o.type === 'DeclareWar' ? (relationWith(view, o.against)?.state === 'Alliance' ? 'Declare War on your ally' : 'Declare War')
    : o.type === 'ProposeTreaty' ? (peace ? `Offer ${peace.subject}` : `Offer ${treatyLabel(o.kind)}`)
    : o.type === 'BreakTreaty' ? (o.agreement === 'OpenBorders' ? 'Close borders' : 'Leave the Alliance') : 'Withdraw offer';
}

/** What accepting says. */
function acceptLabel(p: PeaceProposal | undefined, view: PlayerView): string {
  return isPeace(p) ? `Accept ${peaceScope(view, p!).subject}` : p ? `Accept ${treatyName(p)}` : 'Accept Peace';
}
function declineLabel(p: PeaceProposal | undefined, view: PlayerView): string {
  return isPeace(p) ? `Decline ${peaceScope(view, p!).subject}` : 'Decline';
}

export type ForYou = { tone: 'cost' | 'gain' | 'note'; text: string; icon?: string };

/**
 * A term of a treaty as a medallion row (the faction sheet's language): a red ring and a falling
 * arrow for what it costs you (Gold in its gold ink), a green ring and a rising arrow for what you
 * gain, and a plain muted line for a note. The words stay the same, and the screen-reader prefix.
 */
function TermLine({ tone, icon, children }: ForYou & { children: ReactNode }) {
  if (tone === 'note') return <li className="for-you-line term note"><span className="for-you-mark" aria-hidden="true">·</span><span>{children}</span></li>;
  const glyph = icon ?? (tone === 'cost' ? 'ui-alert' : 'ui-check');
  return <li className={`for-you-line term ${tone}`}>
    <span className="term-md" aria-hidden="true"><RingMedallion icon={glyph} tone={tone === 'cost' ? 'bad' : 'good'} size={26} iconColor={glyph === 'yield-gold' ? YIELD_COLORS.gold : undefined} /></span>
    <span className="sr-only">{tone === 'cost' ? 'Cost: ' : 'Gain: '}</span>
    <span>{children}</span>
  </li>;
}
export const Terms = ({ items, className }: { items: ForYou[]; className?: string }) =>
  <ul className={`for-you-list ${className ?? ''}`}>{items.map((l) => <TermLine key={l.text} {...l}><Amounts text={l.text} /></TermLine>)}</ul>;

/**
 * What an Alliance costs the viewer: its upkeep, stated once as the cost.
 */
function allianceCosts(action: DiplomaticAction | undefined, view: PlayerView): ForYou[] {
  if (isNoGoldPlayer(view)) return [];
  const terms = allianceTerms(view.cities.filter((c) => c.owner === view.me).length);
  const upkeep = action?.upkeep ?? terms.upkeep;
  return [{ tone: 'cost', text: `Upkeep ${upkeep} Gold/turn`, icon: 'yield-gold' }];
}

/** Betraying an ally: what it costs and who stops allying with you, in red. */
function betrayalLines(action: DiplomaticAction, view: PlayerView): ForYou[] {
  const team = otherTeam(view, action.order);
  const them = team === null ? 'They' : empireTitle(view, team);
  const { protectedTurns, betrayalTurns } = allianceTerms(view.cities.filter((c) => c.owner === view.me).length);
  const lines: ForYou[] = [];
  if (action.cost > 0) lines.push({ tone: 'cost', text: `Costs ${action.cost} Gold: inside the ${protectedTurns}-turn protected window`, icon: 'yield-gold' });
  if (action.betrayal) lines.push({ tone: 'cost', text: `Betrayal: ${them} won't ally with you for ${betrayalTurns} turns`, icon: 'ui-alert' });
  return lines;
}

const names = (view: PlayerView, teams: TeamId[]) => [...new Set(teams)].map((t) => empireTitle(view, t)).join(' and ');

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
  const you = wars.filter((w) => w.team === view.team).map((w) => w.enemy);
  const againstYou = wars.filter((w) => w.enemy === view.team).map((w) => w.team);
  const helpers = wars.filter((w) => w.team !== view.team && w.enemy !== view.team);
  if (you.length && withJoin) lines.push({ tone: 'cost', icon: 'unit-spearman', text: `You would join the war against ${names(view, you)}, which attacked your new ally` });
  if (againstYou.length) lines.push({ tone: 'cost', icon: 'unit-spearman', text: o.type === 'DeclareWar'
    ? `${names(view, againstYou)}, ${againstYou.length > 1 ? 'allies' : 'an ally'} of ${target === null ? 'them' : empireTitle(view, target)}, would defend them and be at War with you at once`
    : `${names(view, againstYou)}, ${againstYou.length > 1 ? 'allies' : 'an ally'} of ${target === null ? 'them' : empireTitle(view, target)}, would also be at War with you at once` });
  if (helpers.length) lines.push({ tone: 'gain', icon: 'unit-spearman', text: `${names(view, helpers.map((w) => w.team))} would join your war against ${names(view, helpers.map((w) => w.enemy))}` });
  const askedMe = calls.filter((c) => c.team === view.team), asked = calls.filter((c) => c.team !== view.team);
  if (askedMe.length) lines.push({ tone: 'note', text: `You would be asked to join the war on ${names(view, askedMe.map((c) => c.enemy))}. You may decline` });
  if (asked.length) lines.push({ tone: 'note', text: o.type === 'DeclareWar'
    ? `${names(view, asked.map((c) => c.team))}, your ${asked.length > 1 ? 'allies' : 'ally'}, would be asked to join this war. ${asked.length > 1 ? 'Each' : 'They'} may decline.`
    : `${names(view, asked.map((c) => c.team))} would be asked to join your war on ${names(view, asked.map((c) => c.enemy))}. They may decline` });
  return lines;
}

/** An Alliance offer's lead line, right under its button: the war it brings you into ("Joins you to the war against Sparta"). */
function joinWarLine(action: DiplomaticAction, view: PlayerView): string | null {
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
      if (o.agreement === 'OpenBorders') return [{ tone: 'note', text: 'No betrayal. Units inside may stay, but cannot heal or fortify there.' }];
      // Leaving at no cost is said once, in the Alliance's own lines above (allianceLines).
      return [...betrayalLines(action, view),
        { tone: 'note', text: `The Alliance ends turn ${action.effective_turn}: no more shared sight or open borders` }];
    case 'DeclareWar': {
      const allied = relationWith(view, o.against)?.state === 'Alliance';
      return action.betrayal
        ? [
            ...betrayalLines(action, view),
            ...warLines(action, view),
            {
              tone: 'note',
              text: allied
                ? `War begins turn ${action.effective_turn}; the Alliance ends`
                : action.effective_turn === view.turn
                  ? 'War starts now: attacks you order this turn happen this turn; active deals end'
                  : `War begins turn ${action.effective_turn}; active deals end`,
            },
          ]
        : [...warLines(action, view), { tone: 'note', text: action.effective_turn === view.turn ? 'War starts now: attacks you order this turn happen this turn' : `War begins turn ${action.effective_turn}` }];
    }
    default:
      return [];
  }
}

// A teammate's lower-numbered seat can win this call with a decline.
function willJoin(view: PlayerView, call: WarCall): boolean {
  const plans = view.diplomacy.queued;
  const reply = plans.find(({ order }) => order.type === 'RespondToProposal' && order.proposal === call.id)?.order;
  return reply?.type === 'RespondToProposal' && reply.accept && !callEnding(view, plans, call);
}

/**
 * A diplomatic order. `compact` is used by decision cards that explain it
 * themselves. `gold` (deals) is the Gold an offer carries, from our side: positive we pay it,
 * negative we ask for it (`DealGold`).
 */
function Action({ action, view, orders, compact = false, gold = 0, goldPerTurn = 0 }: { action: DiplomaticAction; view: PlayerView; orders: Order[]; compact?: boolean; gold?: number; goldPerTurn?: number }) {
  const queuedOrder = orders.find((o) => sameDiplomaticAction(o, action.order));
  const queued = !!queuedOrder;
  const justQueued = useJustQueued(queued);
  const label = actionLabel(action, view);
  const chipId = useId();
  const gptChipId = useId();
  const offer = action.order.type === 'ProposeTreaty';
  const offerKind = action.order.type === 'ProposeTreaty' ? action.order.kind : null;
  const deal = offer ? clampDealGold(gold) : 0;
  const dealGpt = offer ? clampDealGpt(goldPerTurn) : 0;
  // Gold or GPT we would pay that exceeds treasury / net GPT: the offer can't be sent. It replaces any
  // queued order to the same team (`queueDiplomacy`), so that order's Gold is not counted.
  const rest = withoutOrdersTo(view, orders, otherTeam(view, action.order));
  const short = (deal > 0 && deal > freeGold(view, rest)) || (dealGpt > 0 && dealGpt > freeGpt(view, rest));
  // Alliance costs are itemised beneath the button, once.
  const allianceOffer = action.order.type === 'ProposeTreaty' && action.order.kind === 'Alliance';
  const spends = queued || action.blocked_reason || short ? []
    : [...(allianceOffer ? [] : diplomacySpends(action, view, rest)), ...(deal > 0 ? [{ unit: 'Gold' as const, amount: deal }] : [])];
  const queuedTerms = queuedOrder?.type === 'ProposeTreaty' ? sentOfferGold(queuedOrder) : null;
  // "You ask": the Gold we would get shows as a green chip, as "You pay" shows its red one.
  const asks = !queued && !action.blocked_reason && deal < 0 ? -deal : 0;
  const gptChip = !queued && !action.blocked_reason && !short ? dealGpt : 0;
  const describedBy = [spends.length ? chipId : null, gptChip !== 0 ? gptChipId : null].filter(Boolean).join(' ') || undefined;
  const cancel = () => useGame.getState().editOrders((orders) => orders.filter((o) => !sameDiplomaticAction(o, action.order)));
  // Offering Peace and declaring War open their full-screen plates (PeaceTalks.tsx), which show any refusal in place.
  const opensPlate = action.order.type === 'DeclareWar' || (action.order.type === 'ProposeTreaty' && action.order.kind === 'Peace');
  const button = <button className={`btn${spends.length || asks || gptChip !== 0 ? ' spends' : ''}`}
    aria-label={label} aria-describedby={describedBy} disabled={view.finished || (!opensPlate && (!!action.blocked_reason || short))}
    onClick={() => action.order.type === 'ProposeTreaty' && action.order.kind === 'Peace'
      ? useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: action.order.to, kind: 'Peace' } })
      : action.order.type === 'DeclareWar'
        ? useGame.getState().set({ diplomacyTakeover: { mode: 'war', team: action.order.against } })
        : useGame.getState().editOrders((orders) => queueDiplomacy(orders, withDealTerms(action.order, deal, dealGpt), view))}>
    <span>{label}</span>
    {asks > 0 && <GainChip amount={asks} when="if accepted" />}
    <CostChip id={chipId} spends={spends} when={offer ? 'if accepted' : undefined} />
    {gptChip > 0 && <span id={gptChipId} className="cost-chip" data-gpt-cost-chip>−{gptChip} Gold a turn, {GPT_DEAL_TURNS} turns if accepted</span>}
    {gptChip < 0 && <span id={gptChipId} className="cost-lead-chip gain-chip" data-gpt-gain-chip>+{Math.abs(gptChip)} Gold a turn, {GPT_DEAL_TURNS} turns if accepted</span>}
  </button>;
  const queuedLine = queued && <QueuedDiplomacyLine name={offerKind ? `${treatyLabel(offerKind)} offer` : label} onCancel={cancel} testId="diplomacy-queued" focus={justQueued}>
    <Amounts text={`${offer ? 'sent' : 'happens'} when you end the turn.${queuedTerms ? ` ${queuedTerms}` : ''}`} />
  </QueuedDiplomacyLine>;
  if (compact) return queuedLine || button;
  const lines = action.blocked_reason ? [] : actionLines(action, view);
  const lostJoins = !queued && !action.blocked_reason && !view.finished && endsOffers(action.order)
    ? incomingCalls(view).filter((c) => endsCall(action.order, c) && willJoin(view, c)) : [];
  const replaces = !queued && !action.blocked_reason && !view.finished ? replacesText(view, orders, action.order) : null;
  const join = !action.blocked_reason && action.order.type === 'ProposeTreaty' && action.order.kind === 'Alliance' ? joinWarLine(action, view) : null;
  const definition = action.order.type === 'ProposeTreaty' ? treatyDefinition(action.order.kind) : null;
  return <div className="diplomacy-action">
    {definition && <p className="treaty-definition"><strong>{action.order.type === 'ProposeTreaty' && treatyLabel(action.order.kind)}:</strong> {definition}</p>}
    {queued ? queuedLine : button}
    {lostJoins.map((c) => <p key={c.id} className="diplomacy-replaces">Your queued order to join {empireTitle(view, c.ally)}’s war on {empireTitle(view, c.target)} will lapse.</p>)}
    {replaces && <p className="diplomacy-replaces" data-testid="diplomacy-replaces"><Icon name="ui-alert" size={12} className="ui-mark" /> {replaces}</p>}
    {join && <p className="diplomacy-join-war" data-testid="join-war"><Icon name="unit-spearman" size={13} className="ui-mark" /> {join}</p>}
    {/* A blocked action's reason is stated once for its empire row, not under each button. */}
    {!action.blocked_reason && !queued && <span>{spends.length || deal !== 0 || dealGpt !== 0 || short || (allianceOffer && (action.cost > 0 || (action.upkeep ?? 0) > 0)) ? '' : 'Free · '}{action.effective_turn === view.turn ? 'Takes effect this turn'
      : action.order.type === 'ProposeTreaty' ? `If they accept, it starts on turn ${action.effective_turn}.` : `Takes effect turn ${action.effective_turn}`}</span>}
    {lines.length > 0 && <Terms items={lines} className="diplomacy-action-lines" />}
  </div>;
}

/**
 * The leader screen's actions (Civ 6's leader screen): Make a deal opens the deal table, Give Gold
 * opens in place, ending a treaty follows, and Declare War comes last, below a rule.
 */
function LeaderActions({ actions, view, forecastView, orders, team }: { actions: DiplomaticAction[]; view: PlayerView; forecastView: PlayerView; orders: Order[]; team: TeamId }) {
  const [giving, setGiving] = useState(false);
  const rows = useTradeRows(view, orders);
  useEffect(() => { setGiving(false); }, [team, view.turn]);
  const one = (a: DiplomaticAction) => <Action key={JSON.stringify(a.order)} action={a} view={forecastView} orders={orders} />;
  // Make a deal opens on the first agreement they would take, else the first that can be offered.
  const kind = TRADE_TREATIES.find((k) => rows.get(k)?.find((r) => r.team === team)?.status === 'willing') ?? firstDealKind(view, team);
  const name = empireTitle(view, team);
  const openDeal = (k: TreatyKind | null, gold: number | null) => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team, kind: k, ...(gold !== null ? { gold } : {}) } });
  const endings = actions.filter((a) => a.order.type === 'BreakTreaty');
  const hostile = actions.filter((a) => a.order.type !== 'ProposeTreaty' && a.order.type !== 'BreakTreaty');
  const gift = giftRecipient(view, team) !== null && canGiftTo(view, team) && !view.finished;
  const agree = TRADE_TREATIES.filter((k) => k !== 'OpenBorders' || dealsOn(view))
    .flatMap((k) => { const row = rows.get(k)?.find((r) => r.team === team);
      // A treaty that can't be offered now is left out: the "Not now" line above says why.
      return row && row.status !== 'unavailable' ? [[k, row] as const] : []; });
  return <>
    {agree.length > 0 && <section className="leader-agree" aria-label={`What ${name} would agree to now`} data-testid="leader-agree">
      <h4 className="diplomacy-section">What {name} would agree to now</h4>
      <ul className="leader-agree-list">
        {agree.map(([k, row]) => <li key={k} style={{ display: 'contents' }}>
          <span className="leader-agree-kind"><TreatyEmblem kind={k} size={16} />{treatyLabel(k)}</span>
          <TradeCell row={row} kind={k} empire={name} onOpenDeal={(_t, k2, gold) => openDeal(k2, gold)} />
        </li>)}
      </ul>
    </section>}
    <div className="leader-actions">
      <button type="button" className="btn primary leader-deal" data-testid="make-deal" disabled={!kind || view.finished} onClick={() => openDeal(kind, null)}>Make a deal</button>
      {!kind && !view.finished && <p className="muted" data-testid="make-deal-why">No agreement can be offered to {name} right now.</p>}
      {gift && <button type="button" className="btn" aria-expanded={giving} data-testid="give-gold-open" onClick={() => setGiving((g) => !g)}>Give Gold</button>}
      {gift && giving && <RivalGift view={view} team={team} orders={orders} />}
      {endings.map(one)}
      {hostile.length > 0 && <div className="diplomacy-hostile">{hostile.map(one)}</div>}
    </div>
  </>;
}

/** Deals: Give Gold to a met empire not at War, in its empire detail. */
function RivalGift({ view, team, orders }: { view: PlayerView; team: TeamId; orders: Order[] }) {
  const to = giftRecipient(view, team);
  if (to === null || !canGiftTo(view, team) || view.finished) return null;
  return <div className="deal-gift" data-testid="rival-gift">
    <h5 className="deal-gift-title">Give Gold</h5>
    <GiftControl key={to} view={view} to={to} orders={orders} />
    <p className="muted">{GIFT_RIVAL_RULE}</p>
  </div>;
}

/** Unavailable actions keep their reason beside the control. */
function Unavailable({ actions, view, team }: { actions: DiplomaticAction[]; view: PlayerView; team: TeamId }) {
  const war = actions.find((a) => a.order.type === 'DeclareWar' && a.blocked_reason?.includes('guaranteed through turn'));
  const byReason = new Map<string, string[]>();
  // An offer that waits on another open offer says whose answer it waits for, and by when.
  const reasonOf = (a: DiplomaticAction) => a.blocked_reason === OUTSTANDING ? pendingOfferReason(view, team) ?? a.blocked_reason : a.blocked_reason!;
  for (const a of actions.filter((a) => !war || a.order.type !== 'DeclareWar')) byReason.set(reasonOf(a), [...(byReason.get(reasonOf(a)) ?? []), a.order.type === 'ProposeTreaty' ? treatyLabel(a.order.kind) : actionLabel(a, view)]);
  return <>
    {war && <div className="diplomacy-action diplomacy-unavailable"><button className="btn" disabled aria-label={actionLabel(war, view)}>{actionLabel(war, view)}</button><p className="muted"><Amounts text={war.blocked_reason!} /></p></div>}
    {[...byReason].map(([reason, labels]) => <p className="muted diplomacy-unavailable" key={reason}>Not now: {labels.join(', ')}. <Amounts text={reason} /></p>)}
  </>;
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
function relationText(relation: Relation, view: PlayerView): string[] {
  if (relation.state === 'War') {
    const other = relation.a === view.team ? relation.b : relation.a;
    return [`War since turn ${relation.effective_turn}. Combat, captures and entry into this team’s territory are allowed.`,
      ...(relation.declarers.includes(other) && !relation.declarers.includes(view.team) ? [`${empireTitle(view, other)} started it.`] : [])];
  }
  if (relation.state === 'Peace') {
    return [`No combat or captures; ${peaceBorders(relation, view)}. ${relation.guarantee_until > view.turn
      ? `Peace guaranteed through turn ${relation.guarantee_until - 1}. Earliest War: turn ${relation.guarantee_until}.`
      : 'Declaring War starts it at once.'}`];
  }
  const noGold = isNoGoldPlayer(view);
  const other = relation.a === view.team ? relation.b : relation.a;
  const { breachCost } = allianceTerms(view.cities.filter((c) => c.owner === view.me).length);
  const s = relation.security;
  const upkeepSentence = noGold ? '' : ' You pay 1 Gold a turn for each of your own cities.';
  const lines = [`Shared sight and open borders; no combat. Allies defend each other at once, and each chooses whether to join the other’s wars.${upkeepSentence}`];
  if (s) {
    // Leaving costs Gold while the exit (next turn) would land before protected_until.
    lines.push(view.turn + 1 < s.protected_until
      ? (noGold
          ? `Protected until turn ${s.protected_until}: leaving is unavailable until then. Declaring war on an ally is a betrayal.`
          : `Protected until turn ${s.protected_until}: leaving before then costs ${breachCost} Gold and is a betrayal. Declaring war on an ally is a betrayal.`)
      : 'You can leave now at no cost. Declaring war on an ally is a betrayal.');
  }
  if (relation.guarantee_until > view.turn) {
    lines.push(`Peace truce with ${empireTitle(view, other)} remains guaranteed through turn ${relation.guarantee_until - 1}, even if this Alliance ends.`);
  }
  return lines;
}

/** The plain-language meaning under an offer's headline. */
function offerMeaning(p: PeaceProposal): ReactNode {
  return p.kind === 'Alliance' ? ALLIANCE_SHARES : treatyDefinition(p.kind ?? 'Peace')!;
}

/** Deals: an offer's Gold, Gold/turn and strategic resource leases as terms for the viewer. */
export function goldTerm(p: PeaceProposal, view: PlayerView): ForYou[] {
  const g = goldForViewer(view, p);
  const gpt = gptForViewer(view, p);
  const out: ForYou[] = [];
  if (g > 0) out.push({ tone: 'gain', text: `You get ${g} Gold.`, icon: 'yield-gold' });
  else if (g < 0) out.push({ tone: 'cost', text: `You pay ${-g} Gold.`, icon: 'yield-gold' });
  if (gpt > 0) out.push({ tone: 'gain', text: `You get ${gpt} Gold a turn for ${GPT_DEAL_TURNS} turns.`, icon: 'yield-gold' });
  else if (gpt < 0) out.push({ tone: 'cost', text: `You pay ${-gpt} Gold a turn for ${GPT_DEAL_TURNS} turns.`, icon: 'yield-gold' });
  for (const r of resourcesForViewer(view, p)) {
    if (r.amount > 0) out.push({ tone: 'gain', text: `You get ${r.amount} ${r.resource} for ${RESOURCE_DEAL_TURNS} turns.` });
    else if (r.amount < 0) out.push({ tone: 'cost', text: `You supply ${-r.amount} ${r.resource} for ${RESOURCE_DEAL_TURNS} turns.` });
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
    const { breachCost, protectedTurns } = allianceTerms(view.cities.filter((c) => c.owner === view.me).length);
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
  const gold = goldTerm(p, view);
  if (gold.length) lines.push(...gold);
  else if (!noGold) lines.push({ tone: 'note' as const, text: 'Costs no Gold' });
  lines.push({ tone: 'gain', text: `Peace guaranteed through turn ${view.turn + TREATY_TERMS.guaranteeTurns}; after that either side may declare war`, icon: 'fortify' });
  return lines;
}

/** The offer's headline names its proposer; the scope line gives the pairwise effect. */
export function offerHeadline(p: PeaceProposal, view: PlayerView): string {
  return incomingOfferHeadline(empireTitle(view, p.from), p);
}

const TEAMMATE_RULE = "Teammates share diplomacy. If teammates give conflicting orders, the lower-numbered seat's order is used and the other is dropped.";
const RESOLUTION_RULE = 'Your choices take effect when the turn ends. The turn report then shows what happened.';

/**
 * G17: answering completes the decision. Queue the reply, confirm it over the map with Undo, then
 * go to the next offer still awaiting a reply, or close the inbox so the map shows.
 */
export function respondToOffer(p: PeaceProposal, action: DiplomaticAction, forecastView: PlayerView): void {
  const accepting = action.order.type === 'RespondToProposal' && action.order.accept;
  const what = offerLabel(p);
  const other = proposalCounterparty(forecastView, p, forecastView.team);
  const scope = isPeace(p) ? peaceScope(forecastView, p) : null;
  const done = answerDecision(scope ? [accepting ? `Accepted ${scope.subject}; when both teams agree, it ${scope.ending}.` : `Declined ${scope.subject}; your wars continue.`, scope.reason].filter(Boolean).join(' ') : `${what} from ${empireTitle(forecastView, other)} ${accepting ? 'accepted' : 'declined'}`,
    (orders) => queueDiplomacy(orders, action.order, forecastView), other);
  if (done) goToNextAnswer();
}

/** After an answer: the next decision awaiting a reply, or close the inbox so the map shows. */
function goToNextAnswer() {
  const s = useGame.getState();
  const view = s.views?.[s.seat];
  const next = view && pendingDecisions(view, s.orders[s.seat] ?? [], s.errors[s.seat] ?? [], s).find((d) => d.kind === 'diplomacy');
  if (!next || next.kind !== 'diplomacy') { s.set({ diplomacyOpen: false }); return; }
  s.set({ diplomacyTeam: next.team });
  requestAnimationFrame(() => scrollToTopWithin(document.getElementById(`offer-${next.id}`)?.closest('article')));
}

/** Answer a call to arms: Join or Decline, confirmed over the map with Undo like an offer. */
function respondToCall(call: WarCall, action: DiplomaticAction, forecastView: PlayerView): void {
  const joining = action.order.type === 'RespondToProposal' && action.order.accept;
  const ally = empireTitle(forecastView, call.ally), target = empireTitle(forecastView, call.target);
  const done = answerDecision(joining ? `Joining ${ally}’s war on ${target}` : `Declined ${ally}’s call to arms against ${target}`,
    (orders) => queueDiplomacy(orders, action.order, forecastView), call.ally);
  if (done) goToNextAnswer();
}

/** Join or Decline on a call card; `demoted` is the unchosen choice on an answered card. */
function CallResponse({ call, action, view, demoted = false, hotkey }: { call: WarCall; action: DiplomaticAction; view: PlayerView; demoted?: boolean; hotkey?: string }) {
  const joining = action.order.type === 'RespondToProposal' && action.order.accept;
  const touch = useCoarsePointer();
  const label = `${joining ? `Join the war on ${empireTitle(view, call.target)}` : 'Decline'}${demoted ? ' instead' : ''}`;
  return <button className={`btn${joining && !demoted ? ' primary' : ''}${demoted ? ' quiet' : ''}`}
    aria-label={label} disabled={!!action.blocked_reason || view.finished} onClick={() => respondToCall(call, action, view)}>
    <span>{label}</span>
    {hotkey && !touch && <Kbd>{hotkey}</Kbd>}
  </button>;
}

/** Accept or Decline on an offer card; `demoted` is the unchosen choice on an answered card. */
function OfferResponse({ p, action, view, orders, demoted = false, hotkey }: { p: PeaceProposal; action: DiplomaticAction; view: PlayerView; orders: Order[]; demoted?: boolean; hotkey?: string }) {
  const accepting = action.order.type === 'RespondToProposal' && action.order.accept;
  const chipId = useId();
  const touch = useCoarsePointer();
  const spends = action.blocked_reason || p.kind === 'Alliance' ? []
    // The other queued orders' Gold comes off first; a reply already queued to this offer is the one this button replaces.
    : diplomacySpends(action, view, orders.filter((o) => !(o.type === 'RespondToProposal' && o.proposal === p.id)));
  const fullLabel = `${actionLabel(action, view)}${demoted ? ' instead' : ''}`;
  const label = p.kind !== 'Alliance' ? `${accepting ? `Accept ${treatyName(p)}` : 'Decline'}${demoted ? ' instead' : ''}` : fullLabel;
  return <button className={`btn${accepting && !demoted ? ' primary' : ''}${demoted ? ' quiet' : ''}${spends.length ? ' spends' : ''}`}
    aria-label={fullLabel} aria-describedby={spends.length ? chipId : undefined} disabled={!!action.blocked_reason || view.finished}
    onClick={() => respondToOffer(p, action, view)}>
    <span>{label}</span>
    {hotkey && !touch && <Kbd>{hotkey}</Kbd>}
    <CostChip id={chipId} spends={spends} />
  </button>;
}

/**
 * G19: A accepts and D declines the first offer still awaiting a reply, while the inbox is the
 * surface on top and focus isn't in a text field. Return stays G15's "close the inbox": it never
 * accepts a costly offer. The inbox pauses map keys, so A and D don't pan while it is open.
 */
function answerKey(e: KeyboardEvent) {
  if (e.defaultPrevented || e.repeat || e.isComposing || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
  const key = e.key.toLowerCase();
  if (key !== 'a' && key !== 'd') return;
  if ((e.target as HTMLElement | null)?.closest?.('input, textarea, select, [contenteditable=""], [contenteditable="true"]')) return;
  if (topDismissible(document) !== 'diplomacy') return;
  const s = useGame.getState();
  const view = s.views?.[s.seat];
  if (!view || view.finished || isReadOnlyObserver(s)) return;
  const next = pendingDecisions(view, s.orders[s.seat] ?? [], s.errors[s.seat] ?? [], s).find((d) => d.kind === 'diplomacy');
  const answer = (id: number) => view.diplomacy.actions.find((a) => a.order.type === 'RespondToProposal' && a.order.proposal === id && a.order.accept === (key === 'a'));
  const call = next?.kind === 'diplomacy' ? incomingCalls(view).find((x) => x.id === next.id) : undefined;
  if (call) {
    const action = answer(call.id);
    if (!action || action.blocked_reason) return;
    e.preventDefault();
    e.stopPropagation();
    respondToCall(call, action, withLocalDiplomacy(view, s.humans, s.orders));
    return;
  }
  const p = next?.kind === 'diplomacy' ? view.diplomacy.proposals.find((x) => x.id === next.id) : undefined;
  const action = p && answer(p.id);
  if (!p || !action || action.blocked_reason) return;
  e.preventDefault();
  e.stopPropagation();
  respondToOffer(p, action, withLocalDiplomacy(view, s.humans, s.orders));
}

/** Why an offer needs no reply: the queued order toward its sender that ends it. */
function endingText(o: Order, empire: string): string {
  return o.type === 'DeclareWar' ? `Ended by your War on ${empire}` : `Ended by leaving the Alliance with ${empire}`;
}

/** An offer awaiting our reply, as one decision: who, what it means, what it costs us, Accept or Decline. */
function OfferCard({ p, view, forecastView, orders, current, ending }: {
  p: PeaceProposal; view: PlayerView; forecastView: PlayerView; orders: Order[];
  /** The offer A and D answer (G19). */
  current: boolean;
  /** A queued war or exit toward the sender that ends this offer: it needs no reply. */
  ending?: Order;
}) {
  const d = view.diplomacy;
  const responses = d.actions.filter((a) => a.order.type === 'RespondToProposal' && a.order.proposal === p.id);
  const accept = responses.find((a) => a.order.type === 'RespondToProposal' && a.order.accept);
  const decline = responses.find((a) => a.order.type === 'RespondToProposal' && !a.order.accept);
  const kind = p.kind ?? 'Peace';
  const scope = kind === 'Peace' ? peaceScope(view, p) : null;
  const queuedAccept = !!accept && orders.some((o) => sameDiplomaticAction(o, accept.order));
  const queuedDecline = !!decline && orders.some((o) => sameDiplomaticAction(o, decline.order));
  const justAnswered = useJustQueued(queuedAccept || queuedDecline);
  // A disabled Accept shows one plain reason ("Can't accept now"), never a warning about accepting.
  const blocked = !!accept?.blocked_reason;
  const members = empireMembers(view, p.from);
  const leader = members[0];
  const color = playerInk(leader?.id);
  const terms = allianceTerms(view.cities.filter((c) => c.owner === view.me).length);
  const start = accept?.effective_turn ?? view.turn + 1;
  const firstTerms = kind === 'Alliance' ? [...goldTerm(p, view), ...(accept ? warLines(accept, view) : []), ...allianceCosts(accept, view).filter((line) => line.tone !== 'note')] : offerForecast(p, view, accept);
  const moreTerms = kind === 'Alliance' ? offerForecast(p, view, accept).filter((line) => line.tone === 'gain' && !firstTerms.some((first) => first.text === line.text)) : [];
  const benefits = moreTerms.filter((line) => line.tone === 'gain');
  const termBlock = <div className="offer-for-you"><span className="offer-for-you-label">For you</span><Terms items={firstTerms} /></div>;
  return <article className="diplomacy-item offer-card" style={{ ['--empire' as string]: color }} aria-labelledby={`offer-${p.id}`}>
    <div className="offer-top">
      {leader
        ? <PortraitFrame faction={leader.faction} crest={false} className="offer-portrait">
            <span className="offer-emblem"><TreatyEmblem kind={kind} size={36} /></span>
          </PortraitFrame>
        : <TreatyEmblem kind={kind} size={44} />}
      <div className="offer-top-text">
        <h4 className="offer-headline" id={`offer-${p.id}`}>
          <EmpireMark view={view} team={p.from} size={26} />
          <span>{offerHeadline(p, view)}</span>
        </h4>
        <EmpireWhere view={view} team={p.from} />
      </div>
    </div>
    {scope && <p className="offer-scope">{[`Ends your war with ${empireTitle(view, proposalCounterparty(view, p, view.team))}.`, scope.reason].filter(Boolean).join(' ')}</p>}
    {scope && !ending && !queuedAccept && !queuedDecline && <button className="link" onClick={() => useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id: p.id } })}>Open peace talks</button>}
    {kind === 'Alliance' && termBlock}
    {/* The immediate costs lead, then Accept and Decline stay visible at 1000x600.
        The longer payment rule and other details stay folded below. */}
    {/* An answered offer shows a ready line; the other choice steps back. */}
    {ending && !queuedAccept && !queuedDecline ? <>
      <div className="offer-answered">
        <span className="offer-status offer-answer" role="status"><Icon name="ui-check" size={12} className="ui-mark" /> {endingText(ending, empireTitle(view, proposalCounterparty(view, p, view.team)))}</span>
      </div>
      <p className="muted offer-undo-note">Nothing to answer: the offer ends when the turn ends. To answer it instead, undo that order first.</p>
    </> : queuedAccept || queuedDecline ? <>
      <div className="offer-answered">
        <QueuedDiplomacyLine name={queuedAccept ? `Accept ${treatyName(p)}` : `Decline ${treatyName(p)}`} testId="diplomacy-queued" focus={justAnswered}
          onCancel={() => useGame.getState().editOrders((o) => o.filter((x) => !sameDiplomaticAction(x, (queuedAccept ? accept : decline)!.order)))}>
          {queuedAccept ? 'you accept' : 'you decline'} when you end the turn.{scope
            ? queuedAccept ? ` When both teams agree, it ${scope.ending}.` : ' Your wars continue.'
            : queuedAccept ? ` It starts turn ${accept!.effective_turn}.` : ''}
        </QueuedDiplomacyLine>
        {queuedAccept ? decline && <OfferResponse p={p} action={decline} view={forecastView} orders={orders} demoted />
          : accept && !blocked && <OfferResponse p={p} action={accept} view={forecastView} orders={orders} demoted />}
      </div>
    </> : <div className="offer-actions">
      {accept && <OfferResponse p={p} action={accept} view={forecastView} orders={orders} hotkey={current && !accept.blocked_reason ? 'A' : undefined} />}
      {decline && <OfferResponse p={p} action={decline} view={forecastView} orders={orders} hotkey={current ? 'D' : undefined} />}
      <span className="offer-deadline">Respond by turn {p.respond_by}</span>
    </div>}
    {scope && accept && !ending && !queuedDecline && <p className="offer-agree" data-testid="offer-agree">Both teams must agree.</p>}
    {accept?.blocked_reason && !queuedDecline && !ending && <p className="muted">Can’t accept now: {accept.blocked_reason}</p>}
    {kind !== 'Alliance' && termBlock}
    {benefits.length > 0 && <div className="offer-for-you offer-benefits"><Terms items={benefits} /></div>}
    <details className="offer-explanation"><summary>How this offer works</summary>
      <p className="offer-meaning">{offerMeaning(p)}</p>
    </details>
    {leader && members.length === 1 && <p className="offer-quote">“{FACTION_INFO[leader.faction].motto}”</p>}
    <details className="rules-details"><summary>Rules details</summary>
      {kind === 'Trade'
        ? <>
          <p>Respond by turn {p.respond_by}. If you accept, the trade terms take effect in turn {start} without changing diplomatic relations or creating a truce. If either side cannot cover the terms then, the offer ends and nothing is signed.</p>
        </>
        : kind === 'OpenBorders'
        ? <>
          <p>Respond by turn {p.respond_by}. If you accept, the borders open in turn {start}.{p.gold ? ' The Gold moves then. If the payer cannot pay, the offer ends.' : ''}</p>
        </>
        : kind === 'Alliance'
        ? <>
          <p>The Alliance starts in turn {start}.{isNoGoldPlayer(view) ? '' : ' You pay 1 Gold a turn for each of your own cities.'} Declining is free.</p>
          <p>{isNoGoldPlayer(view)
            ? <>Protected for {terms.protectedTurns} turns after signing (leaving is unavailable until then); declaring war on an ally is always a betrayal. A betrayed team won’t ally with its betrayer for {terms.betrayalTurns} turns.</>
            : <>Leaving within {terms.protectedTurns} turns of signing costs <Amount n={terms.breachCost} unit="Gold" /> and is a betrayal; so is declaring war on an ally at any time. A betrayed team won’t ally with its betrayer for {terms.betrayalTurns} turns.</>}</p>
        </>
        : <>
          <p>Respond by turn {p.respond_by}. Acceptance now starts Peace in turn {start}, guaranteed through turn {view.turn + TREATY_TERMS.guaranteeTurns}. This turn’s attacks still resolve.{p.gold ? ' The Gold moves when Peace is made. If the payer cannot pay then, the offer ends.' : isNoGoldPlayer(view) ? '' : ' Peace costs no Gold.'}</p>
          <p>Borders close. Units left inside may stay, but cannot attack, heal or fortify there; every move must approach an exit.</p>
        </>}
      <p>{RESOLUTION_RULE}</p>
      <p className="muted">{TEAMMATE_RULE}</p>
    </details>
  </article>;
}

/**
 * An ally's call to arms, as one decision: who calls, against whom, and what each answer does.
 * Join is the one primary button; Decline sits beside it and keeps the Alliance.
 */
function CallCard({ call, view, forecastView, orders, current }: { call: WarCall; view: PlayerView; forecastView: PlayerView; orders: Order[]; current: boolean }) {
  const responses = view.diplomacy.actions.filter((a) => a.order.type === 'RespondToProposal' && a.order.proposal === call.id);
  const join = responses.find((a) => a.order.type === 'RespondToProposal' && a.order.accept);
  const decline = responses.find((a) => a.order.type === 'RespondToProposal' && !a.order.accept);
  const queuedJoin = !!join && orders.some((o) => sameDiplomaticAction(o, join.order));
  const queuedDecline = !!decline && orders.some((o) => sameDiplomaticAction(o, decline.order));
  const justAnswered = useJustQueued(queuedJoin || queuedDecline);
  const members = empireMembers(view, call.ally);
  const leader = members[0];
  const ally = empireTitle(view, call.ally), target = empireTitle(view, call.target);
  const ending = callEnding(view, forecastView.diplomacy.queued, call);
  const otherJoin = incomingCalls(view).filter((c) => c.id !== call.id && c.target === call.target && willJoin(forecastView, c))
    .sort((a, b) => a.id - b.id)[0];
  const joinLapses = ending || (otherJoin && otherJoin.id < call.id);
  const defenders = (join?.new_wars ?? []).map((w) => w.team);
  const lines: ForYou[] = [
    { tone: 'cost', icon: 'unit-spearman', text: `Joining puts you at War with ${target} from turn ${join?.effective_turn ?? view.turn + 1}` },
    ...(defenders.length ? [{ tone: 'cost' as const, icon: 'unit-spearman', text: `${names(view, defenders)}, ${defenders.length > 1 ? 'allies' : 'an ally'} of ${target}, would be at War with you too` }] : []),
    { tone: 'gain', icon: 'ui-check', text: otherJoin ? `Declining keeps your Alliance with ${ally}` : `Declining keeps your Alliance with ${ally} and your Peace with ${target}` },
    { tone: 'note', text: 'Declining costs nothing.' },
  ];
  return <article className="diplomacy-item offer-card call-card" style={{ ['--empire' as string]: playerInk(leader?.id) }} aria-labelledby={`offer-${call.id}`}>
    <div className="offer-top">
      {leader ? <PortraitFrame faction={leader.faction} crest={false} className="offer-portrait"><span className="offer-emblem"><Icon name="unit-spearman" size={30} /></span></PortraitFrame>
        : <Icon name="unit-spearman" size={44} />}
      <div className="offer-top-text">
        <h4 className="offer-headline" id={`offer-${call.id}`}>
          <EmpireMark view={view} team={call.ally} size={26} />
          <span>Your ally {ally} calls you to war with {target}.</span>
        </h4>
        <EmpireWhere view={view} team={call.ally} />
      </div>
    </div>
    {ending && <p className="offer-meaning" role="status">
      {ending.type === 'DeclareWar' && ending.against === call.target
        ? `Your declaration starts the war with ${target} before you can join.`
        : `Your Alliance with ${ally} ends before you can join.`}{' '}
      {queuedDecline ? 'Your decline takes effect first.' : 'You don’t need to reply.'}
    </p>}
    {queuedJoin || queuedDecline ? <>
      <div className="offer-answered">
        <QueuedDiplomacyLine name={queuedJoin ? `Join the war on ${target}` : 'Decline the call to arms'} testId="diplomacy-queued" focus={justAnswered}
          onCancel={() => useGame.getState().editOrders((o) => o.filter((x) => !sameDiplomaticAction(x, (queuedJoin ? join : decline)!.order)))}>
          {queuedJoin && joinLapses ? 'this order will lapse.' : queuedJoin ? 'you join when you end the turn.' : 'you decline when you end the turn.'}
        </QueuedDiplomacyLine>
        {queuedJoin ? decline && <CallResponse call={call} action={decline} view={forecastView} demoted />
          : !ending && join && !join.blocked_reason && <CallResponse call={call} action={join} view={forecastView} demoted />}
      </div>
    </> : <div className="offer-actions">
      {!ending && join && <CallResponse call={call} action={join} view={forecastView} hotkey={current && !join.blocked_reason ? 'A' : undefined} />}
      {decline && <CallResponse call={call} action={decline} view={forecastView} hotkey={current ? 'D' : undefined} />}
      {!ending && <span className="offer-deadline">Answer by turn {call.respond_by}</span>}
    </div>}
    {!ending && <>
      {otherJoin && <p className="offer-meaning">You already plan to join {empireTitle(view, otherJoin.ally)}’s war on {target}.</p>}
      {join?.blocked_reason && !queuedDecline && <p className="muted">Can’t join now: {join.blocked_reason}</p>}
      <p className="offer-meaning">{ally} declared this war. You may join or decline; your Alliance stands either way. No answer counts as a decline.</p>
      <div className="offer-for-you"><span className="offer-for-you-label">For you</span>
        <Terms items={lines} />
      </div>
    </>}
    <details className="rules-details"><summary>Rules details</summary>
      <p>An ally that is attacked is defended by its allies at once. A war an ally starts is a call to arms: join it or decline, and the Alliance stands either way. Joining resolves when the turn does, like a declaration, and its allies’ enemies defend against you at once.</p>
      <p>The call stays open for turn {call.created_turn}{call.respond_by > call.created_turn ? ` and turn ${call.respond_by}` : ''}. It ends early if the war ends or the Alliance does.</p>
      <p>{RESOLUTION_RULE}</p>
      <p className="muted">{TEAMMATE_RULE}</p>
    </details>
  </article>;
}

/** An offer we made, or a Peace we have agreed to, waiting on the others. */
function SentOffer({ p, view, forecastView, orders }: { p: PeaceProposal; view: PlayerView; forecastView: PlayerView; orders: Order[] }) {
  const noGold = isNoGoldPlayer(view);
  const terms = p.kind === 'Alliance' ? view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.to === p.to && a.order.kind === 'Alliance') : undefined;
  const ours = p.from === view.team;
  const other = proposalCounterparty(view, p, view.team);
  const lead = empireMembers(view, ours ? p.to : other)[0];
  const waiting = (p.needs ?? []).filter((t) => t !== view.team);
  const scope = isPeace(p) ? peaceScope(view, p) : null;
  const gold = ours ? sentOfferGold(p) : null;
  const sentTerms = p.kind === 'Alliance' ? [...(terms ? warLines(terms, view) : []), ...allianceCosts(terms, view)] : [];
  return <article className="diplomacy-item sent-offer">
    <div className="sent-top">
      {lead && <PortraitRoundel faction={lead.faction} size={44} />}
      <div className="sent-top-text">
        <strong className="empire-line"><EmpireMark view={view} team={ours ? p.to : other} size={22} />{scope ? `${ours ? 'Offered' : 'Agreed to'} ${scope.title}` : ours ? `${offerLabel(p)} offered to ${empireTitle(view, p.to)}` : `You agreed to ${offerLabel(p)} with ${empireTitle(view, other)}`}</strong>
        {scope && <p className="offer-scope">{[scope.reason, 'Both teams must agree.'].filter(Boolean).join(' ')}</p>}
        <p>{ours ? `Awaiting their reply by turn ${p.respond_by}.` : `Waiting for the others by turn ${p.respond_by}.`}{waiting.length > 1 || (!ours && waiting.length) ? ` Still to agree: ${names(view, waiting)}.` : ''}{p.kind === 'Alliance' && !noGold && ' If they accept, you pay upkeep for your cities (one per city, minimum one).'}{gold && ` ${gold}`}</p>
      </div>
      <TreatyEmblem kind={p.kind ?? 'Peace'} size={36} />
    </div>
    {sentTerms.length > 0 && <Terms items={sentTerms} />}
    <div className="diplomacy-actions-row">
      {view.diplomacy.actions.filter((a) => 'proposal' in a.order && a.order.proposal === p.id).map((a, i) => <Action key={i} action={a} view={forecastView} orders={orders} compact />)}
    </div>
  </article>;
}

/** The empire-row actions that fit the relation: one way to War, one way to change the treaty. */
function fitsRelation(a: DiplomaticAction, relation: Relation, view: PlayerView): boolean {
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
function scrollToTopWithin(el: Element | null | undefined) {
  el?.scrollIntoView?.({ block: 'start' });
  for (let a = el?.parentElement; a; a = a.parentElement) if (a.scrollTop && !/auto|scroll/.test(getComputedStyle(a).overflowY)) a.scrollTop = 0;
}

export function DiplomacyPanel() {
  const view = useGame((s) => s.views?.[s.seat]);
  const open = useGame((s) => s.diplomacyOpen);
  const selected = useGame((s) => s.diplomacyTeam);
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const errors = useGame((s) => s.errors[s.seat] ?? []);
  const localOrders = useGame((s) => s.orders);
  const localErrors = useGame((s) => s.errors);
  const humans = useGame((s) => s.humans);
  const reportHistory = useGame((s) => s.reportHistory);
  const seat = useGame((s) => s.seat);
  const dialog = useRef<HTMLDialogElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const closing = useRef(false);
  const relationRef = useRef<HTMLHeadingElement>(null);
  const openRowRef = useRef<HTMLLIElement>(null);
  const awaitingReply = useGame((s) => { const v = s.views?.[s.seat]; return !!v && (incomingOffers(v).length > 0 || incomingCalls(v).length > 0); });
  const [tab, setTab] = useState<'inbox' | 'trade' | 'relations'>('inbox');
  // A phone shows one page at a time: the list of empires, or one empire's page with a way back.
  const phone = usePhoneLayout();
  const visible = open && !!view;
  useEffect(() => { if (open && selected !== null) setTab('inbox'); }, [open, selected]);
  useEffect(() => {
    if (!visible) return;
    window.addEventListener('keydown', answerKey, true);
    return () => window.removeEventListener('keydown', answerKey, true);
  }, [visible]);
  useLayoutEffect(() => {
    const el = dialog.current;
    if (!visible || !el) return;
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    closeTips();
    if (typeof el.showModal === 'function') {
      if (!el.open) el.showModal();
    } else {
      el.setAttribute('open', '');
    }
    closeButton.current?.focus({ preventScroll: true });
    return () => {
      closing.current = true;
      if (typeof el.close === 'function') {
        if (el.open) el.close();
      } else {
        el.removeAttribute('open');
      }
      closing.current = false;
      if (opener?.isConnected) opener.focus({ preventScroll: true });
    };
  }, [visible]);
  useEffect(() => {
    if (!visible) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || e.defaultPrevented || dialog.current?.contains(e.target as Node)) return;
      e.preventDefault();
      useGame.getState().set({ diplomacyOpen: false });
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [visible]);
  // Opened for one empire (its VP-track row or a city card): keep that empire's row visible in the list.
  // An offer awaiting a reply keeps the inbox at top of the main stage; it is the decision.
  useEffect(() => {
    if (phone && visible) { const body = dialog.current?.querySelector('.diplo-body'); if (body) body.scrollTop = 0; return; }
    if (visible && selected !== null && !awaitingReply) scrollToTopWithin(openRowRef.current ?? relationRef.current);
  }, [visible, selected, awaitingReply, phone]);
  if (!visible || !view) return null;
  const close = () => useGame.getState().set({ diplomacyOpen: false });
  const d = view.diplomacy;
  // An empire not met yet is hidden, as in the rivals table: one line counts them.
  const living = view.standings.filter((s) => s.team !== view.team && isTeamAlive(view, s.team));
  const teams = living.filter((s) => !hiddenEmpire(view, s.team, orders));
  const unmetCount = living.length - teams.length;
  const team = selected !== null && teams.some((s) => s.team === selected) ? selected : teams[0]?.team;
  const selectedStanding = team === undefined ? undefined : teams.find((s) => s.team === team);
  const phonePage = !phone ? '' : selected !== null && teams.some((s) => s.team === selected) ? ' phone-empire' : ' phone-list';
  const relation = team === undefined ? undefined : relationWith(view, team);
  const selectedMembers = team === undefined ? [] : empireMembers(view, team);
  const selectedLeader = selectedMembers[0];
  const selectedAiMembers = selectedMembers.filter((p) => !p.is_human);
  const name = (p: number) => empireOfPlayer(view, p);
  const forecastView = withLocalDiplomacy(view, humans, localOrders, localErrors);
  const queued = forecastView.diplomacy.queued.filter((q) => q.player !== view.me);
  const errs = errorsWhere(orders, errors, (o) => otherTeam(view, o) !== null);
  const incoming = incomingOffers(view);
  const calls = incomingCalls(view);
  const pendingOffers = pendingDecisions(view, orders, errors, { humans, orders: localOrders, errors: localErrors }).flatMap((x) => x.kind === 'diplomacy' ? [x.id] : []);
  const currentOffer = pendingOffers[0];
  const outgoing = d.proposals.filter((p) => !incoming.includes(p));
  const teamActions = relation ? d.actions.filter((a) => otherTeam(view, a.order) === team && !('proposal' in a.order) && fitsRelation(a, relation, view)) : [];
  const unmet = teamActions.find(blockedByContact);
  const showTrade = !d.legacy && dealsOn(view);
  const activeTab = tab === 'trade' && !showTrade ? 'inbox' : tab;
  const openDeal = (targetTeam: TeamId, kind: TreatyKind, gold: number | null, gpt?: number, resources?: ResourceTerm[]) =>
    useGame.getState().set({
      diplomacyTakeover: {
        mode: 'deal',
        team: targetTeam,
        kind,
        ...(gold !== null ? { gold } : {}),
        ...(gpt ? { gpt } : {}),
        ...(resources?.length ? { resources } : {}),
      },
    });
  return <dialog ref={dialog} className="diplomacy-panel diplomacy-takeover paper-grain" aria-label="Diplomacy" data-game-overlay data-dismissible="diplomacy" data-testid="diplomacy-takeover"
    onCancel={(e) => { e.preventDefault(); close(); }}
    onClose={(e) => { if (!closing.current && !e.currentTarget.open) close(); }}
    onPointerDown={(e) => {
      if (e.target !== e.currentTarget) return;
      const r = e.currentTarget.getBoundingClientRect();
      if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) close();
    }}
    onKeyDown={(e) => {
      e.stopPropagation();
      if (e.key === 'Escape') { e.preventDefault(); close(); return; }
      if (e.key !== 'Tab') return;
      const stops = [...e.currentTarget.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), select:not(:disabled), summary, [tabindex="0"]')]
        .filter((el) => !el.closest('[hidden], [inert]') && (!el.closest('details:not([open])') || (el.tagName === 'SUMMARY' && el.parentElement?.matches('details:not([open])'))));
      const first = stops[0], last = stops.at(-1);
      if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last?.focus(); }
      else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first?.focus(); }
    }}>
    <header className="diplo-head">
      <div className="diplo-head-title">
        <h2>Diplomacy</h2>
      </div>
      <div className="diplomacy-tabs" role="tablist" aria-label={`Team diplomacy, turn ${view.turn}`}>
        <button role="tab" aria-selected={activeTab === 'inbox'} onClick={() => setTab('inbox')}>Empires</button>
        {showTrade && <button role="tab" aria-selected={activeTab === 'trade'} onClick={() => setTab('trade')}>Quick deals</button>}
        <button role="tab" aria-selected={activeTab === 'relations'} onClick={() => setTab('relations')}>Relations</button>
      </div>
      <button ref={closeButton} className="btn quiet diplo-close" aria-label="Close diplomacy" onClick={close}>Close <Kbd>Esc</Kbd></button>
    </header>
    <div className="report-body diplo-body">
      {activeTab === 'relations' ? <div className="diplo-relations-wrap"><RelationsView view={view} /></div> : activeTab === 'trade' ? <div className="diplo-trade-wrap"><QuickTradeView view={view} orders={orders} unmetCount={unmetCount} onOpenDeal={openDeal} /></div> : d.legacy ? <div className="diplo-legacy"><p>This save uses the original permanent-war rules.</p></div> : <div className={`diplo-grid${phonePage}`}>
        <aside className="diplo-sidebar" aria-label="Living empires">
          <h4 ref={relationRef} className="diplomacy-section">Empires</h4>
          <ul className="empire-list" aria-label="Empires">
            {teams.map((s) => {
              const rowRelation = relationWith(view, s.team);
              const state = rowRelation?.state ?? 'War';
              const isOpen = s.team === team;
              const aiMembers = empireMembers(view, s.team).filter((p) => !p.is_human);
              return <li key={s.team} ref={isOpen ? openRowRef : undefined} className={`empire-row${isOpen ? ' open' : ''}`} style={{ ['--empire' as string]: playerColor(empireMembers(view, s.team)[0]?.id) }}>
                <button className="empire-pick" aria-expanded={isOpen} aria-controls={isOpen ? 'empire-detail' : undefined}
                  onClick={() => useGame.getState().set({ diplomacyTeam: s.team })}>
                  <EmpireMark view={view} team={s.team} size={26} />
                  <span className="empire-pick-identity">
                    <span className="empire-pick-name">{empireTitle(view, s.team)}</span>
                    {aiMembers.some((p) => shownAiLevel(p, view.players)) && <small className="empire-pick-level">{aiMembers.map((p) => aiMembers.length === 1 ? `AI · ${shownAiLevel(p, view.players)}` : `${p.name}: ${shownAiLevel(p, view.players)}`).join(' · ')}</small>}
                    {bordersOpen(view, s.team) && <span className="empire-relation open-borders" title={treatyDefinition('OpenBorders') ?? undefined}><TreatyEmblem kind="OpenBorders" size={16} />Open Borders</span>}
                  </span>
                  <RelationBadge kind={state} title={treatyDefinition(state) ?? undefined}>{state !== 'War' && rowRelation && rowRelation.guarantee_until > view.turn && <> · truce through turn {rowRelation.guarantee_until - 1}</>}</RelationBadge>
                  <Tip hoverOnly className="empire-vp" content={`${s.vp} of ${s.target} VP`}><VpPips className="empire-vp-pips" vp={s.vp} target={s.target} perRow={s.target > 10 ? 10 : undefined} ink={playerInk(empireMembers(view, s.team)[0]?.id ?? 0)} /></Tip>
                </button>
                {/* Where it is (nearest city, Show on map) sits on its own page, not on every row of the list. */}
                {/* Our recent offers it turned down or let lapse, for a few turns after. */}
                {recentOfferOutcomes(view, reportHistory, seat, s.team).map((o) => <p className={`offer-outcome ${o.kind}`} data-testid="offer-outcome" key={`${o.turn}-${o.text}`}>{o.text}</p>)}
                {/* Public record: an empire that broke an alliance, and how long its victim refuses it. */}
                {betrayalsBy(view, s.team).filter((b) => isTeamAlive(view, b.against)).map((b) => <p className="betrayal-line" key={`${b.against}-${b.turn}`}>
                  Broke an alliance on turn {b.turn}: {b.against === view.team ? 'your team' : empireTitle(view, b.against)} won't ally until turn {b.until}
                </p>)}
              </li>;
            })}
            {unmetCount > 0 && <li className="empire-row unmet-summary" data-testid="unmet-empires">
              <span className="relations-unknown" aria-hidden="true">?</span>
              <span><strong>{unmetCount === 1 ? '1 empire' : `${unmetCount} empires`} not met yet.</strong> <span className="muted">Explore to meet them: offers need contact first.</span></span>
            </li>}
          </ul>
          <TeamGifts view={view} />
          <details className="diplomacy-rules"><summary>How diplomacy works</summary>
            <p><strong>Peace:</strong> {treatyDefinition('Peace')}</p>
            <p><strong>Alliance:</strong> {treatyDefinition('Alliance')}</p>
            <p><strong>War:</strong> {treatyDefinition('War')}</p>
            {dealsOn(view) && <p><strong>Open Borders:</strong> {treatyDefinition('OpenBorders')}</p>}
            {d.exploration && <p>Own-team exploration: {d.exploration.native_land} land tiles. Borrowed current sight: {d.exploration.borrowed_current} tiles.</p>}
            <p>{RESOLUTION_RULE}</p>
            <p className="muted">{TEAMMATE_RULE}</p>
          </details>
        </aside>
        <div className="diplo-stage">
          {incoming.length > 0 || calls.length > 0
            ? <section className="diplo-inbox-section" aria-label="Needs your decision">
                <h4 className="diplomacy-section">Needs your decision</h4>
                {calls.map((c) => <CallCard key={`call-${c.id}`} call={c} view={view} forecastView={forecastView} orders={orders} current={c.id === currentOffer} />)}
                {incoming.map((p) => <OfferCard key={p.id} p={p} view={view} forecastView={forecastView} orders={orders} current={p.id === currentOffer}
                  ending={pendingOffers.includes(p.id) ? undefined : forecastView.diplomacy.queued.find((q) => endsOffers(q.order) && otherTeam(view, q.order) === proposalCounterparty(view, p, view.team))?.order} />)}
              </section>
            : <div className="diplo-inbox-empty"><h4 className="diplomacy-section">Needs your decision</h4><p className="muted">No offers waiting.</p></div>}
          {outgoing.map((p) => <SentOffer key={p.id} p={p} view={view} forecastView={forecastView} orders={orders} />)}
          {d.superseded.map((s, i) => <article className="diplomacy-item" key={`superseded-${i}`}>
            <strong>{name(s.player)}’s order was dropped</strong>
            <p><Amounts text={describeOrder(s.order, { ...view, turn: s.reported_turn - 1 })} /></p>
            <p>{name(s.winner)} had the lower-numbered seat: <Amounts text={describeOrder(s.winner_order, { ...view, turn: s.reported_turn - 1 })} />.</p>
          </article>)}
          {queued.map((s, i) => <p key={`queued-${i}`}>Teammate queued: {name(s.player)} · <Amounts text={describeOrder(s.order, view)} /></p>)}
          {(d.replies??[]).length > 0 && <details className="diplomatic-replies" open={!phone}><summary>Recent diplomatic replies</summary>{[...(d.replies??[])].reverse().slice(0,8).map((r)=><article className="diplomacy-item" key={`${r.proposal.id}-${r.effective_turn}`}><strong>{teamName(view,r.proposal.to)} {r.accepted?'accepted':'declined'} {treatyName(r.proposal)} · turn {r.effective_turn}</strong>{r.proposal.explanation?.reasons.map((reason,i)=><p key={i}>{reason}</p>)}</article>)}</details>}
          {team !== undefined && relation && selectedStanding ? <section className="empire-detail" id="empire-detail" style={{ ['--empire' as string]: playerColor(selectedLeader?.id) }} aria-label={`${empireTitle(view, team)} diplomacy`}>
            {phone && <button type="button" className="btn quiet diplo-back" onClick={() => useGame.getState().set({ diplomacyTeam: null })}>‹ All empires</button>}
            <div className="diplo-empire-hero">
              {selectedLeader && (selectedMembers.length === 1
                ? <PortraitFrame faction={selectedLeader.faction} crest={false} className="diplo-hero-portrait" />
                : <PortraitRoundel faction={selectedLeader.faction} size={56} />)}
              <div className="diplo-hero-text">
                <div className="diplo-hero-top">
                  <EmpireMark view={view} team={team} size={30} />
                  <div>
                    <h3 className="diplo-hero-name">{empireTitle(view, team)}</h3>
                    {selectedAiMembers.some((p) => shownAiLevel(p, view.players)) && <small className="empire-pick-level">{selectedAiMembers.map((p) => selectedAiMembers.length === 1 ? `AI · ${shownAiLevel(p, view.players)}` : `${p.name}: ${shownAiLevel(p, view.players)}`).join(' · ')}</small>}
                  </div>
                </div>
                {selectedLeader && selectedMembers.length === 1 && <p className="offer-quote">“{FACTION_INFO[selectedLeader.faction].motto}”</p>}
                <EmpireWhere view={view} team={team} />
              </div>
              <div className="diplo-hero-meta">
                <span className="relation-emblems"><TreatyEmblem kind={relation.state} size={42} />{bordersOpen(view, team) && <TreatyEmblem kind="OpenBorders" size={42} />}</span>
                <span className={`empire-relation ${relation.state.toLowerCase()}`} title={treatyDefinition(relation.state) ?? undefined}>{relation.state}{relation.state !== 'War' && relation.guarantee_until > view.turn && <> · truce through turn {relation.guarantee_until - 1}</>}</span>
                <Tip hoverOnly className="empire-vp" content={`${selectedStanding.vp} of ${selectedStanding.target} VP`}><VpPips className="empire-vp-pips" vp={selectedStanding.vp} target={selectedStanding.target} perRow={selectedStanding.target > 10 ? 10 : undefined} ink={playerInk(empireMembers(view, team)[0]?.id ?? 0)} /></Tip>
              </div>
            </div>
            <div className="diplo-relation-summary">
              {/* A Peace or an Alliance row's own lines state its terms in one sentence; only a War keeps its definition (how a Peace ends it). */}
              {relation.state === 'War' && treatyDefinition(relation.state) && <p className="treaty-definition"><strong>{relation.state}:</strong> {treatyDefinition(relation.state)}</p>}
              {relationText(relation, view).map((line) => <p key={line} className={line.startsWith('Protected until') ? 'diplomacy-protected' : undefined}><Amounts text={line} /></p>)}
              {activeGptDealsWith(view, team).map((g, idx) => {
                const paying = view.players.find((p) => p.id === g.from)?.team === view.team;
                const text = paying
                  ? `Paying ${g.gold_per_turn} Gold a turn (${g.turns_left} ${g.turns_left === 1 ? 'turn' : 'turns'} left).`
                  : `Receiving ${g.gold_per_turn} Gold a turn (${g.turns_left} ${g.turns_left === 1 ? 'turn' : 'turns'} left).`;
                return <p key={`gpt-${g.from}-${g.to}-${idx}`} className={`diplomacy-gpt-deal ${paying ? 'cost' : 'gain'}`} data-testid="active-gpt-deal">
                  <span className="for-you-mark" aria-hidden="true">{paying ? '−' : '+'}</span>{' '}<Amounts text={text} />
                </p>;
              })}
              {activeResourceDealsWith(view, team).map((r, idx) => {
                const supplying = view.players.find((p) => p.id === r.from)?.team === view.team;
                const text = supplying
                  ? `Supplying ${r.amount} ${r.resource} (${r.turns_left} ${r.turns_left === 1 ? 'turn' : 'turns'} left).`
                  : `Receiving ${r.amount} ${r.resource} (${r.turns_left} ${r.turns_left === 1 ? 'turn' : 'turns'} left).`;
                return <p key={`res-${r.from}-${r.to}-${r.resource}-${idx}`} className={`diplomacy-gpt-deal ${supplying ? 'cost' : 'gain'}`} data-testid="active-resource-deal">
                  <span className="for-you-mark" aria-hidden="true">{supplying ? '−' : '+'}</span>{' '}<Amounts text={text} />
                </p>;
              })}
              {/* An empire you haven't met: say so once; its Alliance offer shows disabled. */}
              {unmet && <p className="diplomacy-blocked-reason">{notMetText(unmet.blocked_reason!, empireTitle(view, team))}</p>}
            </div>
            <div className="diplo-actions-ledger">
              <Unavailable actions={teamActions.filter((a) => a.blocked_reason && !blockedByContact(a) && a.order.type === 'ProposeTreaty')} view={view} team={team} />
              <LeaderActions key={team} team={team} actions={teamActions.filter((a) => !a.blocked_reason || a.order.type === 'DeclareWar')} view={view} forecastView={forecastView} orders={orders} />
              <Unavailable actions={teamActions.filter((a) => a.blocked_reason && !blockedByContact(a) && a.order.type !== 'ProposeTreaty' && a.order.type !== 'DeclareWar')} view={view} team={team} />
            </div>
          </section> : teams.length === 0 && <div className="diplo-empty-stage">
            <div className="diplo-empty-card">
              <span className="diplo-empty-emblem" aria-hidden="true">
                <TreatyEmblem kind="Peace" size={44} />
              </span>
              <h3 className="diplo-empty-title">No Envoys at Court Yet</h3>
              <StarDivider className="diplo-empty-divider" />
              <p className="muted">No other empires met yet. Explore the map to make contact and open diplomatic channels.</p>
            </div>
          </div>}
          {errs.map((e, i) => <p className="order-error" key={i}>{e}</p>)}
        </div>
      </div>}
    </div>
  </dialog>;
}

function RelationsView({ view }: { view: PlayerView }) {
  const model = publicRelationsModel(view);
  const mark = (team: number) => model.empires.find((e) => e.team === team)?.known
    ? <EmpireMark view={view} team={team} size={24} />
    : <span className="relations-unknown" aria-hidden="true">?</span>;
  return <section className="relations-view" aria-label="Relations between empires">
    <h4 className="diplomacy-section">Relations</h4>
    <p className="muted relations-key"><span className="relations-sample war"><TreatyEmblem kind="War" size={20} /> War</span><span className="relations-sample alliance"><TreatyEmblem kind="Alliance" size={20} /> Alliance</span><span className="relations-sample"><TreatyEmblem kind="Peace" size={20} /> Peace</span></p>
    <div className="relations-scroll" role="region" aria-label="Relations table" tabIndex={0}>
      <table className="relations-table" style={{ minWidth: 140 + model.empires.length * 60 }}>
        <thead><tr><th scope="col">Empire</th>{model.empires.map((empire) => <th scope="col" key={empire.team} title={empire.name}>{mark(empire.team)}<span className="sr-only">{empire.name}</span></th>)}</tr></thead>
        <tbody>{model.empires.map((empire, row) => <tr key={empire.team}>
          <th scope="row" title={empire.name}>{mark(empire.team)}<span>{empire.name}</span></th>
          {(model.cells[row] ?? []).map((cell) => <td key={cell.b} className={cell.state === 'Self' ? 'relations-self' : undefined}>
            {cell.state === 'Self' ? <span role="img" aria-label={`${empire.name}, itself`} title={empire.name} />
              : cell.state === 'Unknown' ? <Tip hoverOnly content={cell.title}><span className="relations-unknown" aria-label={cell.title}>?</span></Tip>
                : cell.state === 'War' ? <Tip hoverOnly content={cell.title}><span className="relations-cell war" aria-label={cell.title}><TreatyEmblem kind="War" size={23} /></span></Tip>
                  : cell.state === 'Alliance' ? <Tip hoverOnly content={cell.title}><span className="relations-cell alliance" aria-label={cell.title}><TreatyEmblem kind="Alliance" size={23} /></span></Tip>
                    : <Tip hoverOnly content={cell.title}><span className="relations-cell" aria-label={cell.title}><TreatyEmblem kind="Peace" size={23} /></span></Tip>}
          </td>)}
        </tr>)}</tbody>
      </table>
    </div>
    <p className="muted relations-note">{view.ai_alliances && 'In this game the AI empires started allied in pairs. '}Wars and Alliances are public. Unknown empires are hidden until you meet them.{model.empires.length > 4 && ' Scroll sideways to see every empire.'}</p>
  </section>;
}
