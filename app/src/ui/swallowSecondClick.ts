import { useGame } from '../store';

/** How near a click a second press still belongs to it. */
const SAME_PLACE = 24;
interface Place { clientX: number; clientY: number }

/**
 * When a click takes its own button away or changes what stands there, the next press in the same place would land on something
 * nobody aimed at (#2428, #2421). That press does nothing, however long it is held. Keys do.
 * `every`: each press within `ms` of the last one, and not only the first. `unless`: the next press counts after all.
 */
export function swallowSecondClick({ clientX, clientY }: Place, { ms = 500, every = false, unless }: { ms?: number; every?: boolean; unless?: (press: MouseEvent) => boolean } = {}) {
  const types = ['pointerdown', 'mousedown', 'pointerup', 'pointercancel', 'mouseup', 'click'] as const;
  const stop = () => { clearTimeout(timer); types.forEach((t) => window.removeEventListener(t, swallow, true)); };
  let held = false;
  const swallow = (e: MouseEvent) => {
    // A key, or a screen reader's press.
    if (e.type === 'click' && !e.detail) return;
    if (!held && unless?.(e)) return stop();
    // However long the second press is held, its click comes just after it is let go.
    if (held && (e.type === 'pointerup' || e.type === 'pointercancel')) { held = false; timer = setTimeout(stop, ms); }
    if (Math.hypot(e.clientX - clientX, e.clientY - clientY) > SAME_PLACE) return;
    if (e.type === 'pointerdown') { held = true; clearTimeout(timer); }
    e.preventDefault();
    e.stopImmediatePropagation();
    if (e.type === 'click' && !every) stop();
  };
  let timer = setTimeout(stop, ms);
  types.forEach((t) => window.addEventListener(t, swallow, true));
}

const ordersNow = () => { const s = useGame.getState(); return s.orders[s.seat]; };
const nameOf = (control: Element) => control.getAttribute('aria-label') ?? control.textContent;

/**
 * For a click (in its capture phase) on a screen whose buttons give orders. If the click changes the orders, by its own handler or
 * by the form it submits, and something else then stands there, or the same button with another name, the next presses there do
 * nothing for `ms`. A control that stays as it was, such as a stepper, takes every click.
 */
export function guardOrderClick(e: Place & { detail: number; target: EventTarget }, ms: number) {
  if (!e.detail || !(e.target instanceof Element)) return;
  const place = { clientX: e.clientX, clientY: e.clientY }, control = e.target.closest('button, label') ?? e.target, name = nameOf(control), before = ordersNow();
  const off = useGame.subscribe(() => {
    if (ordersNow() === before) return;
    off();
    swallowSecondClick(place, { ms, every: true, unless: (press) => control.contains(press.target as Node) && nameOf(control) === name });
  });
  // The browser submits the form within the click.
  setTimeout(off);
}
