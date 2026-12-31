// A unit's panel while the turn's fights play: its health and battle record stay as they were until its own fights are over
// (#4453), so the panel never tells the result first. Only these two figures wait. Its orders, forecasts and buttons read the new view.
import { useEffect, useReducer } from 'react';
import { useGame } from '../store';
import { useCombatFx } from '../feel';
import { fightsOver } from '../map/combatFx';
import { observerAnimElapsedMs } from '../observer';
import type { UnitView } from '../types';
import { motionStill } from './motion';
import { useReducedMotion } from './useReducedMotion';

export function useBeforeFight(unit: UnitView): Pick<UnitView, 'hp' | 'record'> {
  const anim = useGame((s) => s.anim);
  const still = motionStill(useReducedMotion(), useCombatFx().enabled);
  const [, again] = useReducer((n: number) => n + 1, 0);
  const end = !still && anim?.plan && anim.before ? fightsOver(anim.plan, unit.id) : null;
  const left = !anim || end === null ? 0 : anim.hold ? Infinity : (end - observerAnimElapsedMs(anim, performance.now())) / Math.max(0.25, anim.rate ?? 1);
  const waits = left > 0;
  useEffect(() => {
    if (!waits || left === Infinity) return;
    // A timer may fire a little early.
    const timer = setTimeout(again, left + 20);
    return () => clearTimeout(timer);
  }, [anim, unit.id, waits]); // eslint-disable-line react-hooks/exhaustive-deps -- `left` only counts down
  return (waits && anim!.before!.units.find((u) => u.id === unit.id)) || unit;
}
