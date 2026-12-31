// Ending the turn: every Ready / End turn entry point (turn bar, console, keys) goes through these.
import { awayPlayers } from './awayPlayers';
import { readySelected } from './commands';
import { feel } from './feel';
import { shortPurchases } from './marketAlerts';
import { freshPress } from './negotiation/guard';
import { canResolveToEnd, isSeatEliminated, pendingAlarms, seatSpectator, useGame, type Seat } from './store';
import { pendingDecisions } from './turnFlow';

const PLAN_CHANGED = 'The turn or orders changed. Review them before ending the turn.';
const TOO_SOON = 'Turn didn’t end. You pressed too soon after negotiations. Try again.';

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
  // Ready asks first when the turn still needs decisions, when a market order will be cut short, or when another player is away (their seat no
  // longer holds the turn, so it can end without them).
  const seatOrders = s.orders[seat] ?? [];
  const seatErrors = s.errors[seat] ?? [];
  if (!s.ready[seat] && (pendingDecisions(view, seatOrders, seatErrors, s).length || shortPurchases(view, seatOrders, seatErrors).length || awayPlayers(s).length)) {
    s.set({ endTurnConfirmation: { seat, view, orders: seatOrders } });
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
  if (!review) return;
  if (s.views?.[review.seat] !== review.view || s.orders[review.seat] !== review.orders) {
    s.set({ error: PLAN_CHANGED });
    return;
  }
  commitReady(review.seat);
}

/** End the turn for this seat now, with no review (the caller has already asked). */
export function commitReady(seat: Seat) {
  const s = useGame.getState();
  const view = s.views?.[seat];
  if (!view || view.finished || s.busy || s.resolvingToEnd) return;
  // The one thing that can't be taken back: never with the press that has just closed a negotiating table.
  if (!freshPress()) {
    s.set({ error: TOO_SOON });
    return;
  }
  if (s.client?.kind === 'remote' && s.net?.conn !== 'open') return;
  const spec = seatSpectator(s.spectator, seat, s.views?.length ?? 0);
  if (isSeatEliminated(view, spec) && !canResolveToEnd(view, s.client?.kind === 'remote' ? s.net : null, spec)) {
    return;
  }
  if (alarmFirst(seat)) return;
  // Another seat may still be planning when this one is ready.
  if (s.error === PLAN_CHANGED || s.error === TOO_SOON) s.set({ error: null });
  if (s.client?.kind === 'remote') {
    readySelected();
    return;
  }
  void readySelected(seat);
}
