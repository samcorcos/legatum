import { useEffect, useRef } from 'react';
import { openLedger } from '../missions/state';
import { useGame } from '../store';
import { openDeclareWar, openJoinCoalition, useCoalitionAllies } from '../warPrompt';

export { openDeclareWar, openJoinCoalition, useCoalitionAllies };
import { queueDiplomacy } from '../diplomacy';
import { heldOrder } from '../orders';
import { headNameIfMet, headNamesIfMet, nameIfMet } from '../empires';
import { counted } from '../plural';
import { withThe } from '../resources';
import { allianceCost, andList, atWarLine, coalitionLine, DECLARE_AND_JOIN, declareBlockedLine, declareWithAlliesHint, joinButtonLabel, PACT_UNKNOWN_LEADER, PACT_UNKNOWN_MEMBER, pactAgainst, pactBetrayal, pactBreakdown, pactLine, pactReachRule, pactRule, waiverNote, type CoalitionTarget as Coalition, type RivalWin as Rival } from '../rivalWin';
import { cancelWar } from '../cancelWar';
import { QueuedDiplomacyLine, useJustQueued } from './QueuedDiplomacyLine';
import { BreakdownTable, Icon } from './bits';
import { Amounts } from './Amounts';
import { Tip } from './Tip';
import type { Order, PactView, PlayerView } from '../types';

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

const isAlliance = (team: number) => (o: Order) => o.type === 'ProposeTreaty' && o.to === team && o.kind === 'Alliance';
const isPledge = (team: number) => (o: Order): o is Extract<Order, { type: 'Coalition' }> => o.type === 'Coalition' && o.against === team;
/** This turn's order of a kind, with the reason if the game refuses it. */
function useHeld() {
  const orders = useGame((s) => s.orders[s.seat]), errors = useGame((s) => s.errors[s.seat]);
  return <T extends Order>(is: ((o: Order) => o is T) | ((o: Order) => boolean)) => heldOrder(orders, errors, is as (o: Order) => o is T);
}
const drop = (is: (o: Order) => boolean) => () => useGame.getState().editOrders((list) => list.filter((o) => !is(o)));

/** The Alliance you offer a team this turn, with its Cancel. */
function AllianceLine({ view, team, refused }: { view: PlayerView; team: number; refused?: string }) {
  return <QueuedDiplomacyLine name={`Alliance ${refused ? 'offer' : 'offered'} to ${headNameIfMet(view, team)}`} testId="coalition-queued-alliance" refused={refused} offer onCancel={drop(isAlliance(team))}>they answer next turn</QueuedDiplomacyLine>;
}
/** Your order to join or leave the coalition, with its Cancel. */
function PledgeLine({ team }: { team: number }) {
  const pledge = useHeld()(isPledge(team));
  return pledge && <QueuedDiplomacyLine name={pledge.order.join ? 'Joining the coalition' : 'Leaving the coalition'} testId="coalition-queued-pledge" refused={pledge.refused} onCancel={drop(isPledge(team))}>starts next turn</QueuedDiplomacyLine>;
}

