import { useMemo } from 'react';
import { useGame } from '../store';
import { pendingDecisions, type PendingDecision } from '../turnFlow';
import type { Order, OrderError, PlayerView } from '../types';

const NO_ORDERS: Order[] = [], NO_ERRORS: OrderError[] = [];

/** Every decision that waits for the seat on screen: what Return and the turn button go through. */
export function useDecisions(view: PlayerView): PendingDecision[] {
  const humans = useGame((s) => s.humans), all = useGame((s) => s.orders), allErrors = useGame((s) => s.errors), seat = useGame((s) => s.seat);
  const siegeSeen = useGame((s) => s.siegeSeen), forgeAsked = useGame((s) => s.forgeAsked), airHeld = useGame((s) => s.airHeld);
  const report = useGame((s) => s.report), selection = useGame((s) => s.selection);
  return useMemo(() => pendingDecisions(view, all[seat] ?? NO_ORDERS, allErrors[seat] ?? NO_ERRORS, { humans, orders: all, errors: allErrors, siegeSeen, forgeAsked, airHeld, seat, report, selection }),
    [view, humans, all, allErrors, siegeSeen, forgeAsked, airHeld, seat, report, selection]);
}
