// Figures and bars settle to their new values when a turn opens (#3653), instead of jumping.
// Nothing waits for it: the true value is in the page at once, and only what is drawn over it moves.
import { useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import { useCombatFx } from '../feel';
import { useGame } from '../store';
import { motionStill } from './motion';
import { useReducedMotion } from './useReducedMotion';
import './settle.css';

/** How long a figure rolls. The bars' transition in settle.css is the same. */
export const SETTLE_MS = 400;

type Game = ReturnType<typeof useGame.getState>;
const viewOf = (s: Game) => s.views?.[s.seat];

/**
 * While the desktop game screen is up: marks the page (`data-settle`) for the moment a new turn opens, so its bars may
 * move then and at no other time. It listens to the store, not to React, because the mark has to be there before the new
 * widths are first measured (the top bar measures itself as it commits).
 */
export function watchTurns(): () => void {
  const root = document.documentElement;
  let frame = 0, timer: ReturnType<typeof setTimeout> | undefined;
  const settle = (state: 'on' | 'still') => { cancelAnimationFrame(frame); clearTimeout(timer); root.dataset.settle = state; };
  settle('still');
  const stop = useGame.subscribe((now, before) => {
    if (now.views === before.views) return;
    const next = viewOf(now), prev = viewOf(before);
    const opened = !!next && !!prev && now.client === before.client && next.me === prev.me && next.turn === prev.turn + 1;
    if (!opened) return;
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (now.observer.active || document.hidden || motionStill(reduced, useCombatFx.getState().enabled)) { settle('still'); return; }
    settle('on');
    // Counted from the first frame, so a slow commit doesn't eat the movement.
    frame = requestAnimationFrame(() => { timer = setTimeout(() => settle('still'), SETTLE_MS + 200); });
  });
  return () => { stop(); settle('still'); delete root.dataset.settle; };
}

/** A figure that rolls to a new value. It never rolls when first shown, or between seats or games. */
export function Roll({ value, format }: { value: number; format: (n: number) => string }) {
  const ref = useRef<HTMLSpanElement>(null);
  const client = useGame((s) => s.client);
  const me = useGame((s) => viewOf(s)?.me);
  const observing = useGame((s) => s.observer.active);
  const animationsOn = useCombatFx((s) => s.enabled);
  const still = motionStill(useReducedMotion(), animationsOn) || observing;
  // `drawn` is the figure on screen, so a change during a roll carries on from there.
  const last = useRef({ client, me, drawn: value });
  const draw = useRef(format);
  useLayoutEffect(() => { draw.current = format; });
  useLayoutEffect(() => {
    const el = ref.current, from = last.current.drawn;
    const same = last.current.client === client && last.current.me === me;
    const now = last.current = { client, me, drawn: value };
    if (!el || still || !same || from === value || document.hidden) return;
    const paint = (n: number) => { now.drawn = n; el.dataset.roll = draw.current(n); };
    paint(from);
    let start: number | null = null, frame = 0;
    const step = (t: number) => {
      start ??= t;
      const part = Math.min(1, (t - start) / SETTLE_MS);
      if (part === 1) { now.drawn = value; delete el.dataset.roll; return; }
      paint(Math.round(from + (value - from) * (1 - (1 - part) ** 3)));
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => { cancelAnimationFrame(frame); delete el.dataset.roll; };
  }, [value, client, me, still]);
  return <span ref={ref} className="roll">{format(value)}</span>;
}

/** A progress bar's fill. It only ever moves forward: when the share falls (a new item, a city that grew), it starts afresh. */
export function Fill({ as: Tag = 'span', share, className, style }: { as?: 'span' | 'div' | 'i'; share: number; className?: string; style?: CSSProperties }) {
  const [seen, setSeen] = useState({ share, run: 0 });
  if (seen.share !== share) setSeen({ share, run: seen.run + (share < seen.share ? 1 : 0) });
  return <Tag key={seen.run} className={className} style={{ width: `${share * 100}%`, ...style }} />;
}
