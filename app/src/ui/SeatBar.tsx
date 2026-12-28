import { withoutOrderAt } from '../missions/plan';
import { isPaused } from '../pause';
import { GoalActionRow } from './GoalActions';
import { FactionGoalProgressLine } from './FactionGoalProgress';
import { keepTurns } from '../format';
import { AUTOMATION_NO_CHOICE, automatedUnits } from '../automation';
import { campaignOffer, hasCampaigns, useCampaignOffers } from '../campaigns';
import { CampaignRows, useCampaignDispatchUp } from './Campaigns';
import { orderUnit, setUnitOrder } from '../orders';
import { Component, useState, type ErrorInfo, type ReactNode } from 'react';
import { nextStep, pendingDecisions } from '../turnFlow';
import { unitCardLeads } from './turnLead';
import { EndTurnConfirmation } from './EndTurnConfirmation';
import { decisionRowLabel } from '../decisionLabel';
import { confirmEndTurn, readyAndPass, requestReady } from '../turnReady';
import { seatRows } from '../onlineSeats';
import './vpParts.css';
import { feel, useCombatFx } from '../feel';
import { connectionOver, connectionWord, turnHeld } from '../connectionWords';
import { canResolveToEnd, isSeatEliminated, observerController, pendingAlarms, useGame } from '../store';
import { useStoryWaits } from '../celebrate/FightStrip';
import { useCelebration } from '../celebrate/MomentLane';
import type { Order, OrderError, PlayerView, UnitView } from '../types';
import { teamName, withLocalDiplomacy } from '../diplomacy';
import { describeOrder, isReplacedOrder, shownOrders } from '../orders';
import { playerColor, playerInk } from '../theme';
import { Icon, Kbd, Tip } from './index';
import { CrestMedallion, PanelHead } from '../brand/ornaments';
import { CityList } from './CityList';
import { AirWatch } from './AirWatch';
import { OpenSeatButton, RemoveSeatButton } from './HostSeatButtons';
import { BUILDING_NAME, itemName } from '../data';
import { empireIfMet } from '../empires';
import { withThe } from '../resources';
import { bankruptcyWarning, FORECAST_ASSUMPTIONS, idleProductionWarning, woundedNearEnemies } from './forecastWarnings';
import { useReducedMotion } from './useReducedMotion';
import { motionStill } from './motion';
import { coarsePointer, useCoarsePointer } from './useCoarsePointer';
import { useAdvisor } from './advisorModel';
import { LastTurnButton } from './TurnReport';
import { useScrollHint } from './useScrollHint';
import { counted } from '../plural';
import { foreignCityChoice } from './ForeignCityActions';
import { buyIsPrimary } from './CityBuy';
import { Amounts } from './Amounts';
import { OrderText } from './OrderText';
import { SiegeAlerts } from './SiegeAlerts';
import { useCityAlarms } from './useCityAlarms';
import { missionsOn } from '../missions/model';

class OrderListBoundary extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() { return { failed: true }; }
  componentDidCatch(error: Error, _info: ErrorInfo) { console.warn('Could not display pending orders', error); }
  render() {
    return this.state.failed ? <div className="muted" role="status">Some pending orders could not be displayed. You can still use the rest of the game.</div> : this.props.children;
  }
}

function PendingOrderList({ orders, errors, automated, view, busy, eliminated, editOrders }: {
  orders: Order[]; errors: OrderError[]; automated: UnitView[]; view: PlayerView;
  busy: string | null; eliminated: boolean; editOrders: ReturnType<typeof useGame.getState>['editOrders'];
}) {
  return <>
    {orders.length === 0 && automated.length === 0 && <div className="muted">No orders yet. Units with a destination keep moving on their own.</div>}
    {automated.map((u) => <div key={`auto-${u.id}`} className="order-item">
      <span>{u.kind}: auto-explore (picks its route when the turn ends)</span>
      <button className="x" disabled={!!busy || view.finished || eliminated} aria-label={`Stop auto-explore for ${u.kind} ${u.id}`}
        onClick={() => { editOrders((ord) => setUnitOrder(ord, { type: 'SetAutomation', unit: u.id, automation: null })); feel.select(); }}><Icon name="ui-cross" size={11} /></button>
    </div>)}
    {orders.map((o, i) => {
      const err = errors.find((e) => e.index === i);
      if (!err && isReplacedOrder(orders, i)) return null;
      const description = describeOrder(o, view, orders);
      return <div key={i} className={`order-item ${err ? 'bad' : ''}`}>
        <span><OrderText order={o} view={view} text={description} /></span>
        <button className="x" disabled={view.finished || eliminated} onClick={() => editOrders((ord) => withoutOrderAt(ord, view, i))} title="Cancel" aria-label={`Cancel ${description}`}>
          <Icon name="ui-cross" size={11} />
        </button>
        {err && <div className="order-error">{err.message}</div>}
      </div>;
    })}
  </>;
}

