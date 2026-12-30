import { vi } from 'vitest';

/** The next frames come at once, so whatever a render changed has been seen. A loop goes on with real ones. */
export function paintAtOnce(): void {
  const real = globalThis.requestAnimationFrame;
  let depth = 0;
  vi.stubGlobal('requestAnimationFrame', (frame: FrameRequestCallback) => {
    if (depth >= 2) return real(frame);
    depth++;
    try { frame(performance.now()); } finally { depth--; }
    return 0;
  });
}

/** Never back, not even between tests: the guard remembers the last table. */
let now = 1_000_000;
/** Every click comes well after the last change, as an unhurried player's does: the negotiating table's buttons take none
 *  for a moment after they change (`negotiation/guard.ts`). Call it before each test. */
export function deliberateClicks(): void {
  vi.spyOn(performance, 'now').mockImplementation(() => (now += 1000));
  paintAtOnce();
}
