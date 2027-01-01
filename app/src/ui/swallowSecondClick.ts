/** How near a click a second press still belongs to it. */
const SAME_PLACE = 24;

/**
 * When a click takes its own button away or changes what stands there, the next press in the same place would land on something
 * nobody aimed at (#2428, #2421). That press does nothing, however long it is held. Keys do.
 * `every`: each press within `ms` of the last one, and not only the first.
 */
export function swallowSecondClick({ clientX, clientY }: { clientX: number; clientY: number }, { ms = 500, every = false }: { ms?: number; every?: boolean } = {}) {
  const types = ['pointerdown', 'mousedown', 'pointerup', 'pointercancel', 'mouseup', 'click'] as const;
  const stop = () => { clearTimeout(timer); types.forEach((t) => window.removeEventListener(t, swallow, true)); };
  let held = false;
  const swallow = (e: MouseEvent) => {
    // A key, or a screen reader's press.
    if (e.type === 'click' && !e.detail) return;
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
