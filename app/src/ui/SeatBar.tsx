import { demandName, lastCitiesOccupied, lastCityWarning } from '../limitedWars';
import { cancelWar } from '../cancelWar';
import { missionsLaid } from '../missions/model';
import { isMissionRelease, withoutOrderAt } from '../missions/plan';
import { isPaused } from '../pause';
import { keepTurns } from '../format';
import { automatedUnits } from '../automation';
import { orderUnit, productionQueue, setProductionQueue, setUnitOrder } from '../orders';
import { preReadyOrderWarnings, queueAfterStoppingProject, type PreReadyWarning } from '../orderConflicts';
import { playerQueue } from '../provinces';
import { Component, useState, type ErrorInfo, type ReactNode } from 'react';
import { nextStep, pendingDecisions } from '../turnFlow';
import { unitCardLeads } from './turnLead';
import { leadingAsk } from '../governorAnswer';
import { FORGE } from '../provinces';
import { EndTurnConfirmation } from './EndTurnConfirmation';
import { decisionRowLabel } from '../decisionLabel';
import { confirmEndTurn, readyAndPass, requestReady } from '../turnReady';
import { lostSeatToOpen, seatRows } from '../onlineSeats';
import { useEmpirePanel } from '../map/empirePanelShown';
import './vpParts.css';
import { feel, useCombatFx } from '../feel';
import { connectionOver, connectionWord, turnHeld } from '../connectionWords';
import { canResolveToEnd, isSeatEliminated, observerController, pendingAlarms, useGame } from '../store';
import { useStoryWaits } from '../celebrate/FightStrip';
import { useCelebration } from '../celebrate/MomentLane';
import type { Order, OrderError, PlayerView, UnitView } from '../types';
import { teamName, withLocalDiplomacy } from '../diplomacy';
import { describeOrder, isReplacedOrder, orderTitle, shownOrders } from '../orders';
import { playerColor, playerInk } from '../theme';
import { Icon, Kbd, Tip } from './index';
import { CrestMedallion, PanelHead } from '../brand/ornaments';
import { CityList } from './CityList';
import { AirWatch } from './AirWatch';
import { OpenSeatButton, RemoveSeatButton } from './HostSeatButtons';
import { itemName } from '../data';
import { withThe } from '../resources';
import { bankruptcyWarning, FORECAST_ASSUMPTIONS, idleProductionWarning, woundedNearEnemies } from './forecastWarnings';
import { useReducedMotion } from './useReducedMotion';
import { motionStill } from './motion';
import { coarsePointer, useCoarsePointer } from './useCoarsePointer';
import { useAdvisor } from './advisorModel';
import { LastTurnButton, UrgentNews } from './TurnReport';
import { undoJoin } from './ProvinceControls';
import { useScrollHint } from './useScrollHint';
import { counted } from '../plural';
import { foreignCityChoice } from './ForeignCityActions';
import { buyIsPrimary } from './CityBuy';
import { Amounts } from './Amounts';
import { OrderText } from './OrderText';
import { SiegeAlerts } from './SiegeAlerts';
import { WearyAlerts } from './WearyAlerts';
import { ImposeAlerts, QueuedWars } from './WarPeaceAlerts';
import { TradeAlerts } from './TradeAlerts';
import { PaymentAlerts } from './PeacePayments';
import { useCityAlarms } from './useCityAlarms';

class OrderListBoundary extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() { return { failed: true }; }
  componentDidCatch(error: Error, _info: ErrorInfo) { console.warn('Could not display pending orders', error); }
  render() {
    return this.state.failed ? <div className="muted" role="status">Some pending orders could not be displayed. You can still use the rest of the game.</div> : this.props.children;
  }
}

