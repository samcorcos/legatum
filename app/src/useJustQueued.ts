import { useRef } from 'react';

/**
 * True once `queued` turns on while the caller is already on screen: the player just queued the
 * order, so the ready line that replaces the clicked control should take focus. Opening a panel
 * that already shows queued orders leaves focus where the panel puts it.
 */
export function useJustQueued(queued: boolean): boolean {
  const before = useRef(queued);
  const just = useRef(false);
  if (queued !== before.current) { just.current = queued; before.current = queued; }
  return just.current;
}
