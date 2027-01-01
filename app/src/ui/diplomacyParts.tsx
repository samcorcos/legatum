// What the Diplomacy window (DiplomacyPanel.tsx) and the Empire view's Diplomacy section (map/EmpireDiplomacy.tsx) both show:
// offers to answer, what stands between you and an empire, and what you can do with it.
import { useId, useState, type ReactNode, type SyntheticEvent } from 'react';
import { useGame } from '../store';
import { acceptedOrders, describeOrder, heldOrder, orderTitle, refusalLine, refusalOf } from '../orders';
import { betrayalsBy, blockedByContact, counterTo, endsCall, endsOffers, incomingCalls, incomingOffers, isOffer, joinLapse, notMetText, offerEnding, offerLabel, otherTeam, proposalCounterparty, queueDiplomacy, relationWith, teamName, treatyLabel, withLocalDiplomacy, withoutOrdersTo, sameDiplomaticAction, willJoin } from '../diplomacy';
import { activeFoodLines, activeTradeLines, canGiftTo, clampDealGold, clampDealGpt, dealsOn, goldToOffer, freeGpt, fundedExit, giftRecipient, GPT_DEAL_TURNS, sentOfferGold, withDealTerms } from '../deals';
import { tradeRoadLines } from '../undelivered';
import type { DiplomaticAction, Order, OrderError, PeaceProposal, PlayerView, TeamId, TreatyKind, WarCall } from '../types';
import './DiplomacyPanel.css';
import { replyReason, replyScore } from '../diplomaticReplies';
import { actionLabel, actionLines, allianceCosts, fitsRelation, isPeace, joinWarLine, names, relationText, RESOLUTION_RULE, TEAMMATE_RULE, treatyName, warLines, type ForYou } from '../diplomacyTerms';
import { CostChip, GainChip, diplomacySpends } from './CostChip';
import { pendingDecisions } from '../turnFlow';
import { Tip } from './Tip';
import { BreakdownTable, Icon } from './bits';
import { empireMembers, empireOfPlayer, empireTitle, isTeamAlive, UNKNOWN_EMPIRE } from '../empires';
import { EmpireMark } from './EmpireIdentity';
import { treatyDefinition } from '../treaties';
import { YIELD_COLORS } from '../theme';
import { PortraitRoundel } from './premium';
import { RingMedallion, TreatyEmblem } from './ringMedallion';
import { Amounts } from './Amounts';
import { OrderText } from './OrderText';
import { GIFT_RIVAL_RULE, GiftControl, giftRefused } from './GiveGold';
import { AnswerRow } from './AnswerRow';
import { cancelWar } from '../cancelWar';
import { QueuedDiplomacyLine, useJustQueued } from './QueuedDiplomacyLine';
import { publicRelationsModel } from '../relations';
import { peaceScope } from '../peaceScope';
import { withThe } from '../resources';
import { pluralName, possessiveName, upperFirst } from '../plural';
import { hiddenEmpire, OUTSTANDING, pendingOfferReason, recentOfferOutcomes, replacesText } from '../offerStatus';
import { actHeadline, demandName, imposable, ourAct, queuedOffer, warFront, wearinessParts } from '../limitedWars';
import { firstDealKind, TRADE_TREATIES } from '../quickTrade';
import { TradeCell, useTradeRows } from './QuickTradeView';
import { PaymentRows } from './PeacePayments';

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
export function Action({ action, view, orders, compact = false, gold = 0, goldPerTurn = 0 }: { action: DiplomaticAction; view: PlayerView; orders: Order[]; compact?: boolean; gold?: number; goldPerTurn?: number }) {
  const errors = useGame((s) => s.errors[s.seat]), held = heldOrder(orders, errors, (o) => sameDiplomaticAction(o, action.order));
  const queuedOrder = held?.order, queued = !!held, refused = held?.refused;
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
  const rest = withoutOrdersTo(view, acceptedOrders(orders, errors), otherTeam(view, action.order));
  const short = (deal > 0 && deal > goldToOffer(view, rest)) || (dealGpt > 0 && dealGpt > freeGpt(view, rest));
  // Alliance costs are itemised beneath the button, once.
  const allianceOffer = action.order.type === 'ProposeTreaty' && action.order.kind === 'Alliance';
  const spends = queued || action.blocked_reason || short ? []
    : [...(allianceOffer ? [] : diplomacySpends(action, view, rest)), ...(deal > 0 ? [{ unit: 'Gold' as const, amount: deal }] : [])];
  const queuedTerms = queuedOrder?.type === 'ProposeTreaty' ? sentOfferGold(queuedOrder) : null;
  // "You ask": the Gold we would get shows as a green chip, as "You pay" shows its red one.
  const asks = !queued && !action.blocked_reason && deal < 0 ? -deal : 0;
  const gptChip = !queued && !action.blocked_reason && !short ? dealGpt : 0;
  const describedBy = [spends.length ? chipId : null, gptChip !== 0 ? gptChipId : null].filter(Boolean).join(' ') || undefined;
  const cancel = () => (action.order.type === 'DeclareWar' ? cancelWar(action.order.against) : useGame.getState().editOrders((orders) => orders.filter((o) => !sameDiplomaticAction(o, action.order))));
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
  const queuedLine = queued && <QueuedDiplomacyLine name={offerKind ? `${treatyLabel(offerKind)} offer` : label} onCancel={cancel} testId="diplomacy-queued" focus={justQueued} refused={refused} offer={offer}>
    <Amounts text={`${offer ? 'sent' : 'happens'} when you end the turn.${queuedTerms ? ` ${queuedTerms}` : ''}`} />
  </QueuedDiplomacyLine>;
  if (compact) return queuedLine || button;
  const lines = action.blocked_reason || refused ? [] : actionLines(action, view);
  const lostJoins = !queued && !action.blocked_reason && !view.finished && endsOffers(action.order)
    ? incomingCalls(view).filter((c) => endsCall(view, action.order, c) && willJoin(view, c)) : [];
  const replaces = !queued && !action.blocked_reason && !view.finished ? replacesText(view, orders, action.order) : null;
  const join = !action.blocked_reason && !refused && action.order.type === 'ProposeTreaty' && action.order.kind === 'Alliance' ? joinWarLine(action, view) : null;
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
function LeaderActions({ actions, view, forecastView, orders, team, waiting, panel }: { actions: DiplomaticAction[]; view: PlayerView; forecastView: PlayerView; orders: Order[]; team: TeamId; /** An offer waits for an answer: that is the filled button. */ waiting: boolean; /** In the Empire view's panel. */ panel?: boolean }) {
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
  // Terms that take cities or can't be refused are not something they would agree to: they get their own line.
  const errors = useGame((s) => s.errors[s.seat]), heldTerms = heldOrder(orders, errors, (o) => o.type === 'ProposeSettlement' && o.to === team), terms = heldTerms?.order;
  const act = terms?.type === 'ProposeSettlement' ? ourAct(view, terms) : 'offer';
  const agree = TRADE_TREATIES.filter((k) => (k !== 'OpenBorders' || dealsOn(view)) && !(k === 'Peace' && act !== 'offer'))
    .flatMap((k) => { const row = rows.get(k)?.find((r) => r.team === team);
      // A treaty that can't be offered now is left out: the "Not now" line above says why.
      // So is a refused counter-offer, which the inbox has.
      const counter = row?.queuedOrder && refusalOf(orders, errors, row.queuedOrder) && answersOffer(view, row.queuedOrder, orders);
      return row && row.status !== 'unavailable' && !counter ? [[k, row] as const] : []; });
  // In the panel a human player's two "ask them" boxes are one line, and the deal is no first choice where every answer is no.
  const people = panel && agree.some(([, r]) => r.status === 'human'), shown = people ? agree.filter(([, r]) => r.status !== 'human') : agree;
  const quiet = waiting || (!!panel && agree.length > 0 && agree.every(([, r]) => r.status === 'refused'));
  return <>
    {terms?.type === 'ProposeSettlement' && act !== 'offer' && !(heldTerms?.refused && answersOffer(view, terms, orders)) && <QueuedDiplomacyLine name={queuedOffer(view, terms).name} testId="settlement-queued"
      refused={heldTerms?.refused} offer={isOffer(terms)} onCancel={() => useGame.getState().editOrders((os) => os.filter((o) => !sameDiplomaticAction(o, terms)))}>{queuedOffer(view, terms).when}</QueuedDiplomacyLine>}
    {people && <p data-testid="human-rival">{upperFirst(withThe(name))} {pluralName(name) ? 'are' : 'is'} {name.includes(' & ') ? 'human players' : 'a human player'}. Make a deal to ask.</p>}
    {shown.length > 0 && <section className="leader-agree" aria-label={people ? 'Your offer' : `What ${withThe(name)} would agree to now`} data-testid="leader-agree">
      {!people && <h4 className="diplomacy-section">What {withThe(name)} would agree to now</h4>}
      <ul className="leader-agree-list">
        {shown.map(([k, row]) => <li key={k} style={{ display: 'contents' }}>
          <span className="leader-agree-kind"><TreatyEmblem kind={k} size={16} />{treatyLabel(k)}</span>
          <TradeCell row={row} kind={k} empire={name} onOpenDeal={(_t, k2, gold) => openDeal(k2, gold)} />
        </li>)}
      </ul>
    </section>}
    <div className="leader-actions">
      <button type="button" className={`btn${quiet ? '' : ' primary'} leader-deal`} data-testid="make-deal" disabled={!kind || view.finished} onClick={() => openDeal(kind, null)}>Make a deal</button>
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
  const to = giftRecipient(view, team), errors = useGame((s) => s.errors[s.seat]), refused = to !== null && giftRefused(orders, errors, to);
  if (to === null || !canGiftTo(view, team) || view.finished) return null;
  return <div className="deal-gift" data-testid="rival-gift">
    <h5 className="deal-gift-title">Give Gold</h5>
    <GiftControl key={to} view={view} to={to} orders={orders} />
    {!refused && <p className="muted">{GIFT_RIVAL_RULE}</p>}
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
        <strong className="empire-line"><EmpireMark view={view} team={ours ? p.to : other} size={22} />{scope ? (ours && actHeadline(view, p)) || `${ours ? 'Offered' : 'Agreed to'} ${scope.title}` : ours ? `${offerLabel(p)} offered to ${withThe(empireTitle(view, p.to))}` : `You agreed to ${offerLabel(p)} with ${withThe(empireTitle(view, other))}`}</strong>
        {scope && <p className="offer-scope">{[scope.reason, 'Both teams must agree.'].filter(Boolean).join(' ')}</p>}
        <p>{ours ? `Answer due by turn ${p.respond_by}.` : `Waiting for the others by turn ${p.respond_by}.`}{waiting.length > 1 || (!ours && waiting.length) ? ` Still to agree: ${names(view, waiting)}.` : ''}{gold && ` ${gold}`}</p>
      </div>
      <TreatyEmblem kind={p.kind ?? 'Peace'} size={36} />
    </div>
    {sentTerms.length > 0 && <Terms items={sentTerms} />}
    <div className="diplomacy-actions-row">
      {view.diplomacy.actions.filter((a) => 'proposal' in a.order && a.order.proposal === p.id).map((a, i) => <Action key={i} action={a} view={forecastView} orders={orders} compact />)}
    </div>
  </article>;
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
    <strong><Icon name={accepted ? 'ui-check' : 'ui-cross'} size={12} className={`ui-mark ${accepted ? 'pos' : 'neg'}`} /> {upperFirst(withThe(teamName(view, p.to)))} {accepted ? 'accepted' : 'declined'} {demandName(view, p) ?? `${p.from === view.team ? 'your' : possessiveName(withThe(teamName(view, p.from)))} ${treatyName(p)} offer`} · turn {reply.effective_turn}</strong>
    {reason && <p>{reason}</p>}
    {score && <details><summary aria-label={`How they decided: ${teamName(view, p.to)}, turn ${reply.effective_turn}`}>How they decided</summary>
      <BreakdownTable b={score.table} signedLabels={score.table.parts.map(([label]) => label)} />
      {score.note && <p className="muted">{score.note}</p>}
    </details>}
  </article>;
}

export function RelationsView({ view, watching = false }: { view: PlayerView; watching?: boolean }) {
  const model = publicRelationsModel(view, watching);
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
    <p className="muted relations-note">{view.ai_alliances && 'In this game the AI empires started allied in pairs. '}Wars and Alliances are public.{!watching && ' Unknown empires are hidden until you meet them.'}{model.empires.length > 4 && <span className="relations-wide">{' Scroll sideways to see every empire.'}</span>}</p>
  </section>;
}

/** Whether the order answers an offer of theirs: the inbox has it beside that offer, with its reason and its Cancel. */
const answersOffer = (view: PlayerView, o: Order, orders: readonly Order[]) => incomingOffers(view).some((p) => counterTo(view, orders.map((order) => ({ order })), p) === o);

/** Whether the order's own row says why it is refused, so the list of refusals leaves it out: a reply, a counter-offer or a withdrawal beside
 *  the offer, and on the empire's page (`page`) the rest: in `Action`, in the line of the terms, or beside the agreement (`TradeCell`). */
function saidInPlace(view: PlayerView, o: Order, orders: readonly Order[], page: TeamId | null | undefined): boolean {
  const action = view.diplomacy.actions.find((a) => sameDiplomaticAction(a.order, o));
  if ('proposal' in o) return !!action;
  if (answersOffer(view, o, orders)) return true;
  if (otherTeam(view, o) !== page) return false;
  return o.type === 'ProposeSettlement' || (o.type === 'ProposeTreaty' ? TRADE_TREATIES.includes(o.kind) && (o.kind !== 'OpenBorders' || dealsOn(view))
    : o.type === 'DeclareWar' ? !!action : !!action && !action.blocked_reason);
}

/** The offers, calls to arms and sent offers of this turn, and which of them waits for the player's answer. */
export function diplomacyDesk(view: PlayerView, orders: Order[], errors: OrderError[], local: { humans: number[]; orders: Order[][]; errors: OrderError[][] }, /** The empire whose page this is. */ page?: TeamId | null) {
  const forecastView = withLocalDiplomacy(view, local.humans, local.orders, local.errors);
  const incoming = incomingOffers(view), calls = incomingCalls(view);
  const pending = pendingDecisions(view, orders, errors, local).flatMap((x) => x.kind === 'diplomacy' ? [x.id] : []);
  // A plan of yours can already end a call or an offer: it keeps its row, but it is no longer a decision.
  const endingOf = (p: PeaceProposal) => offerEnding(view, forecastView.diplomacy.queued, p);
  const callEnded = (c: WarCall) => !!joinLapse(forecastView, c);
  return {
    forecastView, pending,
    /** The first one still waiting: the screen's one filled button. */
    current: pending[0],
    open: [...calls.filter((c) => !callEnded(c)), ...incoming.filter((p) => !endingOf(p))],
    ended: [...calls.filter(callEnded), ...incoming.filter(endingOf)],
    sent: view.diplomacy.proposals.filter((p) => !incoming.includes(p)),
    teammates: forecastView.diplomacy.queued.filter((q) => q.player !== view.me),
    /** Why this turn's orders to other empires are refused. Away from that empire's own page, the order is named first. */
    errors: errors.flatMap(({ index, message }) => {
      const o = orders[index], team = o ? otherTeam(view, o) : null;
      return !o || team === null || saidInPlace(view, o, orders, page) ? [] : [{ team, order: o, name: orderTitle(o, view), text: `${team === page ? '' : `${orderTitle(o, view)}: `}${refusalLine(message)}` }];
    }),
  };
}
export type DiplomacyDesk = ReturnType<typeof diplomacyDesk>;

/** Those reasons, each with its Cancel. */
export const Refusals = ({ errors }: { errors: DiplomacyDesk['errors'] }) => <>{errors.map((e, i) => <p className="order-error" key={i}>
  <Amounts text={e.text} /> <button type="button" className="link" aria-label={`Cancel: ${e.name}`} onClick={() => useGame.getState().editOrders((os) => os.filter((o) => o !== e.order))}>Cancel</button></p>)}</>;

/** What waits for your answer, what you sent, and what your teammate does. */
export function DiplomacyInbox({ view, orders, desk, apart = false }: { view: PlayerView; orders: Order[]; desk: DiplomacyDesk; /** What you answered this turn stands below what still waits, under its own heading. */ apart?: boolean }) {
  const { forecastView, pending, current, ended, sent, teammates } = desk;
  const waits = ({ id }: { id: number }) => pending.includes(id), open = apart ? desk.open.filter(waits) : desk.open, answered = apart ? desk.open.filter((x) => !waits(x)) : [];
  const name = (p: number) => empireOfPlayer(view, p);
  // Every reply already queued: the rows stay, to change or cancel, but nothing is asked.
  const heading = open.some(waits) ? 'Needs your decision' : 'Your answer';
  const row = ({ id }: { id: number }) => <AnswerRow key={id} id={id} view={view} forecastView={forecastView} orders={orders} current={id === current} />;
  return <>
    {open.length > 0 && <section className="diplo-inbox-section" aria-label={heading}>
      <h4 className="diplomacy-section">{heading}</h4>
      {open.map(row)}
    </section>}
    {answered.length > 0 && <section className="diplo-inbox-section" aria-label="Your answer">
      <h4 className="diplomacy-section">Your answer</h4>
      {answered.map(row)}
    </section>}
    {ended.length > 0 && <section className="diplo-inbox-section" aria-label="No reply needed">
      <h4 className="diplomacy-section">No reply needed</h4>
      {ended.map(row)}
    </section>}
    {sent.map((p) => <SentOffer key={p.id} p={p} view={view} forecastView={forecastView} orders={orders} />)}
    {view.diplomacy.superseded.map((s, i) => <article className="diplomacy-item" key={`superseded-${i}`}>
      <strong>{possessiveName(name(s.player))} order was dropped</strong>
      <p><Amounts text={orderTitle(s.order, view)} /></p>
      <p>{name(s.winner)} had the lower-numbered seat: <Amounts text={`${describeOrder(s.winner_order, { ...view, turn: s.reported_turn - 1 })}.`} /></p>
    </article>)}
    {teammates.map((s, i) => <p key={`queued-${i}`}>Teammate queued: {name(s.player)} · <OrderText order={s.order} view={forecastView} text={describeOrder(s.order, forecastView)} /></p>)}
  </>;
}

/** What an empire did lately: answers to your offers, and betrayals others remember. */
export function EmpireNotes({ view, team }: { view: PlayerView; team: TeamId }) {
  const reportHistory = useGame((s) => s.reportHistory), seat = useGame((s) => s.seat);
  return <>
    {/* Our recent offers it turned down or let lapse, for a few turns after. */}
    {recentOfferOutcomes(view, reportHistory, seat, team).map((o) => <p className={`offer-outcome ${o.kind}`} data-testid="offer-outcome" key={`${o.turn}-${o.text}`}>{o.text}{o.why && <><br />{o.why}</>}</p>)}
    {/* Show who committed a betrayal and how long the other team (or third-party AI empires) remember. */}
    {betrayalsBy(view, team).map((b) => {
      const victim = b.against === view.team ? 'your team' : hiddenEmpire(view, b.against) ? UNKNOWN_EMPIRE : withThe(empireTitle(view, b.against));
      return <p className="betrayal-line" key={`${b.against}-${b.turn}`}>
        {isTeamAlive(view, b.against)
          ? `Betrayal on turn ${b.turn}: ${victim} won't ally until turn ${b.until}`
          : `Betrayed ${victim} on turn ${b.turn}. Other AI empires remember until turn ${b.until}.`}
      </p>;
    })}
  </>;
}

export function DiplomacyRules({ view }: { view: PlayerView }) {
  return <details className="diplomacy-rules"><summary>How diplomacy works</summary>
    <p><strong>Peace:</strong> {treatyDefinition('Peace')}</p>
    <p><strong>Alliance:</strong> {treatyDefinition('Alliance')}</p>
    <p><strong>War:</strong> {treatyDefinition('War')}</p>
    {dealsOn(view) && <p><strong>Open Borders:</strong> {treatyDefinition('OpenBorders')}</p>}
    {view.diplomacy.exploration && <p>Own-team exploration: {view.diplomacy.exploration.native_land} land tiles. Borrowed current sight: {view.diplomacy.exploration.borrowed_current} tiles.</p>}
    <p>{RESOLUTION_RULE}</p>
    <p className="muted">{TEAMMATE_RULE}</p>
  </details>;
}

/** What you can do with an empire now, blocked or not. `orders`: this turn's, refused ones included. One that holds its place keeps its own row, where it can be cancelled. */
const actionsWith = (view: PlayerView, team: TeamId, orders: readonly Order[] = [], errors: readonly OrderError[] = []): DiplomaticAction[] => {
  const relation = relationWith(view, team), live = acceptedOrders(orders, errors);
  return relation ? view.diplomacy.actions.filter((a) => otherTeam(view, a.order) === team && !('proposal' in a.order) && fitsRelation(a, relation, view)).map((a) => imposable(view, a))
    .map((a) => (orders.some((o) => sameDiplomaticAction(o, a.order)) ? a : fundedExit(view, live, a))) : [];
};

/** How things stand between you and an empire: the relation, the road, and what runs each turn. */
export function RelationLines({ view, team }: { view: PlayerView; team: TeamId }) {
  const relation = relationWith(view, team), front = warFront(view, team), unmet = actionsWith(view, team).find(blockedByContact);
  if (!relation) return null;
  return <>
    {/* A Peace or an Alliance row's own lines state its terms in one sentence; only a War keeps its definition (how a Peace ends it). */}
    {relation.state === 'War' && treatyDefinition(relation.state) && <p className="treaty-definition"><strong>{relation.state}:</strong> {treatyDefinition(relation.state)}</p>}
    {relationText(relation, view).map((line) => front && line.startsWith('War weariness') ? <Tip key={line} as="div" className="diplomacy-weariness" content={`Yours: ${wearinessParts(front.mine)}. It never ends a War.`}><Icon name="ui-alert" size={15} /><strong><Amounts text={line} /></strong></Tip> : <p key={line} className={line.startsWith('Protected until') ? 'diplomacy-protected' : undefined}><Amounts text={line} /></p>)}
    {!unmet && relation.state !== 'War' && tradeRoadLines(view, team).map((line) => <p key={line} data-testid="trade-road-missing">{line}</p>)}
    {activeFoodLines(view, team).map((line, i) => <p key={`food-${i}`} data-testid="active-food-deal"><Amounts text={line} /></p>)}
    {activeTradeLines(view, team).map(({ sending, text }, i) =>
      <p key={`gpt-${i}`} className={`diplomacy-gpt-deal ${sending ? 'cost' : 'gain'}`} data-testid="active-gpt-deal">
        <span className="for-you-mark" aria-hidden="true">{sending ? '−' : '+'}</span>{' '}<Amounts text={text} />
      </p>)}
    <PaymentRows view={view} team={team} />
    {/* An empire you haven't met: say so once; its Alliance offer shows disabled. */}
    {unmet && <p className="diplomacy-blocked-reason">{notMetText(unmet.blocked_reason!, withThe(empireTitle(view, team)))}</p>}
  </>;
}

/** Everything you can do with an empire, and why the rest can't be done now. */
export function EmpireActions({ view, team, orders, desk, panel }: { view: PlayerView; team: TeamId; orders: Order[]; desk: DiplomacyDesk; /** In the Empire view's panel. */ panel?: boolean }) {
  const errors = useGame((s) => s.errors[s.seat]), teamActions = actionsWith(view, team, orders, errors);
  return <>
    <Unavailable actions={teamActions.filter((a) => a.blocked_reason && !blockedByContact(a) && a.order.type === 'ProposeTreaty')} view={view} team={team} />
    <LeaderActions key={team} team={team} actions={teamActions.filter((a) => !a.blocked_reason || a.order.type === 'DeclareWar')} view={view} forecastView={desk.forecastView} orders={orders} waiting={desk.current !== undefined} panel={panel} />
    <Unavailable actions={teamActions.filter((a) => a.blocked_reason && !blockedByContact(a) && a.order.type !== 'ProposeTreaty' && a.order.type !== 'DeclareWar')} view={view} team={team} />
  </>;
}

export function DiplomaticReplies({ view }: { view: PlayerView }) {
  const replies = view.diplomacy.replies ?? [];
  return replies.length > 0 && <details className="diplomatic-replies" onToggle={showFirstReply}><summary>Recent diplomatic replies</summary>
    {[...replies].reverse().slice(0, 8).map((r) => <DiplomaticReply key={`${r.proposal.id}-${r.effective_turn}`} view={view} reply={r} />)}
  </details>;
}
