import { act } from 'react';

/**
 * Waits until `check` stops throwing, however slow the machine: for something that must appear or go. A fixed wait suits
 * only something that must NOT happen. Each look is its own `act`, because React draws nothing until an `act` ends.
 */
export async function settled(check: () => void, timeout = 5000): Promise<void> {
  for (const end = performance.now() + timeout; ;) {
    await act(async () => { await new Promise((r) => setTimeout(r, 5)); });
    try { return check(); } catch (e) { if (performance.now() > end) throw e; }
  }
}
