import { useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode, type SyntheticEvent } from 'react';
import { endTurn } from '../gameOutcome';
import { isReadOnlyObserver, useGame } from '../store';
import { describeOrder, errorsWhere } from '../orders';
import { betrayalsBy, blockedByContact, endsCall, endsOffers, incomingCalls, incomingOffers, joinLapse, notMetText, offerEnding, offerLabel, otherTeam, plannedByTeammate, proposalCounterparty, queueDiplomacy, relationWith, teamName, treatyLabel, withLocalDiplomacy, withoutOrdersTo, sameDiplomaticAction, willJoin } from '../diplomacy';
import { activeGptDealsWith, activeResourceDealsWith, bordersOpen, canGiftTo, clampDealGold, clampDealGpt, dealsOn, freeGold, freeGpt, giftRecipient, GPT_DEAL_TURNS, sentOfferGold, withDealTerms } from '../deals';
import type { DiplomaticAction, Order, PeaceProposal, PlayerView, ResourceTerm, TeamId, TreatyKind, WarCall } from '../types';
import './DiplomacyPanel.css';
import { replyReason, replyScore } from '../diplomaticReplies';
import { actionLabel, actionLines, allianceCosts, callHeadline, callLines, callOutlook, endingText, fitsRelation, goldTerm, isPeace, joinWarLine, names, offerForecast, offerHeadline, peaceBorders, queuedCallText, relationText, respondToCall, respondToOffer, RESOLUTION_RULE, scrollToTopWithin, TEAMMATE_RULE, treatyName, warLines, type ForYou } from '../diplomacyTerms';
import { CostChip, GainChip, diplomacySpends } from './CostChip';
import { pendingDecisions } from '../turnFlow';
import { topDismissible } from '../gameplayKeys';
import { closeTips, Tip } from './Tip';
import { BreakdownTable, Icon, Kbd } from './bits';
import { useCoarsePointer } from './useCoarsePointer';
import { empireMembers, empireOfPlayer, empireTitle, isTeamAlive, upkeepWaiver } from '../empires';
import { playerColor, playerInk } from '../theme';
import { EmpireMark, EmpireWhere } from './EmpireIdentity';
import { ALLIANCE_SHARES, allianceTerms, treatyDefinition } from '../treaties';
import { FACTION_INFO, isNoGoldPlayer } from '../data';
import { YIELD_COLORS } from '../theme';
import { PortraitFrame, PortraitRoundel, StarDivider } from './premium';
import { RelationBadge, RingMedallion, TreatyEmblem } from './ringMedallion';
import { Amount, Amounts } from './Amounts';
import { OrderText } from './OrderText';
import { GIFT_RIVAL_RULE, GiftControl, TeamGifts } from './GiveGold';
import { QueuedDiplomacyLine, useJustQueued } from './QueuedDiplomacyLine';
import { shownAiLevel } from '../aiLevel';
import { publicRelationsModel } from '../relations';
import { peaceScope } from '../peaceScope';
import { withThe } from '../resources';
import { possessiveName, upperFirst } from '../plural';
import { hiddenEmpire, OUTSTANDING, pendingOfferReason, recentOfferOutcomes, replacesText } from '../offerStatus';
import { firstDealKind, TRADE_TREATIES } from '../quickTrade';
import { QuickTradeView, TradeCell, useTradeRows } from './QuickTradeView';
import { VpPips } from './vpParts';

