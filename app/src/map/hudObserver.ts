/**
 * Re-run `sample` whenever HUD panels mount, unmount, change class/style/hidden, or resize —
 * replacing permanent 250 ms polling. Coalesces bursts onto one animation frame and ignores
 * mutations on elements the callback itself repositions (such as `.map-compass`).
 */
export function observeHudLayout(
  wrap: HTMLElement,
  panelSelector: string,
  sample: () => void,
  ignoreSelector = '.map-compass',
): () => void {
  const root = wrap.closest('.game') ?? wrap;
  const observed = new Set<Element>();
  let raf = 0;

  const syncObserved = (ro: ResizeObserver | null) => {
    if (!ro) return;
    const next = new Set<Element>([wrap, ...document.querySelectorAll(panelSelector)]);
    for (const el of observed) {
      if (!next.has(el)) { ro.unobserve(el); observed.delete(el); }
    }
    for (const el of next) {
      if (!observed.has(el)) { ro.observe(el); observed.add(el); }
    }
  };

  const run = () => {
    raf = 0;
    syncObserved(ro);
    sample();
  };

  const schedule = () => {
    if (raf) return;
    if (typeof requestAnimationFrame === 'function') raf = requestAnimationFrame(run);
    else run();
  };

  const ro = typeof ResizeObserver !== 'undefined' ? new ResizeObserver(schedule) : null;
  const mo = typeof MutationObserver !== 'undefined'
    ? new MutationObserver((records) => {
      for (const rec of records) {
        const target = rec.target instanceof Element ? rec.target : rec.target.parentElement;
        if (target && ignoreSelector && target.closest(ignoreSelector)) continue;
        schedule();
        return;
      }
    })
    : null;

  const onMotionEnd = (ev: Event) => {
    const target = ev.target instanceof Element ? ev.target : null;
    if (target && ignoreSelector && target.closest(ignoreSelector)) return;
    schedule();
  };

  syncObserved(ro);
  sample();
  mo?.observe(root, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'style', 'hidden'] });
  root.addEventListener('animationend', onMotionEnd);
  root.addEventListener('animationcancel', onMotionEnd);
  root.addEventListener('transitionend', onMotionEnd);
  root.addEventListener('transitioncancel', onMotionEnd);
  window.addEventListener('resize', schedule);

  return () => {
    if (raf && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(raf);
    ro?.disconnect();
    mo?.disconnect();
    observed.clear();
    root.removeEventListener('animationend', onMotionEnd);
    root.removeEventListener('animationcancel', onMotionEnd);
    root.removeEventListener('transitionend', onMotionEnd);
    root.removeEventListener('transitioncancel', onMotionEnd);
    window.removeEventListener('resize', schedule);
  };
}

interface Box { x: number; y: number; w: number; h: number }
/** What a note on the map must keep clear of, and how wide the map is. */
export interface NoteRoom { w: number; panels: readonly Box[]; plates: readonly Box[] }
const meets = (a: Box) => (b: Box) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
export const underPanel = (note: Box, { panels }: NoteRoom) => panels.some(meets(note));

/** Where a note goes: high up and near the middle, clear of the panels and of every town's plate. On a map too full for that, only of the panels. */
export function noteSpot({ w, panels, plates }: NoteRoom, width: number, height: number): Box {
  for (const y of [72, 136, 200, 264]) for (const aside of [0, -1, 1, -2, 2]) {
    const spot = { x: Math.round((w - width) / 2 + aside * width / 2), y, w: width, h: height };
    if (spot.x >= 0 && spot.x + width <= w && ![...panels, ...plates].some(meets(spot))) return spot;
  }
  return { x: Math.round(clearMiddle(panels, w, 72, 72 + height, width) - width / 2), y: 72, w: width, h: height };
}

/** Where the middle of something `width` wide goes between `top` and `bottom`, clear of the panels: as near the middle of the map as the widest open stretch allows. */
export function clearMiddle(panels: readonly { x: number; y: number; w: number; h: number }[], w: number, top: number, bottom: number, width: number): number {
  let from = 0, best = [0, 0];
  for (const p of [...panels.filter((p) => p.y < bottom && p.y + p.h > top).sort((a, b) => a.x - b.x), { x: w, w: 0 }]) {
    if (p.x - from > best[1] - best[0]) best = [from, p.x];
    from = Math.max(from, p.x + p.w);
  }
  const [lo, hi] = [best[0] + width / 2, best[1] - width / 2];
  return lo > hi ? (lo + hi) / 2 : Math.min(Math.max(w / 2, lo), hi);
}
