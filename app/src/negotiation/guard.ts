// One guard for every negotiating table. Its buttons share one place, so a click can put another button, or another
// table, under the pointer. They act only on a fresh press: one begun at least WAIT_MS after the buttons it lands on
// could first be seen. It is judged by when the player pressed, not when the game got round to it. The later clicks of a
// double click and the repeats of a held key belong to the press that began them. It is for accidents, not for every
// sequence anyone could contrive: an offer or an answer can be cancelled until the turn ends.
import { useLayoutEffect, type RefObject } from 'react';
import { create } from 'zustand';

/** Quicker than anyone reads a new button and answers it; a double click needs no more, however slow. */
const WAIT_MS = 250;
let table: HTMLElement | null = null;
/** The buttons as last seen, and when the player could first see them so: Infinity until they are painted. */
let seen = '', shownAt = -Infinity;
/** When the pointer last went down, and when the press being made began: its first click, or the key before any repeat. */
let downAt = -Infinity, pressedAt = -Infinity;
let frame = 0, timer: ReturnType<typeof setTimeout> | undefined;

// A confirmation can open while the wait after closing a table is still running.
export const useTableWait = create<boolean>(() => false);

const FOOT = '.nt-foot button', CONTROL = 'button, a[href], summary, input, select, textarea, [role="button"]';
const buttons = () => [...(table?.querySelectorAll<HTMLButtonElement>(FOOT) ?? [])];
/** Where a button stands in the table's layout, whatever animation is playing. */
function place(el: HTMLElement): string {
  let x = 0, y = 0;
  for (let at: HTMLElement | null = el; at; at = at.offsetParent as HTMLElement | null) { x += at.offsetLeft; y += at.offsetTop; }
  return `${x},${y},${el.offsetWidth}`;
}
const meaning = (b: HTMLButtonElement) => [b.dataset.testid, b.textContent, b.disabled, place(b)].join(':');

/** Starts the wait, and shows it on the buttons. The second frame begins once the first has been painted. */
function wait() {
  shownAt = Infinity;
  useTableWait.setState(true);
  cancelAnimationFrame(frame); clearTimeout(timer);
  for (const b of buttons()) b.setAttribute('aria-disabled', 'true');
  frame = requestAnimationFrame(() => { frame = requestAnimationFrame(() => {
    shownAt = performance.now();
    timer = setTimeout(() => {
      for (const b of buttons()) b.removeAttribute('aria-disabled');
      useTableWait.setState(false);
    }, WAIT_MS);
  }); });
}

/** Whether the press being made may act on the buttons, or end the turn behind a table that has just closed. */
export const freshPress = (wait = WAIT_MS) => pressedAt >= shownAt + wait;
const stop = (e: Event) => { e.preventDefault(); e.stopImmediatePropagation(); };
const on = (e: Event, selector: string) => e.target instanceof Element && !!e.target.closest(selector);
/** Whether this press may go on. Behind a closed table a new one may at once; only ending the turn waits (`turnReady.ts`). */
const passes = (e: Event) => (table ? !(table.contains(e.target as Node) && on(e, FOOT)) || freshPress() : freshPress(0));

const pointer = (e: PointerEvent) => { downAt = e.timeStamp; };
const mouse = (e: MouseEvent) => { if (e.detail <= 1) pressedAt = downAt; };
function click(e: MouseEvent) {
  // No count: the keyboard, judged at its key already, or a screen reader's press.
  if (!e.detail) pressedAt = e.timeStamp;
  if (passes(e)) return;
  stop(e);
  // Ready by the look of them, but this was still the double click that changed them.
  if (table && e.timeStamp >= shownAt + WAIT_MS) wait();
}
function key(e: KeyboardEvent) {
  if (e.type === 'keydown' && !e.repeat) pressedAt = e.timeStamp;
  // Return to the map goes on to the next decision however slowly the closed table's place is drawn: lost, it would look broken.
  // On a control it waits, since a second press there could take back the answer just given.
  if (!table && e.key === 'Enter' && e.type === 'keydown' && !e.repeat && !on(e, CONTROL)) return;
  if ((e.key === 'Enter' || e.key === ' ') && (!passes(e) || (e.repeat && table && on(e, FOOT)))) stop(e);
}

export function useTableGuard(dialog: RefObject<HTMLDialogElement | null>) {
  useLayoutEffect(() => {
    table = dialog.current;
    // Added once for good, since adding the same listener again does nothing: they outlast the table they closed.
    window.addEventListener('pointerdown', pointer, true);
    window.addEventListener('mousedown', mouse, true);
    window.addEventListener('click', click, true);
    window.addEventListener('keydown', key, true);
    window.addEventListener('keyup', key, true);
    return () => { table = null; seen = ''; wait(); };
  }, []);
  // Every render of the table: whatever changed the buttons, it is seen here.
  useLayoutEffect(() => {
    const now = buttons().map(meaning).join('|');
    if (now === seen) return;
    seen = now;
    wait();
  });
}