function PendingOrderList({ orders, errors, automated, view, busy, eliminated, editOrders, warnings }: {
  orders: Order[]; errors: OrderError[]; automated: UnitView[]; view: PlayerView;
  busy: string | null; eliminated: boolean; editOrders: ReturnType<typeof useGame.getState>['editOrders'];
  warnings: readonly PreReadyWarning[];
}) {
  // An order is named as this turn's missions leave it. What can be taken back is worked out from the turn's own view.
  const laid = missionsLaid(view, orders);
  return <>
    {orders.length === 0 && automated.length === 0 && <div className="muted">No orders yet. Units with a destination keep moving on their own.</div>}
    {automated.map((u) => <div key={`auto-${u.id}`} className="order-item">
      <span>{u.kind}: auto-explore (picks its route when the turn ends)</span>
      <button className="x" disabled={!!busy || view.finished || eliminated} aria-label={`Stop auto-explore for ${u.kind} ${u.id}`}
        onClick={() => { editOrders((ord) => setUnitOrder(ord, { type: 'SetAutomation', unit: u.id, automation: null })); feel.select(); }}><Icon name="ui-cross" size={11} /></button>
    </div>)}
    {orders.map((o, i) => {
      const err = errors.find((e) => e.index === i);
      if (!err && (isReplacedOrder(orders, i) || isMissionRelease(orders, view, o))) return null;
      const description = err ? orderTitle(o, laid, orders) : describeOrder(o, laid, orders);
      const orderWarnings = err ? [] : warnings.filter((w) => w.orderIndex === i);
      return <div key={i} className={`order-item ${err ? 'bad' : orderWarnings.length ? 'warn' : ''}`}>
        <span><OrderText order={o} view={laid} text={description} /></span>
        <button className="x" disabled={view.finished || eliminated} onClick={() => { if (o.type === 'JoinProvince') undoJoin(view, orders, o.city); else if (o.type === 'DeclareWar') cancelWar(o.against); else editOrders((ord, _, stops) => withoutOrderAt(ord, view, i, stops)); }} title="Cancel" aria-label={`Cancel ${description}`}>
          <Icon name="ui-cross" size={11} />
        </button>
        {err && <div className="order-error">{err.message}</div>}
        {orderWarnings.map((w) => <div key={w.key} className="order-warning" role="status" data-testid="order-warning"><Icon name="ui-alert" size={11} className="ui-mark" /> {w.short}</div>)}
      </div>;
    })}
  </>;
}

/** Pre-Ready order-conflict and unescorted-Settler warnings in This Turn (#5402). */
function PreReadyAlerts({ view, orders, warnings }: { view: PlayerView; orders: Order[]; warnings: readonly PreReadyWarning[] }) {
  if (!warnings.length) return null;
  const openWarning = (w: PreReadyWarning) => {
    const s = useGame.getState();
    if (w.unitId !== undefined) s.select({ kind: 'unit', id: w.unitId }, true);
    else if (w.cityId !== undefined) s.select({ kind: 'city', id: w.cityId }, true);
    feel.select();
  };
  const stopCityProject = (cityId: number) => {
    const city = view.cities.find((c) => c.id === cityId && c.owner === view.me && !!c.detail);
    if (!city) return;
    const stopped = queueAfterStoppingProject(city, orders);
    if (!stopped) return;
    const before = productionQueue(orders, city.id, city.detail!.producing, city.detail!.production_queue);
    useGame.getState().editOrders(
      (os) => setProductionQueue(os, city.id, playerQueue(city, before, stopped.queue), stopped.standing),
      'queue',
    );
    feel.select();
  };
  return <div className="trade-alerts order-conflict-alerts" role="region" aria-label="Order warnings" data-testid="order-conflict-alerts">
    {warnings.map((w) => <section key={w.key} className="trade-alert" data-testid={`order-warning-${w.kind}`}>
      <h4><Icon name="ui-alert" size={15} className="ui-mark" />{w.title}</h4>
      {w.kind === 'mission_infinite_project' && w.cityId !== undefined
        ? <button type="button" className="btn" data-testid="alert-stop-project" onClick={() => stopCityProject(w.cityId!)}>Stop project</button>
        : <button type="button" className="btn" onClick={() => openWarning(w)}>{w.unitId !== undefined ? 'Show unit' : 'Show city'}</button>}
      <p>{w.text}</p>
    </section>)}
  </div>;
}

