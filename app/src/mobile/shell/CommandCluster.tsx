// The thumb zone when nothing is selected: the turn medallion (what still needs you) and one plaque that walks to
// the next decision and becomes End turn only when nothing is left (02-spec.md, section 5).
import { AUTOMATION_NO_CHOICE } from '../../automation';
import { itemName } from '../../data';
import { feel } from '../../feel';
import { canResolveToEnd, isSeatEliminated, useGame } from '../../store';
import { nextDecision as nextPendingDecision, pendingDecisions, type PendingDecision } from '../../turnFlow';
import { readyAndPass, requestReady } from '../../turnReady';
import type { PlayerView, UnitKind } from '../../types';
import { unitCardUrl } from '../../unitArt';
import { Icon } from '../../ui/index';
import { useCityAlarms } from '../../ui/useCityAlarms';

/** The plaque's two lines for a pending decision: a kicker and the thing itself, named as the map names it. */
export function nextWords(view: PlayerView, d: PendingDecision, alarmLine: string | undefined): { kicker: string; what: string; art?: string | null; icon?: string } {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  switch (d.kind) {
    case 'diplomacy': return { kicker: 'Next', what: view.diplomacy?.calls?.some((c) => c.id === d.id) ? 'Call to arms' : 'Answer offer', icon: 'vp' };
    case 'siege': return { kicker: alarmLine ?? 'City under attack', what: view.cities.find((c) => c.id === d.id)?.name ?? 'Your city', icon: 'ui-alert' };
    case 'treasury': return { kicker: 'Treasury runs dry', what: 'Fix treasury', icon: 'ui-alert' };
    case 'goal': return { kicker: 'Next', what: d.title, icon: 'vp' };
    case 'unit': case 'air': case 'promotion': {
      const unit = view.units.find((u) => u.id === d.id) ?? view.aircraft?.find((a) => a.id === d.id);
      const name = unit ? itemName({ kind: 'Unit', unit: unit.kind }, faction) : 'Unit';
      return { kicker: d.kind === 'promotion' ? 'Promote' : d.kind === 'unit' && d.issue ? 'Fix order' : 'Next', what: name, art: unit ? unitCardUrl(unit.kind as UnitKind, faction) : null, icon: 'mark-move' };
    }
    case 'city': return { kicker: d.label.includes(AUTOMATION_NO_CHOICE) ? 'Needs a choice' : 'Choose a build', what: view.cities.find((c) => c.id === d.id)?.name ?? 'City', icon: 'building-foundry' };
    case 'freeTechs': return { kicker: 'Next', what: 'Free technology', icon: 'milestone-six-techs' };
    case 'research': return { kicker: 'Next', what: 'Research', icon: 'milestone-six-techs' };
    default: return { kicker: 'Next', what: 'Decision' };
  }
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
  const decisions = eliminated ? [] : pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], { humans, orders, errors, siegeSeen, airHeld, seat, report, goalDecisionSeen, selection });
  // The plaque keeps to the most urgent kind of decision; walking wraps within it (the desktop turn bar's rule).
  const following = nextPendingDecision(decisions, selection);
  const wrap = !following?.issue && following?.kind !== decisions[0]?.kind;
  const next = wrap ? decisions[0] : following;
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
  } else if (ready) {
    plaque = <button type="button" className="m-fl m-next plain quiet" disabled={busy} onClick={() => requestReady(seat)}>
      <span><small>{waitingOn ? `Waiting for ${waitingOn} ${waitingOn === 1 ? 'player' : 'players'}` : 'Resolving…'}</small><b>Keep planning</b></span>
    </button>;
  } else if (next) {
    const w = nextWords(view, next, next.kind === 'siege' ? alarms.find((a) => a.cityId === next.id)?.forecast.short : undefined);
    plaque = <button type="button" className="m-fl m-next" data-advisor-target="turn-next" aria-label={`Next decision: ${w.what}`} disabled={busy || disconnected}
      onClick={() => { useGame.getState().nextDecision(wrap); feel.select(); }}>
      {w.art ? <img src={w.art} alt="" width={44} height={44} draggable={false} /> : <span className="m-next-art"><Icon name={w.icon ?? 'mark-move'} size={22} /></span>}
      <span><small>{w.kicker}</small><b>{w.what}</b></span>
    </button>;
  } else {
    plaque = <button type="button" className="m-fl m-next plain" data-advisor-target="turn-end" disabled={busy || disconnected || resolvingToEnd} onClick={readyAndPass}>
      <span><small>{solo ? 'Nothing left to do' : 'End planning'}</small><b>{solo ? 'End turn' : 'Ready'}</b></span>
    </button>;
  }
  return <div data-overlay-slot="turn-dock" data-pending-decisions={decisions.length} style={{ display: 'contents' }}>
    <button type="button" className="m-fl m-turn" aria-label={`This Turn: turn ${view.turn}${decisions.length ? `, ${decisions.length} still need you` : ''}`} aria-haspopup="dialog" onClick={() => { onOpenTurn(); feel.select(); }}>
      <span><small>{clock ? <span role="timer">{clock}</span> : 'Turn'}</small><b data-testid="turn-number">{view.turn}</b></span>
      {decisions.length > 0 && !ready && <i className="m-badge alert" aria-hidden="true">{decisions.length}</i>}
    </button>
    {plaque}
  </div>;
}