export { confirmEndTurn, readyAndPass, requestReady } from '../turnReady';

/** `phoneDetails` draws This turn's list on its own, with its rows and End turn anyway (the desktop console's rail;
 * the name is from the old phone sheet it was built for). */
export function SeatBar({ phoneDetails = false, onDone, race }: { phoneDetails?: boolean; onDone?: () => void; race?: ReactNode }) {
  const views = useGame((s) => s.views);
  const observerActive = useGame((s) => s.observer.active);
  const spectator = useGame((s) => s.spectator);
  const humans = useGame((s) => s.humans);
  const seat = useGame((s) => s.seat);
  const ready = useGame((s) => s.ready);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const toggleReady = requestReady;
  const nextDecision = useGame((s) => s.nextDecision);
  const selection = useGame((s) => s.selection);
  const campaignDeclined = useGame((s) => s.campaignDeclined);
  const campaignOffersOn = useCampaignOffers((s) => s.enabled);
  const attacker = useGame((s) => s.attacker);
  const editOrders = useGame((s) => s.editOrders);
  const busy = useGame((s) => s.busy);
  const resolvingToEnd = useGame((s) => s.resolvingToEnd);
  const resolveToEnd = useGame((s) => s.resolveToEnd);
  const stopResolving = useGame((s) => s.stopResolving);
  const [showOrders, setShowOrders] = useState(false);
  const { scroll: body, overflow: bodyScrolls } = useScrollHint();
  const ctaStill = motionStill(useReducedMotion(), useCombatFx().enabled);
  const touch = useCoarsePointer();
  const net = useGame((s) => s.net);
  const siegeSeen = useGame((s) => s.siegeSeen);
  const airHeld = useGame((s) => s.airHeld);
  const goalDecisionSeen = useGame((s) => s.goalDecisionSeen);
  const alarms = useCityAlarms();
  // Pillar 9: one Return on screen. A moment card or an interstitial on screen owns Return, so the
  // turn's call to action steps back and drops its key chip until it closes.
  const { active: moment, deferred: momentDeferred } = useCelebration();
  // An alarm still waiting for your fights is not on screen yet, so the dock keeps Return meanwhile (#2241).
  const fightsFirst = useStoryWaits();
  const alarmUp = useGame((s) => pendingAlarms(s).length > 0) && !fightsFirst;
  // The hook runs on every render; the layout flags only gate its result (a flag gating the call crashed at 700 -> 699 px, #1926).
  const welcomeUnseen = useAdvisor((s) => s.enabled && !s.seen.includes('welcome'));
  const advisorWelcome = !touch && welcomeUnseen && views?.[seat]?.turn === 1;
  const campaignDispatchUp = useCampaignDispatchUp();
  const returnOwned = alarmUp || advisorWelcome || campaignDispatchUp || (!!moment && moment.tier !== 'minor' && !momentDeferred);
  const report = useGame((s) => s.report);
  const remote = useGame((s) => s.client?.kind === 'remote');
  const disconnected = remote && net?.conn !== 'open';
  // The host's seat list opens by itself only while a lost player's seat can be opened. Remove is rare
  // and waits behind Turn details, so the race stays in view (UI review, 2026-11-22).
  const hostCanOpenSeat = remote && net?.status.is_local && net.seats.some((st) =>
    st.seat !== net.mySeat && !st.connected && st.reserved !== false);
  if (!views) return null;
  if (observerActive) {
    const obsView = views[seat];
    return (
      <div className="panel seatbar" data-overlay-slot="turn-bar">
        <div className="hud-top-right">{race}</div>
        <div className="hud-bottom-right">
          <div className="turn-action-dock">
            <LastTurnButton />
            {obsView?.finished && obsView.history && (
              <button type="button" className="btn primary" onClick={() => useGame.getState().openGameReport()}>
                Game report
              </button>
            )}
          </div>
        </div>
      </div>
    );
  }
  const view = views[seat];
  if (!view) return null;
  const seatOrders = orders[seat] ?? [];
  const seatErrors = errors[seat] ?? [];
  const eliminated = isSeatEliminated(view, spectator);
  const observerCanAdvance = canResolveToEnd(view, remote ? net : null, spectator);
  const controller = remote && net && canResolveToEnd(view, null, spectator) ? observerController(net) : null;
  const waitingOn = (net?.seats ?? []).filter((x) => x.seat !== net?.mySeat && !x.ready && view.players.find((p) => p.id === x.player)?.alive !== false).map((x) => x.name);
  const automated = eliminated ? [] : automatedUnits(view, seatOrders).filter((u) => !seatOrders.some((o) => orderUnit(o) === u.id));
  const decisions = eliminated ? [] : pendingDecisions(view, seatOrders, seatErrors, { humans, orders, errors, siegeSeen, airHeld, seat, report, goalDecisionSeen, selection });
  const needing = decisions.filter((d) => d.kind === 'unit' || d.kind === 'air');
  // Name all outstanding work, including the selection. Keep the CTA's navigation
  // within that priority; Return still cycles through the whole decision list.
  const { next, wrap: wrapPriority } = nextStep(decisions, selection, view);
  const goToPending = () => nextDecision(wrapPriority);
  const nextCity = next?.kind === 'city' ? view.cities.find((c) => c.id === next.id) : null;
  const automationNeedsChoice = next?.kind === 'city' && next.label.includes(AUTOMATION_NO_CHOICE);
  const bankruptcy = eliminated ? null : bankruptcyWarning(view);
  const wounded = eliminated ? [] : woundedNearEnemies(view);
  const myErrors = seatErrors.filter((e) => e.index >= 0);

  const held = !!remote && !!net && turnHeld(net, !!next && !ready[seat]);

  let cta: { label: string; sub: string; onClick: () => void; kind: string; disabled?: boolean; act?: string };
  if (view.finished && view.history) {
    cta = { label: 'Game over', sub: 'Game report', onClick: () => useGame.getState().openGameReport(), kind: 'todo' };
  } else if (view.finished) {
    cta = { label: 'Game finished', sub: 'View the final map', onClick: () => {}, kind: 'waiting', disabled: true };
  } else if (eliminated) {
    cta = observerCanAdvance ? {
      label: ready[seat] ? 'Waiting for the next turn…' : 'End turn',
      sub: 'Observe with no orders',
      onClick: readyAndPass,
      kind: 'ready',
      disabled: ready[seat] || resolvingToEnd,
    } : {
      label: 'Observing',
      sub: controller ? `${controller.name} controls the remaining turns`
        : waitingOn.length ? `Waiting for ${waitingOn.join(', ')}` : 'The remaining players control the turns',
      onClick: readyAndPass,
      kind: 'waiting',
      disabled: true,
    };
  } else if (held) {
    cta = { label: connectionWord(net), sub: '', onClick: () => {}, kind: 'waiting', disabled: true };
  } else if (ready[seat]) {
    cta = {
      label: isPaused(net) ? 'Game paused' : waitingOn.length === 0 ? 'Resolving…' : `Waiting for ${waitingOn.join(', ')}…`,
      sub: coarsePointer() ? 'Tap to keep planning' : 'Click to keep planning',
      onClick: () => toggleReady(seat),
      kind: 'waiting',
    };
  } else if (next?.kind === 'diplomacy') {
    // Short: an offer fits one line unless two empires share a people ("Switzerland · AI 2"). A call to arms often takes two; the deadline is never split.
    const offer = view.diplomacy?.proposals.find((p) => p.id === next.id);
    const call = view.diplomacy?.calls?.find((c) => c.id === next.id);
    cta = call
      ? { label: 'Answer call to arms', sub: `${teamName(view, call.ally)} · war on ${withThe(teamName(view, call.target))} · by turn ${call.respond_by}`, onClick: goToPending, kind: 'todo' }
      : { label: 'Answer offer', sub: offer ? `${teamName(view, next.team)} · by turn ${offer.respond_by}` : next.label, onClick: goToPending, kind: 'todo' };
  } else if (next?.kind === 'siege') {
    // A city an enemy can strike next turn outranks every routine decision (user, 2026-10-08).
    const alarm = alarms.find((a) => a.cityId === next.id);
    cta = { label: 'City under attack', sub: alarm ? `${alarm.name} · ${alarm.forecast.short}` : next.label, onClick: goToPending, kind: 'todo' };
  } else if (next?.kind === 'treasury') {
    const kind = view.economy.bankruptcy?.disband?.kind;
    cta = { label: 'Treasury runs dry', sub: `Lose ${kind ? itemName({ kind: 'Unit', unit: kind }, view.players.find((p) => p.id === view.me)?.faction) : 'a unit'} next turn`, onClick: goToPending, kind: 'todo' };
  } else if (next?.kind === 'goal') {
    cta = { label: next.title, sub: next.line, act: next.act, onClick: goToPending, kind: 'todo' };
  } else if (next?.kind === 'unit' || next?.kind === 'air') {
    cta = { label: next.kind === 'unit' && next.issue ? 'Fix order' : needing.length === 1 ? '1 unit needs orders' : `${needing.length} units need orders`,
      // The label already says to fix it; the sub says what is wrong, in one sentence.
      sub: (next.kind === 'unit' ? next.fix ?? (next.healed ? `${itemName({ kind: 'Unit', unit: view.units.find((u) => u.id === next.id)?.kind ?? 'Spearman' }, view.players.find((p) => p.id === view.me)?.faction)}: healed to full, needs orders` : next.released ? `${itemName({ kind: 'Unit', unit: view.units.find((u) => u.id === next.id)?.kind ?? 'Spearman' }, view.players.find((p) => p.id === view.me)?.faction)}: ${next.released} is secure, needs orders` : undefined) : next.label) ?? 'Next decision', onClick: goToPending, kind: 'todo' };
  } else if (nextCity) {
    cta = next?.kind === 'city' && next.disposition ? {
      label: 'Decide conquered city',
      sub: `${nextCity.name} · Annex, Occupy, or Raze`,
      onClick: goToPending,
      kind: 'todo',
    } : {
      label: 'Choose production',
      sub: automationNeedsChoice ? `${nextCity.name} · ${AUTOMATION_NO_CHOICE}`
        : next?.kind === 'city' && next.refused ? `${nextCity.name} · ${next.refused}`
        : nextCity.detail?.wonder_lost ? `${nextCity.name} · ${BUILDING_NAME[nextCity.detail.wonder_lost.building]} lost to ${withThe(empireIfMet(view, nextCity.detail.wonder_lost.winner))}`
        : `${nextCity.name}${idleProductionWarning(nextCity.detail) ? ` · ${nextCity.detail!.idle_production_waste} Production wasted next turn` : ''}`,
      onClick: goToPending,
      kind: 'todo',
    };
  } else if (next?.kind === 'freeTechs') {
    cta = { label: next.label, sub: 'A rival shared its learning', onClick: goToPending, kind: 'todo' };
  } else if (next?.kind === 'promotion') {
    const unit = view.units.find((u) => u.id === next.id) ?? view.aircraft?.find((a) => a.id === next.id);
    const faction = view.players.find((p) => p.id === view.me)?.faction;
    const name = unit ? itemName({ kind: 'Unit', unit: unit.kind }, faction) : 'Veteran';
    cta = { label: 'Promote veteran', sub: `${name} · free action`, onClick: goToPending, kind: 'todo' };
  } else if (next?.kind === 'research') {
    cta = { label: report?.events[seat]?.some((e) => e.type === 'ResearchQueueAdvanced' && e.player === view.me && e.next === null) ? 'Research queue finished: choose next' : 'Choose research', sub: 'Open technologies', onClick: goToPending, kind: 'todo' };
  } else {
    const solo = !remote && humans.length === 1;
    cta = { label: solo ? 'End turn' : 'Ready', sub: solo ? 'Resolve the turn' : 'End planning for this seat', onClick: readyAndPass, kind: 'ready' };
  }

  // Beside the race, a This Turn with nothing in it (no report link, order, seat or review) is only a heading over
  // "0 orders": it hides (sidebar.css also waits for no siege or air card) until it has something to show.
  const quiet = eliminated
    ? !remote && !report && !phoneDetails
    : !showOrders && !!race && !phoneDetails && !report && !remote && humans.length <= 1 && !bankruptcy && !wounded.length && seatOrders.length + automated.length === 0 && !hasCampaigns(view, seatOrders);
  const details = eliminated ? (
    <div id="turn-details" className={`turn-details${quiet ? ' quiet' : ''}`}>
      <PanelHead title={remote ? 'Room Progress' : 'Observing'} sub={report ? <LastTurnButton /> : undefined} />
      <div ref={body} className={`turn-body${bodyScrolls ? ' scrolls' : ''}`}>
        {remote && net && <OnlineSeats />}
      </div>
    </div>
  ) : <div id="turn-details" className={`turn-details${quiet ? ' quiet' : ''}`}>
      {/* Once a turn has resolved, the subtitle line becomes the way back to its report. */}
      <PanelHead title="This Turn" sub={report && !phoneDetails ? <LastTurnButton /> : race || phoneDetails ? undefined : remote ? 'Every seat plans at once' : 'Plan, then end the turn'} />
      {/* Everything that grows (seats, cities, orders, reviews) scrolls in this body on desktop, so
          the turn's primary action below stays pinned in view (styles.css, "Seats, orders"). */}
      <div ref={body} className={`turn-body${bodyScrolls ? ' scrolls' : ''}`}>
      {/* The rail's This Turn lists what the End turn check would name, each row opening its decision, then the way
          back to the last turn's report as a row of its own. */}
      {phoneDetails && decisions.length > 0 && <section className="phone-turn-pending" aria-label="Still needs you">
        <h4 className="lbl">{decisions.length === 1 ? 'Still needs you' : `${decisions.length} still need you`}</h4>
        <ul>{decisions.map((d) => <li key={`${d.kind}-${'id' in d ? d.id : 'action' in d ? d.action : ''}`}>
          <button type="button" className="phone-turn-row" disabled={!!busy || ready[seat]} onClick={() => { onDone?.(); useGame.getState().openDecision(d); }}>
            <span>{decisionRowLabel(view, d)}</span><span className="phone-turn-chev" aria-hidden="true">›</span>
          </button>
        </li>)}</ul>
      </section>}
      {phoneDetails && report && <LastTurnButton className="phone-turn-row" />}
      {/* A city under attack is the turn's first concern: its card leads the body, outside the collapsed details. */}
      <SiegeAlerts />
      <CampaignRows view={view} />
      {!race && !missionsOn(view) && <><GoalActionRow /><FactionGoalProgressLine view={view} /></>}
      <details className="sidebar-turn-more" open={!race || hostCanOpenSeat || undefined}><summary hidden={!race}>Turn details · {counted(shownOrders(seatOrders) + automated.length, 'order')}</summary>
      <AirWatch view={view} />
      {remote && net && <OnlineSeats />}
      <CityList view={view} />
      {/* The rail's list leaves out an empty orders list: "Pending orders 0" says nothing a player can act on. */}
      {!(phoneDetails && seatOrders.length + automated.length === 0 && myErrors.length === 0) && <div className="orders-box">
        <button className="orders-toggle" aria-expanded={showOrders} aria-controls="pending-orders" onClick={() => setShowOrders(!showOrders)}>
          {/* The same disclosure mark as Cities above: a lone accent chevron read as a red dot. */}
          <span className={`orders-disclosure${showOrders ? ' open' : ''}`} aria-hidden="true">▶</span>
          Pending orders <b>{shownOrders(seatOrders) + automated.length}</b>
          {myErrors.length > 0 && <span className="err-count">{myErrors.length} issue{myErrors.length > 1 ? 's' : ''}</span>}
        </button>
        <div id="pending-orders" className="orders-list" hidden={!showOrders}>
          <OrderListBoundary><PendingOrderList orders={seatOrders} errors={seatErrors} automated={automated} view={withLocalDiplomacy(view, humans, orders, errors)}
            busy={busy} eliminated={eliminated} editOrders={editOrders} /></OrderListBoundary>
        </div>
      </div>}
      {(bankruptcy || wounded.length > 0) && (
        <div className="turn-review">
          <div className="lbl">Things to review</div>
          <ul>
            {bankruptcy && <li><Tip content={FORECAST_ASSUMPTIONS}><Amounts text={bankruptcy} /></Tip></li>}
            {wounded.map(({ unit, text }) => <li key={unit.id} className="wounded-warning">
              <button className="link" onClick={() => useGame.getState().select({ kind: 'unit', id: unit.id }, true)}>{text}</button>
            </li>)}
          </ul>
        </div>
      )}
      </details>
      </div>
  </div>;
  const observerControl = observerCanAdvance && (
    <button className="btn" onClick={resolvingToEnd ? stopResolving : resolveToEnd} disabled={!resolvingToEnd && (!!busy || disconnected)}>
      {resolvingToEnd ? 'Stop' : 'Resolve to the end'}
    </button>
  );
  const countdown = remote && !view.finished && net?.turnSecondsLeft != null && <div className="turn-countdown" role="timer">
    {disconnected ? held && !eliminated ? 'Timer unavailable' : `Timer unavailable · ${connectionWord(net).toLowerCase()}` : `${isPaused(net) ? 'Paused with' : 'Turn ends in'} ${Math.floor(net.turnSecondsLeft / 60)}:${String(net.turnSecondsLeft % 60).padStart(2, '0')}${isPaused(net) ? ' left' : ''}`}
  </div>;
  const phoneEndAnyway = phoneDetails && decisions.length > 0 && !ready[seat] && !view.finished && (
    <div className="phone-turn-anyway-foot">
      {/* Quiet pinned footer so ending early stays reachable even when pending rows scroll; still asks first. */}
      <button type="button" className="phone-turn-anyway" data-testid="phone-end-anyway"
        onClick={() => { onDone?.(); readyAndPass(); }} disabled={!!busy || !!disconnected || resolvingToEnd}>
        {!remote && humans.length === 1 ? 'End turn anyway' : 'Ready anyway'}
      </button>
    </div>
  );
  if (phoneDetails) return <div className="phone-turn-details">{countdown}{details}{observerControl}{phoneEndAnyway}</div>;
  // Pillar 9: a rival city's card offering an attack makes that attack the one primary, so the turn's
  // call to action steps back while the card is open (a broken order still outranks it).
  const selectedCity = selection?.kind === 'city' ? view.cities.find((c) => c.id === selection.id) : undefined;
  const selectedOwnUnit = (selection?.kind === 'unit' && view.units.some((u) => u.id === selection.id && u.owner === view.me))
    || (selection?.kind === 'air' && !!view.aircraft?.some((a) => a.id === selection.id && a.owner === view.me));
  const stepped = returnOwned || (!!selectedCity && (!!foreignCityChoice(view, selectedCity, attacker, seatOrders, errors[seat] ?? [])?.canAttack || buyIsPrimary(view, selectedCity, seatOrders)) && !next?.issue)
    // A selected unit's card holds the primary while the turn's call to action is routine (turnLead.ts).
    || (selectedOwnUnit && cta.kind === 'todo' && unitCardLeads(decisions, selection, view))
    // The campaign offer's Launch is the one primary while it is open.
    || (!eliminated && !!campaignOffer(view, seatOrders, campaignDeclined, campaignOffersOn));
  return (
    <div className="panel seatbar">
      <div className="hud-top-right">{race}</div>
      <div className="hud-bottom-right" data-overlay-slot="turn-dock">
        {details}
        <div className="turn-action-dock" data-testid="turn-action-dock">
          <EndTurnConfirmation onConfirm={confirmEndTurn} />
          {countdown}
          <button className={`cta ${cta.kind}${ctaStill ? ' cta-still' : ''}${next?.kind === 'diplomacy' && view.diplomacy?.calls?.some((c) => c.id === next.id) ? ' cta-call' : ''}${stepped ? ' stepped' : ''}${cta.label === 'Choose production' ? ` cta-production${automationNeedsChoice ? ' cta-long' : ''}` : cta.sub.length > 32 || next?.kind === 'siege' || (next?.kind === 'diplomacy' && cta.kind === 'todo') ? ' cta-long' : ''}`} onClick={cta.onClick} disabled={!!busy || (view.finished && cta.kind !== 'todo') || (disconnected && cta.kind !== 'todo') || cta.disabled}>
            <span className="cta-label">{cta.label}</span>
            {cta.sub && <span className="cta-sub">
              <span><Amounts text={keepTurns(cta.sub)} /></span> {!cta.act && !touch && !returnOwned && ((cta.kind === 'todo' && !ready[seat]) || (cta.kind === 'ready' && !disconnected)) && <Kbd>Return</Kbd>}
            </span>}
            {cta.act && <span className="cta-act">{cta.act} {!touch && !returnOwned && !ready[seat] && <Kbd>Return</Kbd>}</span>}
          </button>
          {observerCanAdvance && (
            <button className="btn" onClick={resolvingToEnd ? stopResolving : resolveToEnd} disabled={!resolvingToEnd && (!!busy || disconnected)}>
              {resolvingToEnd ? 'Stop' : 'Resolve to the end'}
            </button>
          )}
          {cta.kind === 'todo' && !ready[seat] && !view.finished && (
            <button className="ready-anyway" onClick={readyAndPass} disabled={!!busy || disconnected}>
              Ready anyway {!touch && !disconnected && <Kbd>Shift+Return</Kbd>}
            </button>
          )}
          {!eliminated && (
            <div className="touch-turn-controls touch-only">
              <button className="btn" onClick={() => nextDecision()} disabled={!!busy || view.finished || eliminated || (disconnected && (!net || connectionOver(net)))}>Next decision</button>
              <button className="btn primary" onClick={readyAndPass} disabled={!!busy || view.finished || disconnected || (eliminated && !observerCanAdvance) || resolvingToEnd}>
                {ready[seat] ? 'Keep planning' : !remote && humans.length === 1 ? 'End turn' : 'Ready'}
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

/** Online: every human seat, each on its own computer. */
export function OnlineSeats() {
  const net = useGame((s) => s.net)!;
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  const ready = useGame((s) => s.ready[s.seat]);
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const releaseSeat = useGame((s) => s.releaseOnlineSeat);
  const removePlayer = useGame((s) => s.removeOnlinePlayer);
  const conn = net.conn;
  return (
    <div className="seats">
      {seatRows(net, view ?? null, !!ready, orders.length).map((row) => {
        const { seat, me, connected } = row;
        const st = net.seats.find((x) => x.seat === seat)!;
        return (
          <div key={seat} data-testid={`online-seat-${seat}`} className={`seat ${me ? 'on' : ''} ${row.ready ? 'ready' : ''}`} style={{ ['--pc' as string]: playerInk(st.player ?? seat) }}>
            {row.faction ? <CrestMedallion faction={row.faction} color={playerColor(st.player ?? seat)} size={36} /> : <span className="vh-unknown" style={{ ['--us' as string]: '36px' }} aria-hidden="true">?</span>}
            <span className="seat-name">{row.name}</span>
            <span className="seat-meta">
              <span className={`conn-dot ${connected ? 'on' : ''}`} />
              {row.conn}
              {' · '}
              {row.orders} order{row.orders === 1 ? '' : 's'}
            </span>
            {row.status && <span className={`seat-ready ${row.ready ? 'on' : ''}${row.status.startsWith('Away') ? (st.stand_in ? ' away stand-in' : ' away') : ''}`}>{row.status === 'Ready' ? <><Icon name="ui-check" size={12} className="ui-mark" /> Ready</> : row.status}</span>}
            {row.canOpen && (
              <OpenSeatButton name={st.name} disabled={conn !== 'open'} onOpen={() => releaseSeat(seat)} />
            )}
            {row.canRemove && (
              <RemoveSeatButton name={st.name} disabled={conn !== 'open'} onRemove={() => removePlayer(seat)} />
            )}
          </div>
        );
      })}
    </div>
  );
}
