import { useEffect, useState } from 'react';

/**
 * True on a touch screen. With `any`, true when any pointer is coarse: a laptop with a trackpad and a touch screen
 * counts, so a control a finger needs (one with no keyboard alternative) stays on screen there.
 */
export function useCoarsePointer(any = false) {
  const query = any ? '(any-pointer: coarse)' : '(pointer: coarse)';
  const [coarse, setCoarse] = useState(() => globalThis.matchMedia?.(query).matches ?? false);
  useEffect(() => {
    const media = window.matchMedia(query);
    const update = () => setCoarse(media.matches);
    update();
    media.addEventListener?.('change', update);
    return () => media.removeEventListener?.('change', update);
  }, [query]);
  return coarse;
}

/** The same question once, outside React's state (a line of player text read at render). */
export function coarsePointer(): boolean {
  return !!globalThis.matchMedia?.('(pointer: coarse)').matches;
}
