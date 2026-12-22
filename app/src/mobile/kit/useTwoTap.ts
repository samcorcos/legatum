// A two-tap action on a phone (legatum-ui: a host's Open seat or Remove, a synced game's ×, Delete account), and the
// desktop Account window's ×: the first tap arms it, the second completes it, and it disarms by itself. A double tap
// never completes it: a second tap less than `guard` ms after arming is ignored, so a fast 80 ms double tap leaves it armed.
import { useCallback, useEffect, useRef, useState } from 'react';
import { feel } from '../../feel';

export interface TwoTap<K> {
  /** What is armed (a key such as a save's id, or `true`), or null. */
  armed: K | null;
  /** A tap on `key`: true when it completes the action (the caller then does it), false when it armed or was ignored. */
  tap: (key: K) => boolean;
  disarm: () => void;
}

export function useTwoTap<K = true>(ms = 4000, guard = 350): TwoTap<K> {
  const [armed, setArmed] = useState<K | null>(null);
  // Read and written synchronously, so two taps between renders see each other.
  const key = useRef<K | null>(null);
  const at = useRef(0);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const disarm = useCallback(() => { window.clearTimeout(timer.current); key.current = null; setArmed(null); }, []);
  const tap = useCallback((k: K) => {
    const now = performance.now();
    if (key.current !== null && Object.is(key.current, k)) {
      if (now - at.current < guard) return false;
      disarm();
      return true;
    }
    window.clearTimeout(timer.current);
    key.current = k; at.current = now; setArmed(k);
    feel.select();
    timer.current = window.setTimeout(disarm, ms);
    return false;
  }, [disarm, ms, guard]);
  return { armed, tap, disarm };
}
