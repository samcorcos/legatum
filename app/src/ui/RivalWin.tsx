import { useGame } from '../store';
import { queueDiplomacy, unqueuedTeams } from '../diplomacy';
import { empireTitle, headNameIfMet } from '../empires';
import { allianceCost, atWarLine, coalitionLine, joinButtonLabel, pactAgainst, pactBreakdown, pactLine, pactReachRule, pactRule, rivalLine, type CoalitionTarget as Coalition, type RivalWin as Rival } from '../rivalWin';
import { QueuedDiplomacyLine, useJustQueued } from './QueuedDiplomacyLine';
import { BreakdownTable, Icon } from './bits';
import { Amounts } from './Amounts';
import { Tip } from './Tip';
import type { PactView, PlayerView } from '../types';

/** The pact figure's breakdown, for a tooltip: each member's army points near the target, the total and the launch line. */
export function PactBreakdown({ view, pact }: { view: PlayerView; pact: PactView }) {
  const b = pactBreakdown(view, pact);
  if (!b) return null;
  const againstYou = pact.target === view.team;
  return <>
    <BreakdownTable b={{ total: b.total, parts: b.rows }} title={againstYou ? 'Their army points near you' : 'Army points near them'} plain />
    {!againstYou && <div className="bd-note">Needed to declare War together: {b.need.toLocaleString('en-US')} army points, as many as they have.</div>}
    <div className="bd-note">{pactReachRule(againstYou)}</div>
  </>;
}

/** Opens the Declare War dialog for `team` (the same confirmation as an attack on its city), with no attack attached. */
export function openDeclareWar(view: PlayerView, team: number) {
  const s = useGame.getState();
  s.set({ vpExpanded: false, warPrompt: { seat: s.seat, view, unit: null, target: null, team } });
}

/** The plain facts and the actions against a team close to winning: who it is, who fights it, and what you may do about it. */
export function RivalWin({ view, rival, declare = true, showSummary = true }: { view: PlayerView; rival: Rival; declare?: boolean; showSummary?: boolean }) {
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const set = useGame((s) => s.set);
  const editOrders = useGame((s) => s.editOrders);
  const at = atWarLine(view, rival);
  const people = headNameIfMet(view, rival.team);
  const blocked = rival.declare && 'blocked' in rival.declare ? rival.declare.blocked : null;
  const pledged = orders.some((o) => o.type === 'Coalition' && o.against === rival.team && o.join);
  return <div className="rival-win" data-testid="rival-win">
    {showSummary && <p className="rival-win-line">{rivalLine(view, rival)}</p>}
    {at && <p className="rival-win-line muted">{at}</p>}
    {pledged && !view.finished && <p className="rival-win-line muted" data-testid="rival-pledge-queued">You join the coalition next turn.</p>}
    {blocked && <p className="rival-win-line muted" data-testid="rival-declare-blocked">You cannot declare war on {people} now: <Amounts text={blocked} /></p>}
    <div className="rival-win-actions">
      {declare && rival.declare && 'action' in rival.declare && <button className="btn primary" onClick={() => openDeclareWar(view, rival.team)}>Declare War on {people}</button>}
      {rival.offers.map(({ team, action }) => {
        const queued = orders.some((o) => o.type === 'ProposeTreaty' && o.to === team && o.kind === 'Alliance');
        const cost = [action.cost > 0 ? `${action.cost} Gold now` : '', (action.upkeep ?? 0) > 0 ? `${action.upkeep} Gold a turn upkeep` : ''].filter(Boolean).join(', ');
        return <span key={team} className="rival-offer">
          <button className="btn" disabled={queued || view.finished} onClick={() => editOrders((o) => queueDiplomacy(o, action.order, view))}>
            {queued ? `Alliance offered to ${empireTitle(view, team)}` : `Offer Alliance to ${empireTitle(view, team)}`}
          </button>
          {cost && !queued && <small className="rival-cost">Costs {cost}</small>}
        </span>;
      })}
      <button className="link" onClick={() => set({ vpExpanded: true })}>Score ledger</button>
    </div>
  </div>;
}

