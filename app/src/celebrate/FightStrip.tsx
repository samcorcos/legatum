import { useEffect, useState } from 'react';
import { useGame } from '../store';
import { useCombatFx } from '../feel';
import { observerAnimElapsedMs } from '../observer';
import { beatAt } from '../map/combatFx';
import { motionStill } from '../ui/motion';
import { useReducedMotion } from '../ui/useReducedMotion';

/**
 * The engagement queue's playback strip (#2097 Part 2): what is hitting you, "n of m" and Skip, one line while your
 * fights play one at a time. Skip, Esc or a click on the map ends the queue (what is left plays at once). Nothing
 * shows with map animations off or reduced motion, where the turn plays as one moment as before.
 */
export function FightStrip({ phone = false }: { phone?: boolean }) {
  const anim = useGame((s) => s.anim);
  const still = motionStill(useReducedMotion(), useCombatFx().enabled);
  const q = !still && !anim?.hold ? anim?.plan?.queue : undefined;
  const live = !!q && !q.skipped;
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
  if (!q || !live || beat < 0) return null;
  const b = q.beats[beat];
  const of = q.beats.length > 1 ? `${beat + 1} of ${q.beats.length}` : null;
  return <div className={`fight-strip${b.loss ? ' loss' : ''}${phone ? ' phone' : ''}`} role="status" data-testid="fight-strip">
    <span className="fight-strip-what">{b.label ?? 'Your fight'}</span>
    {of && <span className="fight-strip-count">{of}</span>}
    <button type="button" className="btn fight-strip-skip" onClick={() => useGame.getState().skipFights()}>Skip <span className="kbd">Esc</span></button>
  </div>;
}
