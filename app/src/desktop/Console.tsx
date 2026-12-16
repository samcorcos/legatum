// The console along the foot: the minimap's fixed corner, this turn's decisions as chips, and the turn block, the one
// primary on Return (docs/design/desktop-native/02-spec.md, section 5).
import type { ReactNode } from 'react';
import { calendarLabel, effectiveTurnLimit } from '../data';
import { nextWords } from '../decisionWords';
import { feel } from '../feel';
import { canResolveToEnd, isSeatEliminated, useGame } from '../store';
import { nextDecision as nextPendingDecision, pendingDecisions, type PendingDecision } from '../turnFlow';
import { readyAndPass, requestReady } from '../turnReady';
import type { PlayerView } from '../types';
import { Icon, Kbd } from '../ui/index';
import { useCityAlarms } from '../ui/useCityAlarms';

/** The turn limit joins the turn number only this close to it. */
const FINAL_TURNS = 25;
const CHIPS = 3;
const KIND: Record<PendingDecision['kind'], string> = { unit: 'Unit', air: 'Aircraft', promotion: 'Promote', city: 'Build', research: 'Research', freeTechs: 'Research', diplomacy: 'Offer', goal: 'Goal', siege: 'Under attack', treasury: 'Treasury' };
const keyOf = (d: PendingDecision) => `${d.kind}-${'id' in d ? d.id : 'action' in d ? d.action : ''}`;

/** What the turn still waits for, in the order Return walks it, and the one the turn block names. */
function useTurn(view: PlayerView) {
  const seat = useGame((s) => s.seat);
  const spectator = useGame((s) => s.spectator);
  const humans = useGame((s) => s.humans);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const selection = useGame((s) => s.selection);
  const siegeSeen = useGame((s) => s.siegeSeen);
  const airHeld = useGame((s) => s.airHeld);
  const goalDecisionSeen = useGame((s) => s.goalDecisionSeen);
  const report = useGame((s) => s.report);
  const alarms = useCityAlarms();
  const eliminated = isSeatEliminated(view, spectator);
  const decisions = eliminated ? [] : pendingDecisions(view, orders[seat] ?? [], errors[seat] ?? [], { humans, orders, errors, siegeSeen, airHeld, seat, report, goalDecisionSeen, selection });
  // The turn block keeps to the most urgent kind of decision; walking wraps within it.
  const following = nextPendingDecision(decisions, selection);
  const wrap = !following?.issue && following?.kind !== decisions[0]?.kind;
  const next = wrap ? decisions[0] : following;
  const words = (d: PendingDecision) => nextWords(view, d, d.kind === 'siege' ? alarms.find((a) => a.cityId === d.id)?.forecast.short : undefined);
  return { seat, eliminated, decisions, next, wrap, words };
}
type Turn = ReturnType<typeof useTurn>;

/** The middle of the console with nothing selected: the first decisions as chips, then the way to the full list. */
function ThisTurn({ view, turn, tools, onOpenList }: { view: PlayerView; turn: Turn; tools: ReactNode; onOpenList: () => void }) {
  const { decisions, next, words } = turn;
  const ready = useGame((s) => !!s.ready[s.seat]);
  const busy = useGame((s) => !!s.busy);
  const solo = useGame((s) => s.client?.kind !== 'remote' && s.humans.length === 1);
  const more = decisions.length - CHIPS;
  return (
    <div className="d-mid">
      <div className="d-chips" data-pending-decisions={decisions.length}>
        {decisions.slice(0, CHIPS).map((d) => {
          const w = words(d);
          // A chip says what kind of decision it is, in a word or two.
          const kind = d.kind === 'unit' && d.issue ? 'Fix order' : KIND[d.kind];
          return (
            <button key={keyOf(d)} type="button" className={`d-chip${d === next ? ' on' : ''}${d.kind === 'siege' || d.kind === 'treasury' ? ' alarm' : ''}`} disabled={busy || ready}
              onClick={() => { useGame.getState().openDecision(d); feel.select(); }}>
              {w.art ? <img src={w.art} alt="" width={40} height={40} draggable={false} /> : <span className="d-chip-art"><Icon name={w.icon ?? 'mark-move'} size={20} /></span>}
              <span><small>{kind}</small><b>{w.what}</b></span>
            </button>
          );
        })}
        {more > 0 && <button type="button" className="d-more" aria-label={`${more} more: open the list`} onClick={onOpenList}>{more} more</button>}
        {decisions.length === 0 && !view.finished && <p className="d-quiet">{ready ? 'Your turn is in.' : 'Nothing is waiting for you.'}</p>}
      </div>
      <div className="d-tools">
        {tools}
        <button type="button" className="d-link" data-testid="desk-this-turn" onClick={onOpenList}>This turn</button>
        {decisions.length > 0 && !ready && !view.finished && <button type="button" className="d-link" disabled={busy} onClick={readyAndPass}>{solo ? 'End turn' : 'Ready'} <Kbd>Shift+Return</Kbd></button>}
      </div>
    </div>
  );
}