/**
 * The empires that Join the coalition offers an Alliance to: those already at War with the rival whom you may ally
 * with, minus any you already have a diplomacy order toward, so joining never replaces an offer you set yourself.
 */
export function useCoalitionAllies(view: PlayerView | null, rival: { offers: { team: number }[]; declare?: unknown } | null): number[] {
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const canDeclare = !!rival?.declare && typeof rival.declare === 'object' && 'action' in rival.declare;
  return view && rival && canDeclare ? unqueuedTeams(view, orders, rival.offers.map((o) => o.team)) : [];
}

/** Opens the Declare War dialog for `team` with Alliance offers to `allies` queued alongside: joining the coalition against it. */
export function openJoinCoalition(view: PlayerView, team: number, allies: number[]) {
  const s = useGame.getState();
  s.set({ vpExpanded: false, warPrompt: { seat: s.seat, view, unit: null, target: null, team, allies } });
}

/**
 * The strip under a runaway leader's row in the Victory race: how far ahead it is, who already fights it, and one primary
 * action. With enemies you may ally with, "Join the coalition" declares War, offers each of them an Alliance and pledges
 * to the coalition pact in one confirmation; with none, it is the pledge alone, and declaring War is a quieter link.
 * Already at War with it, the strip offers the Alliances alone.
 */
