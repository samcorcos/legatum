import { useEffect, useRef } from 'react';
import { openLedger } from '../missions/state';
import { useGame } from '../store';
import { openDeclareWar, openJoinCoalition, useCoalitionAllies } from '../warPrompt';

export { openDeclareWar, openJoinCoalition, useCoalitionAllies };
import { queueDiplomacy } from '../diplomacy';
import { refusalOf } from '../orders';
import { headNameIfMet, headNamesIfMet, nameIfMet } from '../empires';
import { counted } from '../plural';
import { withThe } from '../resources';
import { allianceCost, andList, atWarLine, coalitionLine, DECLARE_AND_JOIN, declareBlockedLine, declareWithAlliesHint, joinButtonLabel, PACT_UNKNOWN_LEADER, PACT_UNKNOWN_MEMBER, pactAgainst, pactBetrayal, pactBreakdown, pactLine, pactReachRule, pactRule, waiverNote, type CoalitionTarget as Coalition, type RivalWin as Rival } from '../rivalWin';
import { QueuedDiplomacyLine, useJustQueued } from './QueuedDiplomacyLine';
import { BreakdownTable, Icon } from './bits';
import { Amounts } from './Amounts';
import { Tip } from './Tip';
import type { PactView, PlayerView } from '../types';

/** The pact figure's breakdown, for a tooltip: each member's army points near the target, the total and the launch line. With an unmet empire in it, only the armies you know and no total. */
export function PactBreakdown({ view, pact }: { view: PlayerView; pact: PactView }) {
  const b = pactBreakdown(view, pact);
  if (!b) return null;
  const againstYou = pact.target === view.team;
  const title = b.need === null ? 'Members’ army points' : againstYou ? 'Their pledged army points near you' : 'Pledged army points near them';
  return <>
    {b.total !== null
      ? <BreakdownTable b={{ total: b.total, parts: b.rows.map(([label, points]) => [label, points ?? 0]) }} title={title} plain />
      : <div className="bd">
        <div className="bd-title">{title}</div>
        {b.rows.map(([label, points]) => <div className={`bd-row${points ? '' : ' muted'}`} key={label}>
          <span>{label}</span><span>{points === null ? '?' : points.toLocaleString('en-US')}</span>
        </div>)}
      </div>}
    {!againstYou && b.need !== null && <div className="bd-note">Needed to declare War together: {b.need.toLocaleString('en-US')} army points, as many as they have.</div>}
    {b.total === null && <div className="bd-note">{b.need === null ? PACT_UNKNOWN_LEADER : PACT_UNKNOWN_MEMBER}</div>}
    {b.need !== null && <div className="bd-note">{pactReachRule(againstYou)}</div>}
  </>;
}

/** Whether the Alliance you offer a team this turn is refused. */
function useFailedOffer() {
  const orders = useGame((s) => s.orders[s.seat]), errors = useGame((s) => s.errors[s.seat]);
  return (team: number) => !!refusalOf(orders, errors, orders?.find((o) => o.type === 'ProposeTreaty' && o.to === team && o.kind === 'Alliance'));
}

/** Show a common waiver once, or put each exception beside its own offer. */
function AllianceOffers({ view, offers }: { view: PlayerView; offers: Rival['offers'] }) {
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const editOrders = useGame((s) => s.editOrders), failed = useFailedOffer();
  const offered = (team: number) => orders.some((o) => o.type === 'ProposeTreaty' && o.to === team && o.kind === 'Alliance');
  const shared = waiverNote(view, offers);
  return <>
    {offers.map((offer) => {
      const { team, action } = offer;
      const queued = offered(team);
      const waiver = shared ? null : waiverNote(view, [offer]);
      const cost = allianceCost(action, view, !shared && !waiver);
      return <span key={team} className="rival-offer">
        <button className="btn" disabled={queued || view.finished} onClick={() => editOrders((o) => queueDiplomacy(o, action.order, view))}>
          {queued && failed(team) ? `Can’t offer Alliance to ${headNameIfMet(view, team)}` : queued ? `Alliance offered to ${headNameIfMet(view, team)}` : `Offer Alliance to ${headNameIfMet(view, team)}`}
        </button>
        {!queued && cost && <small className="rival-cost">Costs {cost}</small>}
        {!queued && waiver && <small className="rival-waiver">{waiver}</small>}
      </span>;
    })}
    {shared && offers.some(({ team }) => !offered(team)) && <small className="rival-waiver">{shared}</small>}
  </>;
}

