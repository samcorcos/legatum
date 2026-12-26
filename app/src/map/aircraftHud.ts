import { aircraftAsUnit } from '../airWing';
import type { UnitView } from '../types';
import { aircraftPassProgress } from './combatFxDraw';
import type { RenderInput } from './render';

/** The selected aircraft, shown over its own city unless it is out flying its strike. */
export function shownPlane({ selectedAir, view, fx }: RenderInput): UnitView | null {
  const plane = selectedAir == null ? undefined : view.aircraft?.find(a => a.id === selectedAir);
  const home = plane && view.cities.find(c => c.id === plane.city);
  if (!home || fx?.plan.shots.some(s => s.shooter === plane.id && aircraftPassProgress(s, fx.t) != null)) return null;
  return aircraftAsUnit(plane, home);
}