/** The rest of This Turn: aircraft on guard, the seats, the cities seen, this turn's orders and what to review. */
export function TurnMore({ view, open, heading = true, skipEmpty = false, showOrders, setShowOrders, warnings }: {
  view: PlayerView; open?: boolean; heading?: boolean; /** Leave out an empty list of orders. */ skipEmpty?: boolean; showOrders: boolean; setShowOrders: (show: boolean) => void; warnings?: readonly PreReadyWarning[];
}) {
  const humans = useGame((s) => s.humans);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const seat = useGame((s) => s.seat);
  const busy = useGame((s) => s.busy);
  const editOrders = useGame((s) => s.editOrders);
  const online = useGame((s) => s.client?.kind === 'remote' && !!s.net);
  const seatOrders = orders[seat] ?? [], seatErrors = errors[seat] ?? [];
  const automated = automatedUnits(view, seatOrders).filter((u) => !seatOrders.some((o) => orderUnit(o) === u.id));
  const orderCount = shownOrders(seatOrders) + automated.length - seatOrders.filter((o, i) =>
    isMissionRelease(seatOrders, view, o) && !seatErrors.some((e) => e.index === i)).length;
  const myErrors = seatErrors.filter((e) => e.index >= 0);
  const bankruptcy = bankruptcyWarning(view);
  const wounded = woundedNearEnemies(view);
  const localView = withLocalDiplomacy(view, humans, orders, errors);
  const orderWarnings = warnings ?? preReadyOrderWarnings(localView, seatOrders, seatErrors);
  return <details className="sidebar-turn-more" open={open || undefined}><summary hidden={!heading}>Turn details · {counted(orderCount, 'order')}</summary>
  <AirWatch view={view} />
  {online && <OnlineSeats />}
  <CityList view={view} />
  {/* The rail's list leaves out an empty orders list: "Pending orders 0" says nothing a player can act on. */}
  {!(skipEmpty && seatOrders.length + automated.length === 0 && myErrors.length === 0) && <div className="orders-box">
    <button className="orders-toggle" aria-expanded={showOrders} aria-controls="pending-orders" onClick={() => setShowOrders(!showOrders)}>
      {/* The same disclosure mark as Cities above: a lone accent chevron read as a red dot. */}
      <span className={`orders-disclosure${showOrders ? ' open' : ''}`} aria-hidden="true">▶</span>
      Pending orders <b>{orderCount}</b>
      {myErrors.length > 0 && <span className="err-count">{myErrors.length} issue{myErrors.length > 1 ? 's' : ''}</span>}
    </button>
    <div id="pending-orders" className="orders-list" hidden={!showOrders}>
      <OrderListBoundary><PendingOrderList orders={seatOrders} errors={seatErrors} automated={automated} view={localView}
        busy={busy} eliminated={false} editOrders={editOrders} warnings={orderWarnings} /></OrderListBoundary>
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
  </details>;
}

export { confirmEndTurn, readyAndPass, requestReady } from '../turnReady';

/** `railList` draws This turn's list on its own, with its rows (the desktop console's rail). */
export function SeatBar({ railList = false, onDone, race }: { railList?: boolean; onDone?: () => void; race?: ReactNode }) {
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
  const attacker = useGame((s) => s.attacker);
  const busy = useGame((s) => s.busy);
  const resolvingToEnd = useGame((s) => s.resolvingToEnd);
  const resolveToEnd = useGame((s) => s.resolveToEnd);
  const stopResolving = useGame((s) => s.stopResolving);
  const [showOrders, setShowOrders] = useState(false);
  // In the Empire view This Turn is part of the side panel (map/EmpirePanel.tsx).
  const inPanel = useEmpirePanel((s) => s.shown), beside = useEmpirePanel((s) => s.beside), openEmpire = useGame((s) => s.diplomacyTeam), inDiplomacy = useEmpirePanel((s) => s.shown && s.section === 'Diplomacy');
  const { scroll: body, overflow: bodyScrolls } = useScrollHint();
  const ctaStill = motionStill(useReducedMotion(), useCombatFx().enabled);
  const touch = useCoarsePointer();
  const net = useGame((s) => s.net);
  const siegeSeen = useGame((s) => s.siegeSeen);
  const forgeAsked = useGame((s) => s.forgeAsked);
  const airHeld = useGame((s) => s.airHeld);
  const alarms = useCityAlarms();
  // Pillar 9: one Return on screen. A moment card or an interstitial on screen owns Return, so the
  // turn's call to action steps back and drops its key chip until it closes.
  const { active: moment, deferred: momentDeferred } = useCelebration();
  // An alarm still waiting for your fights is not on screen yet, so the dock keeps Return meanwhile (#2241).
  const fightsFirst = useStoryWaits();
  const alarmUp = useGame((s) => pendingAlarms(s).length > 0) && !fightsFirst;
  // The hook runs on every render; the layout flags only gate its result (a flag gating the call crashed, #1926).
  const welcomeUnseen = useAdvisor((s) => s.enabled && !s.importantOnly && !s.seen.includes('welcome'));
  const advisorWelcome = !touch && welcomeUnseen && views?.[seat]?.turn === 1;
  const returnOwned = alarmUp || advisorWelcome || (!!moment && moment.tier !== 'minor' && !momentDeferred);
  const report = useGame((s) => s.report);
  const remote = useGame((s) => s.client?.kind === 'remote');
  const disconnected = remote && net?.conn !== 'open';
  // The host's seat list opens by itself only while a lost player's seat can be opened. Remove is rare
  // and waits behind Turn details, so the race stays in view (UI review, 2026-11-22).
  const hostCanOpenSeat = remote && lostSeatToOpen(net);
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
  const decisions = eliminated ? [] : pendingDecisions(view, seatOrders, seatErrors, { humans, orders, errors, siegeSeen, forgeAsked, airHeld, seat, report, selection });
  const needing = decisions.filter((d) => d.kind === 'unit' || d.kind === 'air');
  // Name all outstanding work, including the selection. Keep the CTA's navigation
  // within that priority; Return still cycles through the whole decision list.
  const { next, wrap: wrapPriority } = nextStep(decisions, selection, view);
  const goToPending = () => nextDecision(wrapPriority);
  const nextCity = next?.kind === 'city' ? view.cities.find((c) => c.id === next.id) : null;
  const bankruptcy = eliminated ? null : bankruptcyWarning(view);
  const wounded = eliminated ? [] : woundedNearEnemies(view);
  const localView = eliminated ? view : withLocalDiplomacy(view, humans, orders, errors);
  const preReadyWarnings = eliminated ? [] : preReadyOrderWarnings(localView, seatOrders, seatErrors);

  const held = !!remote && !!net && turnHeld(net, !!next && !ready[seat]);

  let cta: { label: string; sub: string; onClick: () => void; kind: string; disabled?: boolean; act?: string; forecast?: string };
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
      : { label: offer && demandName(view, offer) ? 'Answer demands' : 'Answer offer', sub: offer ? `${teamName(view, next.team)} · by turn ${offer.respond_by}` : next.label, onClick: goToPending, kind: 'todo' };
  } else if (next?.kind === 'siege' && next.occupied) {
    const last = lastCityWarning(view, lastCitiesOccupied(view));
    cta = { label: last.title, sub: `Go to ${last.city.name}`, onClick: goToPending, kind: 'todo' };
  } else if (next?.kind === 'siege') {
    // A city an enemy can strike next turn outranks every routine decision (user, 2026-10-08).
    const alarm = alarms.find((a) => a.cityId === next.id);
    cta = { label: 'City under attack', sub: alarm?.name ?? next.label, forecast: alarm?.forecast.short, onClick: goToPending, kind: 'todo' };
  } else if (next?.kind === 'treasury') {
    const kind = view.economy.bankruptcy?.disband?.kind;
    cta = { label: 'Treasury runs dry', sub: `Lose ${kind ? itemName({ kind: 'Unit', unit: kind }, view.players.find((p) => p.id === view.me)?.faction) : 'a unit'} next turn`, onClick: goToPending, kind: 'todo' };
  } else if (next?.kind === 'unit' || next?.kind === 'air') {
    cta = { label: next.kind === 'unit' && next.issue ? 'Fix order' : needing.length === 1 ? '1 unit needs orders' : `${needing.length} units need orders`,
      // The label already says to fix it; the sub says what is wrong, in one sentence.
      sub: (next.kind === 'unit' ? next.fix ?? (next.healed ? `${itemName({ kind: 'Unit', unit: view.units.find((u) => u.id === next.id)?.kind ?? 'Spearman' }, view.players.find((p) => p.id === view.me)?.faction)}: healed to full, needs orders` : next.released ? `${itemName({ kind: 'Unit', unit: view.units.find((u) => u.id === next.id)?.kind ?? 'Spearman' }, view.players.find((p) => p.id === view.me)?.faction)}: ${next.released} is secure, needs orders` : undefined) : next.label) ?? 'Next decision', onClick: goToPending, kind: 'todo' };
  } else if (nextCity && next?.kind === 'city' && next.asks) {
    cta = { label: 'Answer governor', sub: `${nextCity.name} · ${itemName(FORGE, view.players.find((p) => p.id === view.me)?.faction)}`, onClick: goToPending, kind: 'todo' };
  } else if (nextCity) {
    cta = {
      label: 'Choose production',
      sub: next?.kind === 'city' && next.refused ? `${nextCity.name} · ${next.refused}`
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
  } else if (next?.kind === 'mission') {
    cta = { label: 'Choose a mission', sub: 'You can stop it later', onClick: goToPending, kind: 'todo' };
  } else if (next?.kind === 'research') {
    cta = { label: report?.events[seat]?.some((e) => e.type === 'ResearchQueueAdvanced' && e.player === view.me && e.next === null) ? 'Research queue finished: choose next' : 'Choose research', sub: 'Open technologies', onClick: goToPending, kind: 'todo' };
  } else {
    const solo = !remote && humans.length === 1;
    cta = { label: solo ? 'End turn' : 'Ready', sub: solo ? 'Resolve the turn' : 'End planning for this seat', onClick: readyAndPass, kind: 'ready' };
  }

  // Beside the race, a This Turn with nothing in it (no report link, order, seat or review) is only a heading over
  // "0 orders": it hides (sidebar.css also waits for no siege or air card) until it has something to show.
  const quiet = eliminated
    ? !remote && !report && !railList
    : !showOrders && !!race && !railList && !report && !remote && humans.length <= 1 && !bankruptcy && !wounded.length && !preReadyWarnings.length && seatOrders.length + automated.length === 0;
  const details = eliminated ? (
    <div id="turn-details" className={`turn-details${quiet ? ' quiet' : ''}`}>
      <PanelHead title={remote ? 'Room Progress' : 'Observing'} sub={report ? <LastTurnButton /> : undefined} />
      <div ref={body} className={`turn-body${bodyScrolls ? ' scrolls' : ''}`}>
        {remote && net && <OnlineSeats />}
      </div>
    </div>
  ) : <div id="turn-details" className={`turn-details${quiet ? ' quiet' : ''}`}>
      {/* Once a turn has resolved, the subtitle line becomes the way back to its report. */}
      <PanelHead title="This Turn" sub={report && !railList ? <LastTurnButton /> : race || railList ? undefined : remote ? 'Every seat plans at once' : 'Plan, then end the turn'} />
      {!railList && <UrgentNews />}
      {/* Everything that grows (seats, cities, orders, reviews) scrolls in this body on desktop, so
          the turn's primary action below stays pinned in view (styles.css, "Seats, orders"). */}
      <div ref={body} className={`turn-body${bodyScrolls ? ' scrolls' : ''}`}>
      {/* The rail's This Turn lists what the End turn check would name, each row opening its decision, then the way
          back to the last turn's report as a row of its own. */}
      {railList && decisions.length > 0 && <section className="rail-turn-pending" aria-label="Still needs you">
        <h4 className="lbl">{decisions.length === 1 ? 'Still needs you' : `${decisions.length} still need you`}</h4>
        <ul>{decisions.map((d) => <li key={`${d.kind}-${'id' in d ? d.id : 'action' in d ? d.action : ''}`}>
          <button type="button" className="rail-turn-row" disabled={!!busy || ready[seat]} onClick={() => { onDone?.(); useGame.getState().openDecision(d); }}>
            <span>{decisionRowLabel(view, d)}</span><span className="rail-turn-chev" aria-hidden="true">›</span>
          </button>
        </li>)}</ul>
      </section>}
      {railList && report && <LastTurnButton className="rail-turn-row" />}
      {railList && <UrgentNews />}
      {/* A city under attack is the turn's first concern: its card leads the body, outside the collapsed details. */}
      <SiegeAlerts />
      {!eliminated && <><ImposeAlerts view={view} /><WearyAlerts /><QueuedWars view={view} /><PreReadyAlerts view={localView} orders={seatOrders} warnings={preReadyWarnings} /></>}
      <TradeAlerts view={view} />
      <PaymentAlerts view={view} />

      <TurnMore view={view} open={!race || hostCanOpenSeat} heading={!!race} skipEmpty={railList} showOrders={showOrders} setShowOrders={setShowOrders} warnings={preReadyWarnings} />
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
  if (railList) return <div className="rail-turn-details">{countdown}{details}{observerControl}</div>;
  // Pillar 9: a rival city's card offering an attack makes that attack the one primary, so the turn's
  // call to action steps back while the card is open (a broken order still outranks it).
  const selectedCity = selection?.kind === 'city' ? view.cities.find((c) => c.id === selection.id) : undefined;
  const selectedOwnUnit = (selection?.kind === 'unit' && view.units.some((u) => u.id === selection.id && u.owner === view.me))
    || (selection?.kind === 'air' && !!view.aircraft?.some((a) => a.id === selection.id && a.owner === view.me));
  // The governor's question on the open city's build list takes Return (governorAnswer.ts).
  const askLeads = !!leadingAsk(useGame.getState());
  // On the page of the empire whose offer is next, the filled button is that offer's own Answer.
  const offerPage = inDiplomacy && next?.kind === 'diplomacy' && openEmpire !== null && next.team === openEmpire;
  const stepped = returnOwned || askLeads || offerPage || (!!selectedCity && (!!foreignCityChoice(view, selectedCity, attacker, seatOrders, errors[seat] ?? [])?.canAttack || buyIsPrimary(view, selectedCity, seatOrders, errors[seat] ?? [])) && !next?.issue)
    // A selected unit's card holds the primary while the turn's call to action is routine (turnLead.ts).
    || (selectedOwnUnit && cta.kind === 'todo' && unitCardLeads(decisions, selection, view));
  return (
    <div className="panel seatbar">
      <div className="hud-top-right">{race}</div>
      <div className="hud-bottom-right" data-overlay-slot="turn-dock">
        {!inPanel && details}
        <div className="turn-action-dock" data-testid="turn-action-dock">
          <EndTurnConfirmation onConfirm={confirmEndTurn} />
          {countdown}
          <button className={`cta ${cta.kind}${ctaStill ? ' cta-still' : ''}${next?.kind === 'diplomacy' && view.diplomacy?.calls?.some((c) => c.id === next.id) ? ' cta-call' : ''}${stepped ? ' stepped' : ''}${cta.label === 'Choose production' ? ' cta-production' : cta.sub.length > 32 || next?.kind === 'siege' || (next?.kind === 'diplomacy' && cta.kind === 'todo') ? ' cta-long' : ''}`} onClick={cta.onClick} disabled={!!busy || (view.finished && cta.kind !== 'todo') || (disconnected && cta.kind !== 'todo') || cta.disabled}>
            <span className="cta-label">{cta.label}</span>
            {cta.sub && <span className="cta-sub">
              <span><Amounts text={keepTurns(cta.sub)} />{cta.forecast && <span className="cta-forecast"> · {keepTurns(cta.forecast)}</span>}</span> {!cta.act && !touch && !returnOwned && !askLeads && ((cta.kind === 'todo' && !ready[seat]) || (cta.kind === 'ready' && !disconnected && !beside)) && <Kbd>Return</Kbd>}
            </span>}
            {cta.act && <span className="cta-act">{cta.act} {!touch && !returnOwned && !askLeads && !ready[seat] && <Kbd>Return</Kbd>}</span>}
          </button>
          {observerCanAdvance && (
            <button className="btn" onClick={resolvingToEnd ? stopResolving : resolveToEnd} disabled={!resolvingToEnd && (!!busy || disconnected)}>
              {resolvingToEnd ? 'Stop' : 'Resolve to the end'}
            </button>
          )}
          {cta.kind === 'todo' && !ready[seat] && !view.finished && !decisions.some((d) => d.kind === 'mission') && (
            <button className="ready-anyway" onClick={readyAndPass} disabled={!!busy || disconnected}>
              Ready anyway {!touch && !disconnected && <Kbd>Shift+Return</Kbd>}
            </button>
          )}
          {/* The Empire view's panel lists every decision above, so these only repeat the two buttons. */}
          {!eliminated && !inPanel && (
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
