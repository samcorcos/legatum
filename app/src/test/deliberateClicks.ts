import { vi } from 'vitest';

/** Every click comes well after the last change, as an unhurried player's does: the negotiating table's buttons take none
 *  for a moment after they change (`negotiation/guard.ts`). Call it before each test. */
export function deliberateClicks(): void {
  let now = 1_000_000;
  vi.spyOn(performance, 'now').mockImplementation(() => (now += 1000));
}
