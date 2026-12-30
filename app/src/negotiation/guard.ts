// One guard for every negotiating table. Its buttons share one place, so a click can put another button, or another
// table, under the pointer. They act only on a fresh press: one begun at least WAIT_MS after the buttons it lands on
// could first be seen. It is judged by when the player pressed, not when the game got round to it. The later clicks of a
// double click and the repeats of a held key belong to the press that began them.
import { useLayoutEffect, type RefObject } from 'react';

/** Quicker than anyone reads a new button and answers it; a double click needs no more, however slow. */
const WAIT_MS = 250;
let table: HTMLElement | null = null;
/** The buttons as last seen, and when the player could first see them so: Infinity until they are painted. */
let seen = '', shownAt = -Infinity;
/** When the pointer went down, when its run of clicks began, and when the key held now was pressed. */
let downAt = -Infinity, clicksFrom = -Infinity, keyFrom = -Infinity;
let frame = 0, timer: ReturnType<typeof setTimeout> | undefined;

const FOOT = '.nt-foot button';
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
  cancelAnimationFrame(frame); clearTimeout(timer);
  for (const b of buttons()) b.setAttribute('aria-disabled', 'true');
  frame = requestAnimationFrame(() => { frame = requestAnimationFrame(() => {
    shownAt = performance.now();
    timer = setTimeout(() => { for (const b of buttons()) b.removeAttribute('aria-disabled'); }, WAIT_MS);
  }); });
}

const fresh = (pressedAt: number, wait = WAIT_MS) => pressedAt >= shownAt + wait;
const stop = (e: Event) => { e.preventDefault(); e.stopImmediatePropagation(); };
const on = (e: Event, selector: string) => e.target instanceof Element && !!e.target.closest(selector);
/** On an open table its bottom buttons are guarded, and once it has closed, whatever stood behind it. */
const guarded = (e: Event) => !table || (table.contains(e.target as Node) && on(e, FOOT));

const pointer = (e: PointerEvent) => { downAt = e.timeStamp; };
const mouse = (e: MouseEvent) => { if (e.detail <= 1) clicksFrom = downAt; };
function click(e: MouseEvent) {
  // No count: the keyboard, judged at its key already, or a screen reader's press.
  // Behind a closed table nothing has changed places: a new click there only has to have begun once it could be seen.
  if (!guarded(e) || fresh(e.detail ? clicksFrom : e.timeStamp, table ? WAIT_MS : 0)) return;
  stop(e);
  // Ready by the look of them, but this was still the double click that changed them.
  if (table) wait();
}
function key(e: KeyboardEvent) {
  const presses = e.key === 'Enter' || e.key === ' ';
  if (e.type === 'keydown' && !e.repeat) keyFrom = e.timeStamp;
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  // Single keys answer an open table from anywhere but a field or another button.
  if (table ? !(presses || e.key.length === 1) || (!guarded(e) && on(e, 'button, a, input, textarea, select')) : !presses) return;
  if (!fresh(keyFrom) || (table && e.repeat)) stop(e);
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