export function CoalitionStrip({ view, rival }: { view: PlayerView; rival: Coalition }) {
  const orders = useGame((s) => s.orders[s.seat] ?? []);
  const editOrders = useGame((s) => s.editOrders);
  const people = headNameIfMet(view, rival.team);
  const canDeclare = !!rival.declare && 'action' in rival.declare;
  const blocked = rival.declare && 'blocked' in rival.declare ? rival.declare.blocked : null;
  const allies = useCoalitionAllies(view, rival);
  const others = rival.atWar.filter((t) => t !== view.team);
  const firstOther = others[0];
  const atWar = firstOther !== undefined ? `${others.map((t) => headNameIfMet(view, t)).join(', ').replace(/^the /, 'The ')} ${others.length > 1 || !/^an? /i.test(headNameIfMet(view, firstOther)) ? 'are' : 'is'} already at War with them.` : 'Nobody is at War with them yet.';
  const declared = orders.some((o) => o.type === 'DeclareWar' && o.against === rival.team);
  const offered = (team: number) => orders.some((o) => o.type === 'ProposeTreaty' && o.to === team && o.kind === 'Alliance');
  const justJoined = useJustQueued(declared);
  const warTurn = rival.declare && 'action' in rival.declare ? rival.declare.action.effective_turn : null;
  const warStarts = warTurn === null || warTurn === view.turn ? 'starts this turn' : `starts turn ${warTurn}`;
  const drop = (team: number, type: 'DeclareWar' | 'ProposeTreaty') => editOrders((list) => list.filter((o) => !(o.type === type && (o.type === 'DeclareWar' ? o.against === team : o.to === team && o.kind === 'Alliance'))));
  // The coalition pact (rules 97): with nobody to ally with yet, Join the coalition is a pledge, and every member declares
  // War together once their army points near the leader match its own. Declaring War alone stays as a quieter link.
  // With allies, Join the coalition declares War, offers the Alliances and pledges too, so the label means one thing.
  const pact = pactAgainst(view, rival.team);
  const member = !!pact?.members.includes(view.team);
  const pledge = orders.find((o) => o.type === 'Coalition' && o.against === rival.team);
  const canPledge = !!pact && !member && !pact.join_blocked && !allies.length;
  const setPledge = (join: boolean | null) => editOrders((list) => [...list.filter((o) => o.type !== 'Coalition'),
    ...(join === null ? [] : [{ type: 'Coalition' as const, against: rival.team, join }])]);
  const pactText = pact ? pactLine(view, pact) : null;
  const joinBlocked = pact && !member && !pledge ? pact.join_blocked : null;
  const pledgeOffered = canPledge && !pledge;
  // On the ally path the button says Join the coalition only when it really adds you; a member, or one already pledged
  // or blocked from joining, sees what it does: declare War and offer the Alliances.
  const declareLabel = joinButtonLabel(view, rival.team, allies, orders);
  const joins = declareLabel === 'Join the coalition';
  const pledged = !!(pledge && pledge.type === 'Coalition' && pledge.join);
  const quietDeclare = pledgeOffered || pledged || (!allies.length && member);
  const reason = (text: string) => `${text.charAt(0).toLowerCase()}${text.slice(1)}${/[.!?]$/.test(text) ? '' : '.'}`;
  return <div className="rv-coalition" data-testid="coalition-strip" role="group" aria-label={`Against ${people}`}>
    <p className="rv-coalition-line"><Icon name="ui-alert" size={13} />{coalitionLine(view, rival)}</p>
    {!declared && (!pactText || (others.length > 0 && pact?.launched === undefined)) && <p className="rv-coalition-line muted">{atWar}</p>}
    {pactText && <p className="rv-coalition-line muted" data-testid="coalition-pact">
      {pact?.parts?.length ? <Tip placement="left" className="rv-coalition-tip" content={<PactBreakdown view={view} pact={pact} />}>{pactText}</Tip> : pactText}
      {!view.finished && member && !pledge && pact?.launched === undefined && <> <button className="link" data-testid="leave-coalition" onClick={() => setPledge(false)}>Leave</button></>}
    </p>}
    {!view.finished && joinBlocked && <p className="rv-coalition-line muted" data-testid="coalition-join-blocked">You cannot join the coalition now: <Amounts text={reason(joinBlocked)} /></p>}
    {blocked && !view.finished && <p className="rv-coalition-line muted" data-testid="rival-declare-blocked">You cannot declare War on {people} now: <Amounts text={blocked} /></p>}
    {!view.finished && declared && <>
      <QueuedDiplomacyLine name={`War on ${empireTitle(view, rival.team)}`} testId="coalition-queued-war" focus={justJoined} onCancel={() => drop(rival.team, 'DeclareWar')}>
        {warStarts}
      </QueuedDiplomacyLine>
      {rival.offers.map((o) => o.team).filter(offered).map((t) => <QueuedDiplomacyLine key={t} name={`Alliance offered to ${headNameIfMet(view, t)}`} testId="coalition-queued-alliance" onCancel={() => drop(t, 'ProposeTreaty')}>
        they answer next turn
      </QueuedDiplomacyLine>)}
    </>}
    {!view.finished && pledge && <QueuedDiplomacyLine name={pledge.type === 'Coalition' && pledge.join ? 'Joining the coalition' : 'Leaving the coalition'} testId="coalition-queued-pledge" onCancel={() => setPledge(null)}>
      starts next turn
    </QueuedDiplomacyLine>}
    {!view.finished && !declared && <div className="rv-coalition-actions">
      {pledgeOffered && <Tip placement="left" content={pactRule(view, pact!)}>
        <button className="btn" data-testid="pledge-coalition" onClick={() => setPledge(true)}>Join the coalition</button>
      </Tip>}
      {canDeclare && <button className={quietDeclare ? 'link' : 'btn'} data-testid="join-coalition" title={allies.length ? `Declare War on ${people} and offer an Alliance to ${allies.map((t) => headNameIfMet(view, t)).join(', ')}${joins ? ', and join the coalition' : ''}` : undefined} onClick={() => (allies.length ? openJoinCoalition(view, rival.team, allies) : openDeclareWar(view, rival.team))}>
        {declareLabel}
      </button>}
      {!canDeclare && rival.offers.map(({ team, action }) => {
        const cost = allianceCost(action);
        return <span key={team} className="rival-offer">
          <button className="btn" onClick={() => editOrders((o) => queueDiplomacy(o, action.order, view))} disabled={offered(team)}>
            {offered(team) ? `Alliance offered to ${empireTitle(view, team)}` : `Offer Alliance to ${empireTitle(view, team)}`}
          </button>
          {cost && <small className="rival-cost">Costs {cost}</small>}
        </span>;
      })}
    </div>}
  </div>;
}
