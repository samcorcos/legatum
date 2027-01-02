// An offer or a call to arms in Diplomacy's list, in one line: who offers what, by when to answer, and Answer, which
// opens it full screen (negotiation/DealTable.tsx). Once answered it is a ready line with Cancel.
import { counterTo, incomingCalls, isOffer, offerEnding, plannedByTeammate, proposalCounterparty, sameDiplomaticAction } from '../diplomacy';
import { callHeadline, callOutlook, endingText, offerHeadline, queuedCallText, treatyName } from '../diplomacyTerms';
import { empireMembers, empireTitle } from '../empires';
import { demandName, peaceCaptureWarning, queuedOffer } from '../limitedWars';
import { heldOrder } from '../orders';
import { useGame } from '../store';
import { playerInk } from '../theme';
import type { Order, PlayerView } from '../types';
import { Icon } from './bits';
import { EmpireMark } from './EmpireIdentity';
import { QueuedDiplomacyLine, useJustQueued } from './QueuedDiplomacyLine';
import { TreatyEmblem } from './ringMedallion';

export function AnswerRow({ id, view, forecastView, orders, current }: {
  id: number; view: PlayerView; forecastView: PlayerView; orders: Order[];
  /** The first one still waiting: the panel's one filled button. */
  current: boolean;
}) {
  const p = view.diplomacy.proposals.find((x) => x.id === id);
  const call = incomingCalls(view).find((c) => c.id === id);
  const reply = view.diplomacy.actions.find((a) => a.order.type === 'RespondToProposal' && a.order.proposal === id && orders.some((o) => sameDiplomaticAction(o, a.order)))?.order;
  const counter = p && counterTo(view, orders.map((order) => ({ order })), p);
  const queued = reply ?? counter;
  const errors = useGame((s) => s.errors[s.seat]), refused = queued && heldOrder(orders, errors, (o) => sameDiplomaticAction(o, queued))?.refused;
  const just = useJustQueued(!!queued);
  if (!p && !call) return null;
  const team = call ? call.ally : proposalCounterparty(view, p!, view.team);
  const accepting = reply?.type === 'RespondToProposal' && reply.accept;
  const outlook = call && callOutlook(call, view, forecastView, !!reply && !accepting);
  const ending = p && offerEnding(view, forecastView.diplomacy.queued, p);
  const ended = ending ? `${endingText(ending, empireTitle(view, team), plannedByTeammate(forecastView, ending))}. You don’t need to reply.` : outlook?.ended ? outlook.line : null;
  const lapses = !!accepting && !!ended;
  const captureWarning = p && !call && queued && !refused && !lapses
    ? accepting && (p.kind ?? 'Peace') === 'Peace'
      ? peaceCaptureWarning(view, team, orders, errors, { ...p.settlement, offer: false })
      : counter && !reply && (counter.type === 'ProposeSettlement' || (counter.type === 'ProposeTreaty' && counter.kind === 'Peace'))
        ? peaceCaptureWarning(view, team, orders, errors, counter.type === 'ProposeSettlement' ? { cities: counter.cities, concession: counter.concession, offer: !counter.impose } : { offer: true })
        : null
    : null;
  const name = counter && !reply ? queuedOffer(view, counter, true).name
    : call ? queuedCallText(!!accepting, call, view) : `${accepting ? 'Accept' : 'Decline'} ${demandName(view, p!) ?? treatyName(p!)}`;
  const cancel = () => useGame.getState().editOrders((os) => os.filter((o) => !sameDiplomaticAction(o, queued!)));
  return <article className="diplomacy-item answer-row" data-testid="answer-row" aria-labelledby={`offer-${id}`} style={{ ['--empire' as string]: playerInk(empireMembers(view, team)[0]?.id) }}>
    <EmpireMark view={view} team={call ? team : p!.from} size={30} />
    <div className="answer-row-text">
      <h4 id={`offer-${id}`}>{call ? <Icon name="unit-spearman" size={18} /> : <TreatyEmblem kind={p!.kind ?? 'Peace'} size={18} />}{call ? callHeadline(call, view) : offerHeadline(p!, view)}</h4>
      {queued ? <QueuedDiplomacyLine name={name} testId="diplomacy-queued" focus={just} lapses={lapses} warn={!!captureWarning} refused={refused} offer={!reply && !!counter && isOffer(counter)} onCancel={cancel}>
        {lapses ? 'won’t happen.' : counter && !reply ? `${queuedOffer(view, counter, true).when.replace(/\.$/, '')}. Their offer then ends.` : 'when you end the turn.'}
      </QueuedDiplomacyLine>
        : <p role={ended ? 'status' : undefined}>{ended ?? `${outlook?.line ? `${outlook.line} ` : ''}Answer by turn ${call?.respond_by ?? p!.respond_by}`}</p>}
      {captureWarning && <p role="status" className="diplomacy-peace-risk" data-testid="peace-capture-warning"><Icon name="ui-alert" size={12} className="ui-mark" /> {captureWarning}</p>}
      {queued && ended && <p role="status">{ended}</p>}
    </div>
    {!queued && !ended && <button type="button" className={`btn${current ? ' primary' : ''}`} data-testid="answer-open" disabled={view.finished}
      onClick={() => useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id } })}>Answer</button>}
  </article>;
}
