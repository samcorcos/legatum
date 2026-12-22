// Ending the turn: every Ready / End turn entry point (desktop turn bar, phone shell, keys) goes through these.
import { awayPlayers } from './awayPlayers';
import { readySelected } from './commands';
import { feel } from './feel';
import { canResolveToEnd, isSeatEliminated, pendingAlarms, seatSpectator, useGame, type Seat } from './store';
import { pendingDecisions } from './turnFlow';
import { pointsAvailable, pointsKey } from './pointsAvailable';

/** Mark this browser's seat Ready. */
export function readyAndPass() {
  requestReady(useGame.getState().seat);
}

/**
 * An alarm this seat has yet to see (it waits for your fights, or behind a dialog: `alarmFlow.ts`) comes before the end
 * of the turn, or the next turn would replace it unseen (#2241): what is left of the fights plays at once and it shows.
 */
function alarmFirst(seat: Seat): boolean {
  const s = useGame.getState();
  if (seat !== s.seat || s.ready[seat] || !pendingAlarms(s).length) return false;
  s.skipFights();
  return true;
}

/** Every user-facing Ready/End Turn entry point must pass through this review gate. */
export function requestReady(seat: Seat) {
  const s = useGame.getState();
  const view = s.views?.[seat];
  if (!view || view.finished || s.busy || s.resolvingToEnd) return;
  if (s.client?.kind === 'remote' && s.net?.conn !== 'open') return;
  const spec = seatSpectator(s.spectator, seat, s.views?.length ?? 0);
  // Eliminated spectators submit no orders and must never be blocked by a viewed living empire's pending decisions.
  if (isSeatEliminated(view, spec)) {
    if (canResolveToEnd(view, s.client?.kind === 'remote' ? s.net : null, spec)) commitReady(seat);
    return;
  }
  if (alarmFirst(seat)) return;
  // Ready asks first when the turn still needs decisions, or when another player is away (their seat no
  // longer holds the turn, so it can end without them), or once for each new chance to score VP left unclaimed.
  const seatOrders = s.orders[seat] ?? [];
  const seatErrors = s.errors[seat] ?? [];
  const points = pointsKey(pointsAvailable(view, seatOrders, seatErrors));
  const newPoints = points !== '' && s.pointsFlagged[seat] !== points;
  if (!s.ready[seat] && (pendingDecisions(view, seatOrders, seatErrors, s).length || awayPlayers(s).length || newPoints)) {
    s.set({ endTurnConfirmation: { seat, view, orders: seatOrders }, ...(points ? { pointsFlagged: { ...s.pointsFlagged, [seat]: points } } : {}) });
    feel.select();
    return;
  }
  commitReady(seat);
}

export function confirmEndTurn() {
  const s = useGame.getState();
  const review = s.endTurnConfirmation;
  s.set({ endTurnConfirmation: null });
  // A seat change, new turn, or edited plan needs its own review.
  if (!review || s.views?.[review.seat] !== review.view || s.orders[review.seat] !== review.orders) return;
  commitReady(review.seat);
}

/** End the turn for this seat now, with no review (the caller has already asked). */
export function commitReady(seat: Seat) {
  const s = useGame.getState();
  const view = s.views?.[seat];
  if (!view || view.finished || s.busy || s.resolvingToEnd) return;
  if (s.client?.kind === 'remote' && s.net?.conn !== 'open') return;
  const spec = seatSpectator(s.spectator, seat, s.views?.length ?? 0);
  if (isSeatEliminated(view, spec) && !canResolveToEnd(view, s.client?.kind === 'remote' ? s.net : null, spec)) {
    return;
  }
  if (alarmFirst(seat)) return;
  if (s.client?.kind === 'remote') {
    readySelected();
    return;
  }
  void readySelected(seat);
}