/** Moved to `diplomacyTerms.ts` (shared with the phone's diplomacy pages); re-exported for the older callers. */
export { actionLines, goldTerm, offerForecast, offerHeadline, peaceBorders, respondToOffer, warLines, type ForYou };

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
    ? incomingCalls(view).filter((c) => endsCall(view, action.order, c) && willJoin(view, c)) : [];
  const replaces = !queued && !action.blocked_reason && !view.finished ? replacesText(view, orders, action.order) : null;
  const join = !action.blocked_reason && action.order.type === 'ProposeTreaty' && action.order.kind === 'Alliance' ? joinWarLine(action, view) : null;
  const definition = action.order.type === 'ProposeTreaty' ? treatyDefinition(action.order.kind) : null;
  return <div className="diplomacy-action">
    {definition && <p className="treaty-definition"><strong>{action.order.type === 'ProposeTreaty' && treatyLabel(action.order.kind)}:</strong> {definition}</p>}
    {queued ? queuedLine : button}
    {lostJoins.map((c) => <p key={c.id} className="diplomacy-replaces">Your queued order to join {possessiveName(withThe(empireTitle(view, c.ally)))} war on {withThe(empireTitle(view, c.target))} won’t happen.</p>)}
    {replaces && <p className="diplomacy-replaces" data-testid="diplomacy-replaces"><Icon name="ui-alert" size={12} className="ui-mark" /> {replaces}</p>}
    {join && <p className="diplomacy-join-war" data-testid="join-war"><Icon name="unit-spearman" size={13} className="ui-mark" /> {join}</p>}
    {/* A blocked action's reason is stated once for its empire row, not under each button. */}
    {!action.blocked_reason && !queued && <span>{spends.length || deal !== 0 || dealGpt !== 0 || short || (allianceOffer && (action.cost > 0 || (action.upkeep ?? 0) > 0)) ? '' : 'Free · '}{action.effective_turn === view.turn ? 'Takes effect this turn'
      : action.order.type === 'ProposeTreaty' ? `If they accept, it can start on turn ${action.effective_turn}.` : `Takes effect turn ${action.effective_turn}`}</span>}
    {lines.length > 0 && <Terms items={lines} className="diplomacy-action-lines" />}
  </div>;
}

/**
 * The leader screen's actions (Civ 6's leader screen): Make a deal opens the deal table, Give Gold
 * opens in place, ending a treaty follows, and Declare War comes last, below a rule.
 */