/** The ink block at the right end: the turn's next step, or End turn when nothing is left. */
function TurnBlock({ view, turn, extra }: { view: PlayerView; turn: Turn; extra?: ReactNode }) {
  const { seat, eliminated, decisions, next, wrap, words } = turn;
  const spectator = useGame((s) => s.spectator);
  const ready = useGame((s) => !!s.ready[s.seat]);
  const busy = useGame((s) => !!s.busy);
  const resolvingToEnd = useGame((s) => s.resolvingToEnd);
  const net = useGame((s) => (s.client?.kind === 'remote' ? s.net : null));
  const solo = useGame((s) => s.client?.kind !== 'remote' && s.humans.length === 1);
  const disconnected = !!net && net.conn !== 'open';
  const canAdvance = canResolveToEnd(view, net, spectator);
  const waiting = (net?.seats ?? []).filter((x) => x.seat !== net?.mySeat && !x.ready && view.players.find((p) => p.id === x.player)?.alive !== false).map((x) => x.name);
  const clock = net && !view.finished && net.turnSecondsLeft != null
    ? disconnected ? '—' : `${Math.floor(net.turnSecondsLeft / 60)}:${String(net.turnSecondsLeft % 60).padStart(2, '0')}` : null;
  const last = effectiveTurnLimit(view.turn_limit);

  let top: ReactNode, what: string, act: () => void, target: string | undefined, disabled = busy || disconnected, label: string | undefined;
  if (view.finished) {
    top = 'Game over'; what = 'Game report'; act = () => useGame.getState().openGameReport(); disabled = busy || !view.history;
  } else if (eliminated) {
    top = 'Observing'; what = canAdvance ? ready ? 'Waiting…' : 'End turn' : 'Watching'; act = readyAndPass; disabled = disabled || !canAdvance || ready || resolvingToEnd;
  } else if (ready) {
    top = waiting.length ? `Waiting for ${waiting.join(', ')}` : 'Resolving…'; what = 'Take back'; act = () => requestReady(seat); disabled = busy;
  } else if (next) {
    const w = words(next), at = decisions.indexOf(next) + 1;
    top = <>{w.kicker === 'Next' ? `Next of ${decisions.length}` : `${w.kicker} · ${at} of ${decisions.length}`} <Kbd>Return</Kbd></>;
    what = w.what; target = 'turn-next'; label = `Next decision: ${w.what}`;
    act = () => { useGame.getState().nextDecision(wrap); feel.select(); };
  } else {
    top = <>All done <Kbd>Return</Kbd></>; what = solo ? 'End turn' : 'Ready'; target = 'turn-end'; act = readyAndPass; disabled = disabled || resolvingToEnd;
  }
  return (
    <button type="button" className={`d-turn${ready ? ' waiting' : ''}`} data-testid="desk-turn-block" data-advisor-target={target} aria-label={label} disabled={disabled} onClick={act}>
      <small className="d-turn-top">{top}</small>
      <b>{what}</b>
      <span className="d-turn-date">
        <span data-testid="turn-year">{calendarLabel(view.turn)}</span> · Turn <span data-testid="turn-number">{view.turn}</span>
        {!view.continued_after_victory && last - view.turn <= FINAL_TURNS && <span data-testid="turn-of"> of {last}</span>}
        {clock && <> · <span role="timer">{clock}</span></>}
      </span>
      {extra}
    </button>
  );
}

/** `tools` (the last report, Ping) and `turnExtra` (the training line) are still the game's own parts. */
export function Console({ view, tools, turnExtra, onOpenList }: { view: PlayerView; tools: ReactNode; turnExtra?: ReactNode; onOpenList: () => void }) {
  const turn = useTurn(view);
  return (
    <footer className="d-console d-chrome" data-overlay-slot="turn-dock">
      <div className="d-mini" aria-hidden="true" />
      <ThisTurn view={view} turn={turn} tools={tools} onOpenList={onOpenList} />
      <TurnBlock view={view} turn={turn} extra={turnExtra} />
    </footer>
  );
}
