// One guard for every negotiating table. Its buttons share one place, so a click can put another button, or another
// table, under the pointer. For a moment after any button there appears, moves or changes, and after any click on one,
// they take nothing: a double click or a repeated key can never send or answer what nobody has read.
import { useLayoutEffect, useRef, type RefObject } from 'react';

const GUARD_MS = 400;
let changedAt = -Infinity;
const settling = () => performance.now() - changedAt < GUARD_MS;
/** Whether a button of the table may act now. One that does starts the wait again. */
export function mayAct(): boolean {
  if (settling()) return false;
  changedAt = performance.now();
  return true;
}

const buttons = (table: HTMLElement) => [...table.querySelectorAll<HTMLButtonElement>('.nt-foot button')];
/** Where a button stands in the table's layout, whatever animation is playing. */
function place(el: HTMLElement): string {
  let x = 0, y = 0;
  for (let at: HTMLElement | null = el; at; at = at.offsetParent as HTMLElement | null) { x += at.offsetLeft; y += at.offsetTop; }
  return `${x},${y},${el.offsetWidth}`;
}
const meaning = (b: HTMLButtonElement) => [b.dataset.testid, b.textContent, b.disabled, place(b)].join(':');

export function useTableGuard(dialog: RefObject<HTMLDialogElement | null>) {
  const seen = useRef(''), timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  // Every render of the table: whatever changed the buttons, it is seen here.
  useLayoutEffect(() => {
    const table = dialog.current;
    if (!table) return;
    const now = buttons(table).map(meaning).join('|');
    if (now === seen.current) return;
    seen.current = now;
    changedAt = performance.now();
    for (const b of buttons(table)) b.setAttribute('aria-disabled', 'true');
    clearTimeout(timer.current);
    timer.current = setTimeout(() => { for (const b of buttons(table)) b.removeAttribute('aria-disabled'); }, GUARD_MS);
  });
  useLayoutEffect(() => {
    const table = dialog.current;
    if (!table) return;
    const click = (e: MouseEvent) => {
      const at = e.target as Element | null;
      const early = table.isConnected ? table.contains(at) && !!at?.closest('.nt-foot button') && !mayAct()
        // The table has closed: the second click of that double click was not meant for what stood behind it.
        : e.detail > 1 && settling();
      if (early) { e.preventDefault(); e.stopImmediatePropagation(); }
    };
    window.addEventListener('click', click, true);
    return () => {
      clearTimeout(timer.current);
      seen.current = '';
      changedAt = performance.now();
      setTimeout(() => window.removeEventListener('click', click, true), GUARD_MS);
    };
  }, []);
}