function LeaderActions({ actions, view, forecastView, orders, team }: { actions: DiplomaticAction[]; view: PlayerView; forecastView: PlayerView; orders: Order[]; team: TeamId }) {
  // Tag gift drawer openness by team + turn so changing team or turn closes it without a stale-frame flash.
  const [giftOpenFor, setGiftOpenFor] = useState<{ team: TeamId; turn: number } | null>(null);
  const giving = giftOpenFor !== null && giftOpenFor.team === team && giftOpenFor.turn === view.turn;
  const rows = useTradeRows(view, orders);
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
    {agree.length > 0 && <section className="leader-agree" aria-label={`What ${withThe(name)} would agree to now`} data-testid="leader-agree">
      <h4 className="diplomacy-section">What {withThe(name)} would agree to now</h4>
      <ul className="leader-agree-list">
        {agree.map(([k, row]) => <li key={k} style={{ display: 'contents' }}>
          <span className="leader-agree-kind"><TreatyEmblem kind={k} size={16} />{treatyLabel(k)}</span>
          <TradeCell row={row} kind={k} empire={name} onOpenDeal={(_t, k2, gold) => openDeal(k2, gold)} />
        </li>)}
      </ul>
    </section>}
    <div className="leader-actions">
      <button type="button" className="btn primary leader-deal" data-testid="make-deal" disabled={!kind || view.finished} onClick={() => openDeal(kind, null)}>Make a deal</button>
      {!kind && !view.finished && <p className="muted" data-testid="make-deal-why">No agreement can be offered to {withThe(name)} right now.</p>}
      {gift && <button type="button" className="btn" aria-expanded={giving} data-testid="give-gold-open" onClick={() => setGiftOpenFor(giving ? null : { team, turn: view.turn })}>Give Gold</button>}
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

/** Unavailable actions keep their reason beside the control. A blocked Declare War never comes here: it stays in
 *  LeaderActions and its war takeover gives the reason, whatever the refusal's words (#2131). */
function Unavailable({ actions, view, team }: { actions: DiplomaticAction[]; view: PlayerView; team: TeamId }) {
  const byReason = new Map<string, string[]>();
  // An offer that waits on another open offer says whose answer it waits for, and by when.
  const reasonOf = (a: DiplomaticAction) => a.blocked_reason === OUTSTANDING ? pendingOfferReason(view, team) ?? a.blocked_reason : a.blocked_reason!;
  for (const a of actions) byReason.set(reasonOf(a), [...(byReason.get(reasonOf(a)) ?? []), a.order.type === 'ProposeTreaty' ? treatyLabel(a.order.kind) : actionLabel(a, view)]);
  return <>
    {[...byReason].map(([reason, labels]) => <p className="muted diplomacy-unavailable" key={reason}>Not now: {labels.join(', ')}. <Amounts text={reason} /></p>)}
  </>;
}

/** The plain-language meaning under an offer's headline. */
function offerMeaning(p: PeaceProposal): ReactNode {
  return p.kind === 'Alliance' ? ALLIANCE_SHARES : treatyDefinition(p.kind ?? 'Peace')!;
}

/** Join or Decline on a call card; `demoted` is the unchosen choice on an answered card, `plain` a Join whose war another plan already brings. */
function CallResponse({ call, action, view, demoted = false, plain = false, hotkey }: { call: WarCall; action: DiplomaticAction; view: PlayerView; demoted?: boolean; plain?: boolean; hotkey?: string }) {
  const joining = action.order.type === 'RespondToProposal' && action.order.accept;
  const touch = useCoarsePointer();
  const label = `${joining ? `Join the war on ${withThe(empireTitle(view, call.target))}` : 'Decline'}${demoted ? ' instead' : ''}`;
  return <button className={`btn${joining && !demoted && !plain ? ' primary' : ''}${demoted ? ' quiet' : ''}`}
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
  const endingMate = plannedByTeammate(forecastView, ending);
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
  const waiver = upkeepWaiver(view, proposalCounterparty(view, p, view.team));
  const firstTerms = kind === 'Alliance' ? [...goldTerm(p, view), ...(accept ? warLines(accept, view) : []), ...allianceCosts(accept, view).filter((line) => line.tone !== 'note')] : offerForecast(p, view, accept);
  const moreTerms = kind === 'Alliance' ? offerForecast(p, view, accept).filter((line) => line.tone === 'gain' && !firstTerms.some((first) => first.text === line.text)) : [];
  const benefits = moreTerms.filter((line) => line.tone === 'gain');
  // An ended offer has no terms left to weigh.
  const termBlock = !ending && <div className="offer-for-you"><span className="offer-for-you-label">For you</span><Terms items={firstTerms} /></div>;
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
    {scope && !ending && <p className="offer-scope">{[`Ends your war with ${withThe(empireTitle(view, proposalCounterparty(view, p, view.team)))}.`, scope.reason].filter(Boolean).join(' ')}</p>}
    {scope && !ending && !queuedAccept && !queuedDecline && <button className="link" onClick={() => useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id: p.id } })}>Open peace talks</button>}
    {kind === 'Alliance' && termBlock}
    {/* The immediate costs lead, then Accept and Decline stay visible at 1000x600.
        The longer payment rule and other details stay folded below. */}
    {/* An answered offer shows a ready line; the other choice steps back. */}
    {ending && !queuedAccept && !queuedDecline ? <>
      <div className="offer-answered">
        <span className="offer-status offer-answer" role="status"><Icon name="ui-check" size={12} className="ui-mark" /> {endingText(ending, empireTitle(view, proposalCounterparty(view, p, view.team)), endingMate)}</span>
      </div>
      <p className="muted offer-undo-note">Nothing to answer: the offer ends when the turn ends.{!endingMate && ' To answer it instead, undo that order first.'}</p>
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
      <span className="offer-deadline">Answer by turn {p.respond_by}</span>
    </div>}
    {scope && accept && !ending && !queuedDecline && <p className="offer-agree" data-testid="offer-agree">Both teams must agree.</p>}
    {accept?.blocked_reason && !queuedDecline && !ending && <p className="muted">Can’t accept now: {accept.blocked_reason}</p>}
    {kind !== 'Alliance' && termBlock}
    {!ending && benefits.length > 0 && <div className="offer-for-you offer-benefits"><Terms items={benefits} /></div>}
    {leader && members.length === 1 && <p className="offer-quote">“{FACTION_INFO[leader.faction].motto}”</p>}
    <details className="rules-details"><summary>How this offer works</summary>
      {/* A Trade's and Open Borders' own lines above already say all of it. */}
      {(kind === 'Peace' || kind === 'Alliance') && <p className="offer-meaning">{offerMeaning(p)}</p>}
      {kind === 'Trade'
        ? <>
          <p>If you accept, the trade terms take effect in turn {start}. If either side cannot cover the terms then, the offer ends and nothing is signed.</p>
        </>
        : kind === 'OpenBorders'
        ? <>
          <p>If you accept, the borders open in turn {start}.{p.gold ? ' The Gold moves then. If the payer cannot pay, the offer ends.' : ''}</p>
        </>
        : kind === 'Alliance'
        ? <>
          <p>The Alliance starts in turn {start}.{isNoGoldPlayer(view) ? '' : ` You pay 1 Gold a turn for each of your own cities${waiver ? ` (${waiver})` : ''}.`} Declining is free.</p>
          <p>{isNoGoldPlayer(view)
            ? <>Protected for {terms.protectedTurns} turns after signing (leaving is unavailable until then); declaring war on an ally is always a betrayal. A betrayed team won’t ally with its betrayer for {terms.betrayalTurns} turns.</>
            : <>Leaving within {terms.protectedTurns} turns of signing costs <Amount n={terms.breachCost} unit="Gold" /> and is a betrayal; so is declaring war on an ally at any time. A betrayed team won’t ally with its betrayer for {terms.betrayalTurns} turns.</>}</p>
        </>
        : <>
          <p>If you accept now, Peace starts in turn {start}. This turn’s attacks still resolve.{p.gold ? ' The Gold moves when Peace is made. If the payer cannot pay then, the offer ends.' : isNoGoldPlayer(view) ? '' : ' Peace costs no Gold.'}</p>
          <p>Borders close. Units left inside may stay, but can’t attack, heal or fortify there. Each move must bring them closer to an exit.</p>
        </>}
      <p>{RESOLUTION_RULE}</p>
      <p className="muted">{TEAMMATE_RULE}</p>
    </details>
  </article>;
}

