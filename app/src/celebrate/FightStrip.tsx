import { useEffect, useState } from 'react';
import { create } from 'zustand';
import { useGame } from '../store';
import { useCombatFx } from '../feel';
import { observerAnimElapsedMs } from '../observer';
import { beatAt } from '../map/combatFx';
import { motionStill } from '../ui/motion';
import { useReducedMotion } from '../ui/useReducedMotion';
import { useCoarsePointer } from '../ui/useCoarsePointer';

/**
 * The playback whose fights are over. Shared, so the strip leaves in the same update that lets the story and alarms in:
 * a clock in each would show both until the slower one caught up.
 */
const useFightsOver = create<{ anim: unknown }>(() => ({ anim: null }));

/**
 * Whether your fights are playing one at a time now (the queue is live, not held, not skipped and not over): the
 * advisor stands down meanwhile, so its card never covers the strip and its Skip. False with map animations off.
 */
export function useFightsPlaying(): boolean {
  const q = useGame((s) => (s.anim?.hold ? undefined : s.anim?.plan?.queue));
  const anim = useGame((s) => s.anim);
  const still = motionStill(useReducedMotion(), useCombatFx().enabled);
  const over = useFightsOver((s) => s.anim);
  const live = !!anim && !!q && !q.skipped && !still;
  useEffect(() => {
    if (!anim || !q || !live) return;
    const left = q.end - observerAnimElapsedMs(anim, performance.now());
    // Keyed by the playback, not its plan: a playback restarted on the same plan plays its fights again.
    const timer = setTimeout(() => useFightsOver.setState({ anim }), Math.max(0, left / Math.max(0.25, anim.rate ?? 1)));
    return () => clearTimeout(timer);
  }, [anim, q, live]);
  return live && over !== anim;
}

/**
 * Whether the turn's story and alarms wait for your fights: the queue is live, or held for its sprite sheets before it starts. A
 * replay from the Losses card or the report never restarts the story: a timed card or a desktop rival notice that is up steps aside (`useReplayPlaying`).
 */
export function useStoryWaits(): boolean {
  const heldQueue = useGame((s) => !!s.anim?.hold && !!s.anim.plan?.queue && !s.anim.plan.queue.replay);
  const replay = useGame((s) => !!s.anim?.plan?.queue?.replay);
  const playing = useFightsPlaying();
  const still = motionStill(useReducedMotion(), useCombatFx().enabled);
  return !still && (heldQueue || (playing && !replay));
}

/** Whether a fight you asked to see again (the Losses card, the turn report) is playing: a timed story card and a desktop rival notice step aside for it. */
export function useReplayPlaying(): boolean {
  const replay = useGame((s) => !!s.anim?.plan?.queue?.replay);
  return useFightsPlaying() && replay;
}

/** How long after a click on Skip, and how near it, a second press is the same double click. */
const DOUBLE_MS = 500, DOUBLE_PX = 24;

/**
 * Skip leaves as it is clicked, so the second press of a double click would land on what takes its place: the report's
 * Close, a rival's portrait, the map (#2428). That press does nothing.
 */
function swallowSecondClick({ clientX, clientY }: { clientX: number; clientY: number }) {
  const types = ['pointerdown', 'mousedown', 'pointerup', 'pointercancel', 'mouseup', 'click'] as const;
  const stop = () => { clearTimeout(timer); types.forEach((t) => window.removeEventListener(t, swallow, true)); };
  let held = false;
  const swallow = (e: MouseEvent) => {
    // However long the second press is held, its click comes just after it is let go.
    if (held && (e.type === 'pointerup' || e.type === 'pointercancel')) { held = false; timer = setTimeout(stop, DOUBLE_MS); }
    if (Math.hypot(e.clientX - clientX, e.clientY - clientY) > DOUBLE_PX) return;
    if (e.type === 'pointerdown') { held = true; clearTimeout(timer); }
    e.preventDefault();
    e.stopImmediatePropagation();
    if (e.type === 'click') stop();
  };
  let timer = setTimeout(stop, DOUBLE_MS);
  types.forEach((t) => window.addEventListener(t, swallow, true));
}

/**
 * The engagement queue's playback strip (#2097 Part 2): what is hitting you, "n of m" and Skip, while your
 * fights play one at a time. Skip, Esc or a click on the map ends the queue (what is left plays at once). Nothing
 * shows with map animations off or reduced motion, where the turn plays as one moment as before.
 */
export function FightStrip({ phone = false }: { phone?: boolean }) {
  const anim = useGame((s) => s.anim);
  const live = useFightsPlaying();
  // A touch screen has no Esc key: the chip says only Skip.
  const touch = useCoarsePointer(true) || phone;
  const q = anim?.plan?.queue;
  const [beat, setBeat] = useState(-1);
  useEffect(() => {
    if (!anim || !q || !live) { setBeat(-1); return; }
    let frame = 0;
    const tick = () => {
      const t = observerAnimElapsedMs(anim, performance.now());
      setBeat(beatAt(q, t));
      if (t < q.end) frame = requestAnimationFrame(tick);
    };
    tick();
    return () => cancelAnimationFrame(frame);
  }, [anim, q, live]);
  const b = q && live ? q.beats[beat] : undefined;
  if (!q || !b) return null;
  const of = q.beats.length > 1 ? `${beat + 1} of ${q.beats.length}` : null;
  return <div className={`fight-strip${b.loss ? ' loss' : ''}${phone ? ' phone' : ''}`} role="status" data-testid="fight-strip">
    <span className="fight-strip-what">{b.label ?? 'Your fight'}</span>
    {of && <span className="fight-strip-count">{of}</span>}
    <button type="button" className="btn fight-strip-skip" onClick={(e) => { if (e.detail) swallowSecondClick(e); useGame.getState().skipFights(); }}>Skip{!touch && <> <span className="kbd">Esc</span></>}</button>
  </div>;
}