/** Who fights a team close to winning, and the Alliances you may offer against it. The alarm's headline already says how close it is, and its primary declares War. */
export function RivalWin({ view, rival }: { view: PlayerView; rival: Rival }) {
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const at = atWarLine(view, rival);
  const people = headNameIfMet(view, rival.team);
  const blocked = rival.declare && 'blocked' in rival.declare ? rival.declare.blocked : null;
  const pledged = orders.some((o) => o.type === 'Coalition' && o.against === rival.team && o.join);
  return <div className="rival-win" data-testid="rival-win">
    {at && <p className="rival-win-line muted">{at}</p>}
    {pledged && !view.finished && <p className="rival-win-line muted" data-testid="rival-pledge-queued">You join the coalition next turn.</p>}
    {blocked && <p className="rival-win-line muted" data-testid="rival-declare-blocked"><Amounts text={declareBlockedLine(people, blocked)} /></p>}
    <div className="rival-win-actions">
      <AllianceOffers view={view} offers={rival.offers} />
      <button className="link" onClick={openLedger}>Score ledger</button>
    </div>
  </div>;
}

/**
 * The strip under a runaway leader's row in the Victory race: how far ahead it is, who already fights it, and one primary
 * action. With enemies you may ally with, "Declare War and join" declares War, offers each of them an Alliance and pledges
 * to the coalition pact in one confirmation; with none, it is the pledge alone, and declaring War is a quieter link.
 * Already at War with it, the strip offers the Alliances alone.
 */