/**
 * An ally's call to arms, as one decision: who calls, against whom, and what each answer does.
 * Join is the one primary button, unless another plan already brings that war; Decline sits beside it and keeps the
 * Alliance.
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
  const ally = withThe(empireTitle(view, call.ally)), target = withThe(empireTitle(view, call.target));
  const { ended, line } = callOutlook(call, view, forecastView, queuedDecline);
  return <article className="diplomacy-item offer-card call-card" style={{ ['--empire' as string]: playerInk(leader?.id) }} aria-labelledby={`offer-${call.id}`}>
    <div className="offer-top">
      {leader ? <PortraitFrame faction={leader.faction} crest={false} className="offer-portrait"><span className="offer-emblem"><Icon name="unit-spearman" size={30} /></span></PortraitFrame>
        : <Icon name="unit-spearman" size={44} />}
      <div className="offer-top-text">
        <h4 className="offer-headline" id={`offer-${call.id}`}>
          <EmpireMark view={view} team={call.ally} size={26} />
          <span>{callHeadline(call, view)}</span>
        </h4>
        <EmpireWhere view={view} team={call.ally} />
      </div>
    </div>
    {ended && <p className="offer-meaning" role="status">{line}</p>}
    {queuedJoin || queuedDecline ? <>
      <div className="offer-answered">
        <QueuedDiplomacyLine name={queuedCallText(queuedJoin, call, view)} testId="diplomacy-queued" focus={justAnswered} lapses={queuedJoin && ended}
          onCancel={() => useGame.getState().editOrders((o) => o.filter((x) => !sameDiplomaticAction(x, (queuedJoin ? join : decline)!.order)))}>
          {queuedJoin && ended ? 'won’t happen.' : queuedJoin ? 'you join when you end the turn.' : 'you decline when you end the turn.'}
        </QueuedDiplomacyLine>
        {queuedJoin ? decline && <CallResponse call={call} action={decline} view={forecastView} demoted />
          : !ended && join && !join.blocked_reason && <CallResponse call={call} action={join} view={forecastView} demoted />}
      </div>
    </> : <div className="offer-actions">
      {!ended && join && <CallResponse call={call} action={join} view={forecastView} plain={!!line} hotkey={current && !join.blocked_reason ? 'A' : undefined} />}
      {decline && <CallResponse call={call} action={decline} view={forecastView} hotkey={current ? 'D' : undefined} />}
      {!ended && <span className="offer-deadline">Answer by turn {call.respond_by}</span>}
    </div>}
    {!ended && <>
      {line && <p className="offer-meaning">{line}</p>}
      {join?.blocked_reason && !queuedDecline && <p className="muted">Can’t join now: {join.blocked_reason}</p>}
      <p className="offer-meaning">{upperFirst(ally)} declared this war.{!queuedJoin && !queuedDecline && ' If you don’t answer, you decline.'}</p>
      <div className="offer-for-you"><span className="offer-for-you-label">For you</span>
        <Terms items={callLines(call, view, forecastView)} />
      </div>
    </>}
    <details className="rules-details"><summary>How this call works</summary>
      <p>An ally that is attacked is defended by its allies at once. A war an ally starts is a call to arms: join it or decline, and the Alliance stands either way. If you join, you are at War with {target} when the turn ends, and any allies of {target} then join against you.</p>
      <p>The call stays open for turn {call.created_turn}{call.respond_by > call.created_turn ? ` and turn ${call.respond_by}` : ''}. It ends early if the war ends or the Alliance does.</p>
      <p>{RESOLUTION_RULE}</p>
      <p className="muted">{TEAMMATE_RULE}</p>
    </details>
  </article>;
}

/** An offer we made, or a Peace we have agreed to, waiting on the others. */
function SentOffer({ p, view, forecastView, orders }: { p: PeaceProposal; view: PlayerView; forecastView: PlayerView; orders: Order[] }) {
  const ours = p.from === view.team;
  const other = proposalCounterparty(view, p, view.team);
  const terms = p.kind === 'Alliance' ? view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.to === other && a.order.kind === 'Alliance') : undefined;
  const lead = empireMembers(view, ours ? p.to : other)[0];
  const waiting = (p.needs ?? []).filter((t) => t !== view.team);
  const scope = isPeace(p) ? peaceScope(view, p) : null;
  const gold = ours ? sentOfferGold(p) : null;
  const sentTerms = p.kind === 'Alliance' ? [...(terms ? warLines(terms, view) : []), ...allianceCosts(terms, view, other)] : [];
  return <article className="diplomacy-item sent-offer">
    <div className="sent-top">
      {lead && <PortraitRoundel faction={lead.faction} size={44} />}
      <div className="sent-top-text">
        <strong className="empire-line"><EmpireMark view={view} team={ours ? p.to : other} size={22} />{scope ? `${ours ? 'Offered' : 'Agreed to'} ${scope.title}` : ours ? `${offerLabel(p)} offered to ${withThe(empireTitle(view, p.to))}` : `You agreed to ${offerLabel(p)} with ${withThe(empireTitle(view, other))}`}</strong>
        {scope && <p className="offer-scope">{[scope.reason, 'Both teams must agree.'].filter(Boolean).join(' ')}</p>}
        <p>{ours ? `Awaiting their answer by turn ${p.respond_by}.` : `Waiting for the others by turn ${p.respond_by}.`}{waiting.length > 1 || (!ours && waiting.length) ? ` Still to agree: ${names(view, waiting)}.` : ''}{gold && ` ${gold}`}</p>
      </div>
      <TreatyEmblem kind={p.kind ?? 'Peace'} size={36} />
    </div>
    {sentTerms.length > 0 && <Terms items={sentTerms} />}
    <div className="diplomacy-actions-row">
      {view.diplomacy.actions.filter((a) => 'proposal' in a.order && a.order.proposal === p.id).map((a, i) => <Action key={i} action={a} view={forecastView} orders={orders} compact />)}
    </div>
  </article>;
}

