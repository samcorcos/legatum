import { useLayoutEffect, useRef, useState } from 'react';

/** Keep the affordance outside the scrolling content so it cannot cover an action. */
export function useScrollHint() {
  const scroll = useRef<HTMLDivElement>(null);
  const [overflow, setOverflow] = useState(false);
  useLayoutEffect(() => {
    const el = scroll.current;
    if (!el) return;
    // The hint sits under the box and shrinks it, so its own height counts as room: otherwise content that fits without
    // the hint keeps it up. A box squeezed to nothing keeps its last answer, or the hint would flip back and forth forever.
    const measure = () => setOverflow((was) => {
      if (el.clientHeight === 0) return was;
      const hint = el.parentElement?.querySelector(':scope > .unit-scroll-hint')?.getBoundingClientRect().height ?? 0;
      // Exact heights, not the rounded clientHeight, so the answer is the same with the hint up or down.
      return el.scrollHeight > el.getBoundingClientRect().height + hint + 1;
    });
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    for (const child of el.children) observer.observe(child);
    measure();
    return () => observer.disconnect();
  });
  return { scroll, overflow };
}
