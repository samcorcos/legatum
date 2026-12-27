// The thumb zone when nothing is selected: the turn medallion (what still needs you) and one plaque that walks to
// the next decision and becomes End turn only when nothing is left (02-spec.md, section 5).
import { connectionWord, turnHeld } from '../../connectionWords';
import { goalShortName, nextWords } from '../../decisionWords';
import { endTurn } from '../../gameOutcome';
import { feel } from '../../feel';
import { canResolveToEnd, isSeatEliminated, useGame } from '../../store';
import { nextStep, pendingDecisions, type PendingDecision } from '../../turnFlow';
import { isPaused } from '../../pause';
import { readyAndPass, requestReady } from '../../turnReady';
import { Glyph } from '../../ui/glyph';
import { useCityAlarms } from '../../ui/useCityAlarms';
import { PerspectiveMedallion } from './PlaybackBar';

/** The single action plaque beside the turn medallion, resolved from mutually exclusive turn states. */
export type CommandPlaque =
  | { kind: 'game-over'; disabled: boolean }
  | { kind: 'eliminated'; canAdvance: boolean; ready: boolean; disabled: boolean }
  | { kind: 'connection-held'; label: string }
  | { kind: 'ready'; waitingOn: number; disabled: boolean }
  | { kind: 'decision'; decision: PendingDecision; wrap: boolean; disabled: boolean }
  | { kind: 'end-turn'; solo: boolean; disabled: boolean };

export interface CommandPlaqueInput {
  finished: boolean;
  hasHistory: boolean;
  eliminated: boolean;
  canAdvance: boolean;
  ready: boolean;
  busy: boolean;
  resolvingToEnd: boolean;
  disconnected: boolean;
  net: Parameters<typeof turnHeld>[0] | null;
  waitingOn: number;
  solo: boolean;
  next: PendingDecision | null;
  wrap: boolean;
}

export function resolveCommandPlaque(i: CommandPlaqueInput): CommandPlaque {
  if (i.finished) return { kind: 'game-over', disabled: i.busy || !i.hasHistory };
  if (i.eliminated) {
    return {
      kind: 'eliminated',
      canAdvance: i.canAdvance,
      ready: i.ready,
      disabled: !i.canAdvance || i.busy || i.disconnected || i.ready || i.resolvingToEnd,
    };
  }
  if (i.net && turnHeld(i.net, !!i.next && !i.ready)) {
    return { kind: 'connection-held', label: connectionWord(i.net) };
  }
  if (i.ready) return { kind: 'ready', waitingOn: i.waitingOn, disabled: i.busy || i.disconnected };
  if (i.next) return { kind: 'decision', decision: i.next, wrap: i.wrap, disabled: i.busy };
  return { kind: 'end-turn', solo: i.solo, disabled: i.busy || i.resolvingToEnd };
}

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
  const decisions = eliminated || view.finished ? [] : pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], { humans, orders, errors, siegeSeen, airHeld, seat, report, goalDecisionSeen, selection });
  // The plaque keeps to the most urgent kind of decision; walking wraps within it (the desktop turn bar's rule).
  const { next, wrap } = nextStep(decisions, selection, view);
  const waitingOn = (net?.seats ?? []).filter((x) => x.seat !== net?.mySeat && !x.ready && view.players.find((p) => p.id === x.player)?.alive !== false).length;
  const solo = !remote && humans.length === 1;
  const clock = remote && !view.finished && net.turnSecondsLeft != null
    ? disconnected ? '—' : isPaused(net) ? 'Paused' : `${Math.floor(net.turnSecondsLeft / 60)}:${String(net.turnSecondsLeft % 60).padStart(2, '0')}` : null;

  const resolved = resolveCommandPlaque({
    finished: view.finished,
    hasHistory: !!view.history,
    eliminated,
    canAdvance,
    ready,
    busy,
    resolvingToEnd,
    disconnected,
    net,
    waitingOn,
    solo,
    next,
    wrap,
  });

  let plaque;
  switch (resolved.kind) {
    case 'game-over':
      plaque = <button type="button" className="m-fl m-next plain" disabled={resolved.disabled} onClick={() => useGame.getState().openGameReport()}>
        <span><small>Game over</small><b>Game report</b></span>
      </button>;
      break;
    case 'eliminated':
      plaque = <button type="button" className="m-fl m-next plain" disabled={resolved.disabled} onClick={readyAndPass}>
        <span><small>Observing</small><b>{resolved.canAdvance ? resolved.ready ? 'Waiting…' : 'End turn' : 'Watching'}</b></span>
      </button>;
      break;
    case 'connection-held':
      plaque = <button type="button" className="m-fl m-next plain quiet" disabled><span><b>{resolved.label}</b></span></button>;
      break;
    case 'ready':
      plaque = <button type="button" className="m-fl m-next plain quiet" disabled={resolved.disabled} onClick={() => requestReady(seat)}>
        <span><small>{isPaused(net) ? 'Game paused' : resolved.waitingOn ? `Waiting for ${resolved.waitingOn} ${resolved.waitingOn === 1 ? 'player' : 'players'}` : 'Resolving…'}</small><b>Keep planning</b></span>
      </button>;
      break;
    case 'decision': {
      const d = resolved.decision;
      const w = nextWords(view, d, d.kind === 'siege' ? alarms.find((a) => a.cityId === d.id)?.forecast.short : undefined);
      // A faction act by its name alone: "Enact Scorched Earth" was cut at 320 (#2131).
      if (d.kind === 'goal') w.what = goalShortName(d.action);
      plaque = <button type="button" className="m-fl m-next" data-advisor-target="turn-next" aria-label={`Next decision: ${w.what}`} disabled={resolved.disabled}
        onClick={() => { useGame.getState().nextDecision(resolved.wrap); feel.select(); }}>
        {w.art ? <img src={w.art} alt="" width={44} height={44} draggable={false} /> : <span className="m-next-art"><Glyph name={w.icon ?? 'mark-move'} size={22} /></span>}
        <span><small>{w.kicker}</small><b>{w.what}</b></span>
      </button>;
      break;
    }
    case 'end-turn':
      plaque = <button type="button" className="m-fl m-next plain" data-advisor-target="turn-end" disabled={resolved.disabled} onClick={readyAndPass}>
        <span><small>{resolved.solo ? 'Nothing left to do' : 'End planning'}</small><b>{resolved.solo ? 'End turn' : 'Ready'}</b></span>
      </button>;
      break;
  }
  return <div data-overlay-slot="turn-dock" data-pending-decisions={decisions.length} style={{ display: 'contents' }}>
    <button type="button" className="m-fl m-turn" aria-label={`This Turn: turn ${endTurn(view)}${decisions.length ? `, ${decisions.length} still need you` : ''}`} aria-haspopup="dialog" onClick={() => { onOpenTurn(); feel.select(); }}>
      <span><small>{clock ? <span role="timer">{clock}</span> : 'Turn'}</small><b data-testid="turn-number">{endTurn(view)}</b></span>
      {decisions.length > 0 && !ready && !view.finished && <i className="m-badge alert" aria-hidden="true">{decisions.length}</i>}
    </button>
    {plaque}
    {/* An eliminated player watching the rest of the game chooses whose eyes the map is seen through. */}
    {eliminated && spectator.unlocked && !view.finished && <PerspectiveMedallion view={view} />}
  </div>;
}
