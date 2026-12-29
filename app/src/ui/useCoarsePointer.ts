import { useEffect, useState } from 'react';

/**
 * True on a touch screen. With `any`, true when any pointer is coarse: a laptop with a trackpad and a touch screen
 * counts, so a control a finger needs (one with no keyboard alternative) stays on screen there.
 */
export function useCoarsePointer(any = false) {
  return useMediaQuery(any ? '(any-pointer: coarse)' : '(pointer: coarse)');
}

export function useMediaQuery(query: string) {
  const [matches, setMatches] = useState(() => globalThis.matchMedia?.(query).matches ?? false);
  useEffect(() => {
    const media = globalThis.matchMedia?.(query);
    if (!media) return;
    const update = () => setMatches(media.matches);
    update();
    media.addEventListener?.('change', update);
    return () => media.removeEventListener?.('change', update);
  }, [query]);
  return matches;
}

/** The same question once, outside React's state (a line of player text read at render). */
export function coarsePointer(): boolean {
  return !!globalThis.matchMedia?.('(pointer: coarse)').matches;
}
