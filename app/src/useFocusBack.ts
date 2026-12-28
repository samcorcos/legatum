// Shared by the desktop city panel and the phone city page (mobile pages can't import desktop panels).
import { useCallback, useRef } from 'react';

/** Keep it (or Escape) gives the keyboard back to the Raze button it came from. The confirm replaced that button, so the
 *  next one to mount takes the focus: put `ref` on each Raze button and call `back` when the confirm is turned down. */
export function useFocusBack() {
  const wanted = useRef(false);
  const ref = useCallback((button: HTMLButtonElement | null) => {
    if (button && wanted.current) {
      wanted.current = false;
      button.focus();
    }
  }, []);
  const back = useCallback(() => { wanted.current = true; }, []);
  return { ref, back };
}