/** Show a common waiver once, or put each exception beside its own offer. */
function AllianceOffers({ view, offers }: { view: PlayerView; offers: Rival['offers'] }) {
  const editOrders = useGame((s) => s.editOrders), held = useHeld();
  const offered = (team: number) => !!held(isAlliance(team));
  const shared = waiverNote(view, offers);
  return <>
    {offers.map((offer) => {
      const { team, action } = offer;
      const queued = offered(team), refused = held(isAlliance(team))?.refused;
      if (refused && !view.finished) return <AllianceLine key={team} view={view} team={team} refused={refused} />;
      const waiver = shared ? null : waiverNote(view, [offer]);
      const cost = allianceCost(action, view, !shared && !waiver);
      return <span key={team} className="rival-offer">
        <button className="btn" disabled={queued || view.finished} onClick={() => editOrders((o) => queueDiplomacy(o, action.order, view))}>
          {queued ? `Alliance offered to ${headNameIfMet(view, team)}` : `Offer Alliance to ${headNameIfMet(view, team)}`}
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
  const at = atWarLine(view, rival), pledge = useHeld()(isPledge(rival.team));
  const people = headNameIfMet(view, rival.team);
  const blocked = rival.declare && 'blocked' in rival.declare ? rival.declare.blocked : null;
  return <div className="rival-win" data-testid="rival-win">
    {at && <p className="rival-win-line muted">{at}</p>}
    {pledge && !view.finished && (pledge.refused ? <PledgeLine team={rival.team} />
      : pledge.order.join && <p className="rival-win-line muted" data-testid="rival-pledge-queued">You join the coalition next turn.</p>)}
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
  const people = headNameIfMet(view, rival.team), held = useHeld();
  const canDeclare = !!rival.declare && 'action' in rival.declare;
  const blocked = rival.declare && 'blocked' in rival.declare ? rival.declare.blocked : null;
  const allies = useCoalitionAllies(view, rival);
  const others = rival.atWar.filter((t) => t !== view.team);
  const firstOther = others[0];
  const atWar = firstOther !== undefined ? `${andList(headNamesIfMet(view, others)).replace(/^[a-z]/, (c) => c.toUpperCase())} ${others.length > 1 || !/^an? /i.test(headNameIfMet(view, firstOther)) ? 'are' : 'is'} already at War with them.` : 'Nobody is at War with them yet.';
  const isWar = (o: Order) => o.type === 'DeclareWar' && o.against === rival.team, war = held(isWar), declared = !!war;
  const offered = rival.offers.flatMap(({ team }) => { const offer = held(isAlliance(team)); return offer ? [{ team, refused: offer.refused }] : []; });
  const justJoined = useJustQueued(declared);
  const warTurn = rival.declare && 'action' in rival.declare ? rival.declare.action.effective_turn : null;
  const warStarts = warTurn === null || warTurn === view.turn ? 'starts this turn' : `starts turn ${warTurn}`;
  // The coalition pact (rules 97): with nobody to ally with yet, Join the coalition is a pledge, and every member who
  // can declares War together once their army points near the leader match its own. Declaring War alone stays as a quieter link.
  // With allies, Declare War and join declares War, offers the Alliances and pledges too, so the label says War first.
  const pact = pactAgainst(view, rival.team);
  const member = !!pact?.members.includes(view.team);
  const pledge = held(isPledge(rival.team));
  const canPledge = !!pact && !member && !pact.join_blocked && !allies.length;
  const setPledge = (join: boolean) => editOrders((list) => [...list.filter((o) => o.type !== 'Coalition'), { type: 'Coalition', against: rival.team, join }]);
  const pactText = pact ? pactLine(view, pact) : null;
  const joinBlocked = pact && !member && !pledge ? pact.join_blocked : null;
  const pledgeOffered = canPledge && !pledge;
  // On the ally path the button says Declare War and join only when it really adds you; a member, or one already pledged
  // or blocked from joining, sees what it does: declare War and offer the Alliances.
  const declareLabel = joinButtonLabel(view, rival.team, allies, orders);
  const joins = declareLabel === DECLARE_AND_JOIN;
  const pledged = !!pledge?.order.join;
  const quietDeclare = pledgeOffered || pledged || (!allies.length && member);
  // A short window folds two or more queued lines, or a refused one with its reason: the War's own Cancel, and a link to the rest.
  const offers = !declared && !canDeclare && rival.offers.length > 0;
  const lines = [...(war ? [war, ...offered] : offers ? offered.filter((o) => o.refused) : []), ...(pledge ? [pledge] : [])], given = lines.length, failed = lines.filter((l) => l.refused).length;
  const folds = !!onDetails && (given > 1 || failed > 0);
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
      <p className="rv-coalition-line rv-coalition-betrayal"><Icon name="ui-alert" size={13} />{pactBetrayal(view, pact, pledged && !pledge?.refused)}</p>}
    {!view.finished && joinBlocked && <p className="rv-coalition-line muted rv-coalition-blocked" data-testid="coalition-join-blocked">You cannot join the coalition now: <Amounts text={reason(joinBlocked)} /></p>}
    {blocked && !view.finished && <p className="rv-coalition-line muted rv-coalition-blocked" data-testid="rival-declare-blocked"><Amounts text={declareBlockedLine(people, blocked)} /></p>}
    {!view.finished && declared && <>
      <QueuedDiplomacyLine name={`War on ${withThe(nameIfMet(view, rival.team))}`} testId="coalition-queued-war" action="Cancel War" focus={justJoined} refused={war.refused} onCancel={() => cancelWar(rival.team)}>
        {warStarts}
      </QueuedDiplomacyLine>
      {offered.map((o) => <AllianceLine key={o.team} view={view} {...o} />)}
    </>}
    {!view.finished && <PledgeLine team={rival.team} />}
    {!view.finished && (!declared || onDetails) && <div className="rv-coalition-actions">
      {!declared && pledgeOffered && <Tip placement="left" content={pactRule(pact!)}>
        <button className="btn" data-testid="pledge-coalition" onClick={() => setPledge(true)}>Join the coalition</button>
      </Tip>}
      {!declared && canDeclare && <button className={quietDeclare ? 'link' : 'btn'} data-testid="join-coalition" title={allies.length ? declareWithAlliesHint(people, allies.map((t) => headNameIfMet(view, t)), joins) : undefined} onClick={() => (allies.length ? openJoinCoalition(view, rival.team, allies) : openDeclareWar(view, rival.team))}>
        {declareLabel}
      </button>}
      {offers && <AllianceOffers view={view} offers={rival.offers} />}
      {folds && failed > 0 && <span className="rv-coalition-given bad">{counted(given, 'order')}{given > 1 ? `, ${failed} not possible` : ' not possible'}.</span>}
      {folds && war && !war.refused && <button type="button" className="link tall rv-coalition-given" onClick={() => cancelWar(rival.team)}>Cancel War</button>}
      {onDetails && <button ref={details} type="button" className="link rv-coalition-details" data-testid="coalition-details" onClick={onDetails}>{folds ? (failed ? 'See or cancel' : `See all ${given} orders`) : offers ? 'Details and offers' : 'Full details'}</button>}
    </div>}
  </div>;
}