export function CoalitionStrip({ view, rival, onDetails }: { view: PlayerView; rival: Coalition; /** The race column's card: opens the race table, which has the lines a short window leaves out here. */ onDetails?: () => void }) {
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const editOrders = useGame((s) => s.editOrders);
  const people = headNameIfMet(view, rival.team), failed = useFailedOffer();
  const canDeclare = !!rival.declare && 'action' in rival.declare;
  const blocked = rival.declare && 'blocked' in rival.declare ? rival.declare.blocked : null;
  const allies = useCoalitionAllies(view, rival);
  const others = rival.atWar.filter((t) => t !== view.team);
  const firstOther = others[0];
  const atWar = firstOther !== undefined ? `${andList(headNamesIfMet(view, others)).replace(/^[a-z]/, (c) => c.toUpperCase())} ${others.length > 1 || !/^an? /i.test(headNameIfMet(view, firstOther)) ? 'are' : 'is'} already at War with them.` : 'Nobody is at War with them yet.';
  const declared = orders.some((o) => o.type === 'DeclareWar' && o.against === rival.team);
  const offered = (team: number) => orders.some((o) => o.type === 'ProposeTreaty' && o.to === team && o.kind === 'Alliance');
  const justJoined = useJustQueued(declared);
  const warTurn = rival.declare && 'action' in rival.declare ? rival.declare.action.effective_turn : null;
  const warStarts = warTurn === null || warTurn === view.turn ? 'starts this turn' : `starts turn ${warTurn}`;
  const drop = (team: number, type: 'DeclareWar' | 'ProposeTreaty') => editOrders((list) => list.filter((o) => !(o.type === type && (o.type === 'DeclareWar' ? o.against === team : o.to === team && o.kind === 'Alliance'))));
  // The coalition pact (rules 97): with nobody to ally with yet, Join the coalition is a pledge, and every member who
  // can declares War together once their army points near the leader match its own. Declaring War alone stays as a quieter link.
  // With allies, Declare War and join declares War, offers the Alliances and pledges too, so the label says War first.
  const pact = pactAgainst(view, rival.team);
  const member = !!pact?.members.includes(view.team);
  const pledge = orders.find((o) => o.type === 'Coalition' && o.against === rival.team);
  const canPledge = !!pact && !member && !pact.join_blocked && !allies.length;
  const setPledge = (join: boolean | null) => editOrders((list) => [...list.filter((o) => o.type !== 'Coalition'),
    ...(join === null ? [] : [{ type: 'Coalition' as const, against: rival.team, join }])]);
  const pactText = pact ? pactLine(view, pact) : null;
  const joinBlocked = pact && !member && !pledge ? pact.join_blocked : null;
  const pledgeOffered = canPledge && !pledge;
  // On the ally path the button says Declare War and join only when it really adds you; a member, or one already pledged
  // or blocked from joining, sees what it does: declare War and offer the Alliances.
  const declareLabel = joinButtonLabel(view, rival.team, allies, orders);
  const joins = declareLabel === DECLARE_AND_JOIN;
  const pledged = !!(pledge && pledge.type === 'Coalition' && pledge.join);
  const quietDeclare = pledgeOffered || pledged || (!allies.length && member);
  // A short window folds two or more queued lines into a count, and its link leads to every Cancel.
  const given = (declared ? 1 + rival.offers.filter((o) => offered(o.team)).length : 0) + (pledge ? 1 : 0);
  const folds = !!onDetails && given > 1;
  const offers = !declared && !canDeclare && rival.offers.length > 0;
  const idle = !given && !pledgeOffered && !canDeclare;
  const holding = !!view.standings.find((s) => s.team === rival.team)?.victory_hold;
  const details = useRef<HTMLButtonElement>(null);
  // The queued War's Cancel takes the focus where it shows; folded away, the link does.
  useEffect(() => { if (justJoined && folds) details.current?.focus(); }, [justJoined, folds]);
  const reason = (text: string) => `${text.charAt(0).toLowerCase()}${text.slice(1)}${/[.!?]$/.test(text) ? '' : '.'}`;
  return <div className={`rv-coalition${folds ? ' rv-coalition-folds' : idle ? ' rv-coalition-idle' : ''}`} data-testid="coalition-strip" role="group" aria-label={`Against ${people}`} tabIndex={-1}>
    <p className={`rv-coalition-line${holding ? ' rv-coalition-holding' : ''}`}><Icon name="ui-alert" size={13} />{coalitionLine(view, rival)}</p>
    {!declared && (!pactText || (others.length > 0 && pact?.launched === undefined)) && <p className="rv-coalition-line muted rv-coalition-wars">{atWar}</p>}
    {pactText && <p className="rv-coalition-line muted rv-coalition-pact" data-testid="coalition-pact">
      {pact?.parts?.length ? <Tip placement="left" className="rv-coalition-tip" content={<PactBreakdown view={view} pact={pact} />}>{pactText}</Tip> : pactText}
      {!view.finished && member && !pledge && pact?.launched === undefined && <> <button className="link" data-testid="leave-coalition" onClick={() => setPledge(false)}>Leave</button></>}
    </p>}
    {!view.finished && pact && (pledgeOffered || pledged || member) && pact.betrayal_through !== undefined &&
      <p className="rv-coalition-line rv-coalition-betrayal"><Icon name="ui-alert" size={13} />{pactBetrayal(view, pact, pledged)}</p>}
    {!view.finished && joinBlocked && <p className="rv-coalition-line muted rv-coalition-blocked" data-testid="coalition-join-blocked">You cannot join the coalition now: <Amounts text={reason(joinBlocked)} /></p>}
    {blocked && !view.finished && <p className="rv-coalition-line muted rv-coalition-blocked" data-testid="rival-declare-blocked"><Amounts text={declareBlockedLine(people, blocked)} /></p>}
    {!view.finished && declared && <>
      <QueuedDiplomacyLine name={`War on ${withThe(nameIfMet(view, rival.team))}`} testId="coalition-queued-war" focus={justJoined} onCancel={() => drop(rival.team, 'DeclareWar')}>
        {warStarts}
      </QueuedDiplomacyLine>
      {rival.offers.map((o) => o.team).filter(offered).map((t) => <QueuedDiplomacyLine key={t} name={`Alliance ${failed(t) ? 'offer' : 'offered'} to ${headNameIfMet(view, t)}`} testId="coalition-queued-alliance" lapses={failed(t)} onCancel={() => drop(t, 'ProposeTreaty')}>
        {failed(t) ? 'can’t be sent.' : 'they answer next turn'}
      </QueuedDiplomacyLine>)}
    </>}
    {!view.finished && pledge && <QueuedDiplomacyLine name={pledge.type === 'Coalition' && pledge.join ? 'Joining the coalition' : 'Leaving the coalition'} testId="coalition-queued-pledge" onCancel={() => setPledge(null)}>
      starts next turn
    </QueuedDiplomacyLine>}
    {!view.finished && (!declared || onDetails) && <div className="rv-coalition-actions">
      {!declared && pledgeOffered && <Tip placement="left" content={pactRule(pact!)}>
        <button className="btn" data-testid="pledge-coalition" onClick={() => setPledge(true)}>Join the coalition</button>
      </Tip>}
      {!declared && canDeclare && <button className={quietDeclare ? 'link' : 'btn'} data-testid="join-coalition" title={allies.length ? declareWithAlliesHint(people, allies.map((t) => headNameIfMet(view, t)), joins) : undefined} onClick={() => (allies.length ? openJoinCoalition(view, rival.team, allies) : openDeclareWar(view, rival.team))}>
        {declareLabel}
      </button>}
      {offers && <AllianceOffers view={view} offers={rival.offers} />}
      {folds && <span className="rv-coalition-given">{counted(given, 'order')} given.</span>}
      {onDetails && <button ref={details} type="button" className="link rv-coalition-details" data-testid="coalition-details" onClick={onDetails}>{folds ? 'See or cancel' : offers ? 'Details and offers' : 'Full details'}</button>}
    </div>}
  </div>;
}
