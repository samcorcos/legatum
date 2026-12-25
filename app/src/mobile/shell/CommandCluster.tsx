// The thumb zone when nothing is selected: the turn medallion (what still needs you) and one plaque that walks to
// the next decision and becomes End turn only when nothing is left (02-spec.md, section 5).
import { connectionWord, turnHeld } from '../../connectionWords';
import { goalShortName, nextWords } from '../../decisionWords';
import { endTurn } from '../../gameOutcome';
import { feel } from '../../feel';
import { canResolveToEnd, isSeatEliminated, useGame } from '../../store';
import { nextStep, pendingDecisions } from '../../turnFlow';
import { readyAndPass, requestReady } from '../../turnReady';
import { Glyph } from '../../ui/glyph';
import { useCityAlarms } from '../../ui/useCityAlarms';
import { PerspectiveMedallion } from './PlaybackBar';

export function CommandCluster({ onOpenTurn }: { onOpenTurn: () => void }) {
  const view = useGame((s) => s.views?.[s.seat]);
  const seat = useGame((s) => s.seat);
  const spectator = useGame((s) => s.spectator);
  const humans = useGame((s) => s.humans);
  const ready = useGame((s) => !!s.ready[s.seat]);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const selection = useGame((s) => s.selection);
  const busy = useGame((s) => !!s.busy);
  const resolvingToEnd = useGame((s) => s.resolvingToEnd);
  const net = useGame((s) => (s.client?.kind === 'remote' ? s.net : null));
  const siegeSeen = useGame((s) => s.siegeSeen);
  const airHeld = useGame((s) => s.airHeld);
  const goalDecisionSeen = useGame((s) => s.goalDecisionSeen);
  const report = useGame((s) => s.report);
  const alarms = useCityAlarms();
  if (!view) return null;
  const remote = !!net;
  const disconnected = remote && net.conn !== 'open';
  const eliminated = isSeatEliminated(view, spectator);
  const canAdvance = canResolveToEnd(view, net, spectator);
  const decisions = eliminated ? [] : pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], { humans, orders, errors, siegeSeen, airHeld, seat, report, goalDecisionSeen, selection });
  // The plaque keeps to the most urgent kind of decision; walking wraps within it (the desktop turn bar's rule).
  const { next, wrap } = nextStep(decisions, selection, view);
  const waitingOn = (net?.seats ?? []).filter((x) => x.seat !== net?.mySeat && !x.ready && view.players.find((p) => p.id === x.player)?.alive !== false).length;
  const solo = !remote && humans.length === 1;
  const clock = remote && !view.finished && net.turnSecondsLeft != null
    ? disconnected ? '—' : `${Math.floor(net.turnSecondsLeft / 60)}:${String(net.turnSecondsLeft % 60).padStart(2, '0')}` : null;

  let plaque;
  if (view.finished) {
    plaque = <button type="button" className="m-fl m-next plain" disabled={busy || !view.history} onClick={() => useGame.getState().openGameReport()}>
      <span><small>Game over</small><b>Game report</b></span>
    </button>;
  } else if (eliminated) {
    plaque = <button type="button" className="m-fl m-next plain" disabled={!canAdvance || busy || disconnected || ready || resolvingToEnd} onClick={readyAndPass}>
      <span><small>Observing</small><b>{canAdvance ? ready ? 'Waiting…' : 'End turn' : 'Watching'}</b></span>
    </button>;
  } else if (net && turnHeld(net, !!next && !ready)) {
    plaque = <button type="button" className="m-fl m-next plain quiet" disabled><span><b>{connectionWord(net)}</b></span></button>;
  } else if (ready) {
    plaque = <button type="button" className="m-fl m-next plain quiet" disabled={busy} onClick={() => requestReady(seat)}>
      <span><small>{waitingOn ? `Waiting for ${waitingOn} ${waitingOn === 1 ? 'player' : 'players'}` : 'Resolving…'}</small><b>Keep planning</b></span>
    </button>;
  } else if (next) {
    const w = nextWords(view, next, next.kind === 'siege' ? alarms.find((a) => a.cityId === next.id)?.forecast.short : undefined);
    // A faction act by its name alone: "Enact Scorched Earth" was cut at 320 (#2131).
    if (next.kind === 'goal') w.what = goalShortName(next.action);
    plaque = <button type="button" className="m-fl m-next" data-advisor-target="turn-next" aria-label={`Next decision: ${w.what}`} disabled={busy}
      onClick={() => { useGame.getState().nextDecision(wrap); feel.select(); }}>
      {w.art ? <img src={w.art} alt="" width={44} height={44} draggable={false} /> : <span className="m-next-art"><Glyph name={w.icon ?? 'mark-move'} size={22} /></span>}
      <span><small>{w.kicker}</small><b>{w.what}</b></span>
    </button>;
  } else {
    plaque = <button type="button" className="m-fl m-next plain" data-advisor-target="turn-end" disabled={busy || resolvingToEnd} onClick={readyAndPass}>
      <span><small>{solo ? 'Nothing left to do' : 'End planning'}</small><b>{solo ? 'End turn' : 'Ready'}</b></span>
    </button>;
  }
  return <div data-overlay-slot="turn-dock" data-pending-decisions={decisions.length} style={{ display: 'contents' }}>
    <button type="button" className="m-fl m-turn" aria-label={`This Turn: turn ${endTurn(view)}${decisions.length ? `, ${decisions.length} still need you` : ''}`} aria-haspopup="dialog" onClick={() => { onOpenTurn(); feel.select(); }}>
      <span><small>{clock ? <span role="timer">{clock}</span> : 'Turn'}</small><b data-testid="turn-number">{endTurn(view)}</b></span>
      {decisions.length > 0 && !ready && <i className="m-badge alert" aria-hidden="true">{decisions.length}</i>}
    </button>
    {plaque}
    {/* An eliminated player watching the rest of the game chooses whose eyes the map is seen through. */}
    {eliminated && spectator.unlocked && !view.finished && <PerspectiveMedallion view={view} />}
  </div>;
}