export type DiplomacyTab = 'inbox' | 'trade' | 'relations';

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
  // Derive inbox reset synchronously when opening for a specific empire so QuickTradeView never flashes/fetches on a stale 'trade' tab.
  const [tabState, setTabState] = useState<{ tab: DiplomacyTab; open: boolean; selected: TeamId | null }>({
    tab: 'inbox', open, selected,
  });
  let tab: DiplomacyTab = tabState.tab;
  if (tabState.open !== open || tabState.selected !== selected) {
    tab = open && selected !== null ? 'inbox' : tabState.tab;
    setTabState({ tab, open, selected });
  }
  const setTab = (next: DiplomacyTab) => setTabState({ tab: next, open, selected });
  const visible = open && !!view;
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
    if (visible && selected !== null && !awaitingReply) scrollToTopWithin(openRowRef.current ?? relationRef.current);
  }, [visible, selected, awaitingReply]);
  if (!visible || !view) return null;
  const close = () => useGame.getState().set({ diplomacyOpen: false });
  const d = view.diplomacy;
  // An empire not met yet is hidden, as in the rivals table: one line counts them.
  const living = view.standings.filter((s) => s.team !== view.team && isTeamAlive(view, s.team));
  const teams = living.filter((s) => !hiddenEmpire(view, s.team, orders, errors));
  const unmetCount = living.length - teams.length;
  const team = selected !== null && teams.some((s) => s.team === selected) ? selected : teams[0]?.team;
  const selectedStanding = team === undefined ? undefined : teams.find((s) => s.team === team);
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
  // A plan of yours can already end a call or an offer: it keeps its card, but it is no longer a decision.
  const endingOf = (p: PeaceProposal) => offerEnding(view, forecastView.diplomacy.queued, p);
  const callEnded = (c: WarCall) => !!joinLapse(forecastView, c);
  const openCalls = calls.filter((c) => !callEnded(c)), endedCalls = calls.filter(callEnded);
  const openOffers = incoming.filter((p) => !endingOf(p)), endedOffers = incoming.filter(endingOf);
  const callCard = (c: WarCall) => <CallCard key={`call-${c.id}`} call={c} view={view} forecastView={forecastView} orders={orders} current={c.id === currentOffer} />;
  const offerCard = (p: PeaceProposal) => <OfferCard key={p.id} p={p} view={view} forecastView={forecastView} orders={orders} current={p.id === currentOffer} ending={endingOf(p)} />;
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
        .filter((el) => {
          if (el.closest('[hidden], [inert]')) return false;
          // Inside a closed section only its own summary shows, and only when no section around that one is closed.
          const shut = el.closest('details:not([open])');
          return !shut || (el.tagName === 'SUMMARY' && el.parentElement === shut && !shut.parentElement?.closest('details:not([open])'));
        });
      const first = stops[0], last = stops.at(-1);
      if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last?.focus(); }
      else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first?.focus(); }
    }}>
    <header className="diplo-head">
      <div className="diplo-head-title">
        <h2>Diplomacy</h2>
      </div>
      <div className="diplomacy-tabs" role="tablist" aria-label={`Team diplomacy, turn ${endTurn(view)}`}>
        <button role="tab" aria-selected={activeTab === 'inbox'} onClick={() => setTab('inbox')}>Empires</button>
        {showTrade && <button role="tab" aria-selected={activeTab === 'trade'} onClick={() => setTab('trade')}>Quick deals</button>}
        <button role="tab" aria-selected={activeTab === 'relations'} onClick={() => setTab('relations')}>Relations</button>
      </div>
      <button ref={closeButton} className="btn quiet diplo-close" aria-label="Close diplomacy" onClick={close}>Close <Kbd>Esc</Kbd></button>
    </header>
    <div className="report-body diplo-body">
      {activeTab === 'relations' ? <div className="diplo-relations-wrap"><RelationsView view={view} /></div> : activeTab === 'trade' ? <div className="diplo-trade-wrap"><QuickTradeView view={view} orders={orders} unmetCount={unmetCount} onOpenDeal={openDeal} /></div> : d.legacy ? <div className="diplo-legacy"><p>This save uses the original permanent-war rules.</p></div> : <div className="diplo-grid">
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
                {recentOfferOutcomes(view, reportHistory, seat, s.team).map((o) => <p className={`offer-outcome ${o.kind}`} data-testid="offer-outcome" key={`${o.turn}-${o.text}`}>{o.text}{o.why && <><br />{o.why}</>}</p>)}
                {/* Public record: an empire that broke an alliance, and how long its victim refuses it. */}
                {betrayalsBy(view, s.team).filter((b) => isTeamAlive(view, b.against)).map((b) => <p className="betrayal-line" key={`${b.against}-${b.turn}`}>
                  Broke an Alliance on turn {b.turn}: {b.against === view.team ? 'your team' : withThe(empireTitle(view, b.against))} won't ally until turn {b.until}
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
          {openOffers.length > 0 || openCalls.length > 0
            ? <section className="diplo-inbox-section" aria-label="Needs your decision">
                <h4 className="diplomacy-section">Needs your decision</h4>
                {openCalls.map(callCard)}
                {openOffers.map(offerCard)}
              </section>
            : <div className="diplo-inbox-empty"><h4 className="diplomacy-section">Needs your decision</h4><p className="muted">No offers waiting.</p></div>}
          {(endedCalls.length > 0 || endedOffers.length > 0) && <section className="diplo-inbox-section" aria-label="No reply needed">
            <h4 className="diplomacy-section">No reply needed</h4>
            {endedCalls.map(callCard)}
            {endedOffers.map(offerCard)}
          </section>}
          {outgoing.map((p) => <SentOffer key={p.id} p={p} view={view} forecastView={forecastView} orders={orders} />)}
          {d.superseded.map((s, i) => <article className="diplomacy-item" key={`superseded-${i}`}>
            <strong>{possessiveName(name(s.player))} order was dropped</strong>
            <p><Amounts text={describeOrder(s.order, { ...view, turn: s.reported_turn - 1 })} /></p>
            <p>{name(s.winner)} had the lower-numbered seat: <Amounts text={describeOrder(s.winner_order, { ...view, turn: s.reported_turn - 1 })} />.</p>
          </article>)}
          {queued.map((s, i) => <p key={`queued-${i}`}>Teammate queued: {name(s.player)} · <OrderText order={s.order} view={forecastView} text={describeOrder(s.order, forecastView)} /></p>)}
          {team !== undefined && relation && selectedStanding ? <section className="empire-detail" id="empire-detail" style={{ ['--empire' as string]: playerColor(selectedLeader?.id) }} aria-label={`${empireTitle(view, team)} diplomacy`}>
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
              {unmet && <p className="diplomacy-blocked-reason">{notMetText(unmet.blocked_reason!, withThe(empireTitle(view, team)))}</p>}
            </div>
            <div className="diplo-actions-ledger">
              {/* An offer of theirs that your queued war or exit ends isn't what a new one waits for. */}
              <Unavailable actions={teamActions.filter((a) => a.blocked_reason && !blockedByContact(a) && a.order.type === 'ProposeTreaty'
                && !(a.blocked_reason === OUTSTANDING && endedOffers.some((p) => proposalCounterparty(view, p, view.team) === team)))} view={view} team={team} />
              <LeaderActions key={team} team={team} actions={teamActions.filter((a) => !a.blocked_reason || a.order.type === 'DeclareWar')} view={view} forecastView={forecastView} orders={orders} />
              <Unavailable actions={teamActions.filter((a) => a.blocked_reason && !blockedByContact(a) && a.order.type !== 'ProposeTreaty' && a.order.type !== 'DeclareWar')} view={view} team={team} />
            </div>
          </section> : teams.length === 0 && <div className="diplo-empty-stage">
            <div className="diplo-empty-card">
              <span className="diplo-empty-emblem" aria-hidden="true">
                <TreatyEmblem kind="Peace" size={44} />
              </span>
              <h3 className="diplo-empty-title">No empires met yet</h3>
              <StarDivider className="diplo-empty-divider" />
              <p className="muted">Explore the map to meet other empires.</p>
            </div>
          </div>}
          {(d.replies ?? []).length > 0 && <details className="diplomatic-replies" onToggle={showFirstReply}><summary>Recent diplomatic replies</summary>
            {[...(d.replies ?? [])].reverse().slice(0, 8).map((r) => <DiplomaticReply key={`${r.proposal.id}-${r.effective_turn}`} view={view} reply={r} />)}
          </details>}
          {errs.map((e, i) => <p className="order-error" key={i}>{e}</p>)}
        </div>
      </div>}
    </div>
  </dialog>;
}

/** The replies open at the foot of a scrolling stage, often below its fold: bring the newest into view. A score opened inside a reply bubbles here too, and stays put. */
function showFirstReply(e: SyntheticEvent<HTMLDetailsElement>) {
  if (e.target === e.currentTarget && e.currentTarget.open) e.currentTarget.querySelector('article')?.scrollIntoView({ block: 'nearest' });
}

/** One reply: the answer, why in one line, and the AI's score behind How they decided */
function DiplomaticReply({ view, reply }: { view: PlayerView; reply: NonNullable<PlayerView['diplomacy']['replies']>[number] }) {
  const { proposal: p, accepted } = reply;
  const reason = replyReason(reply), score = replyScore(reply);
  return <article className="diplomacy-item">
    <strong><Icon name={accepted ? 'ui-check' : 'ui-cross'} size={12} className={`ui-mark ${accepted ? 'pos' : 'neg'}`} /> {upperFirst(withThe(teamName(view, p.to)))} {accepted ? 'accepted' : 'declined'} {p.from === view.team ? 'your' : possessiveName(withThe(teamName(view, p.from)))} {treatyName(p)} offer · turn {reply.effective_turn}</strong>
    {reason && <p>{reason}</p>}
    {score && <details><summary aria-label={`How they decided: ${teamName(view, p.to)}, turn ${reply.effective_turn}`}>How they decided</summary>
      <BreakdownTable b={score.table} signedLabels={score.table.parts.map(([label]) => label)} />
      {score.note && <p className="muted">{score.note}</p>}
    </details>}
  </article>;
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
