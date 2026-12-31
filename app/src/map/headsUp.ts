import type { PendingMark, RenderInput } from './render';

/** Orders under which a unit stays where it is, so its horse may graze on. */
const STAYS: ReadonlySet<PendingMark> = new Set(['sleep', 'heal', 'skip']);

/** Whose horses keep their heads up on the 3D map (`Board::call_units`): the unit picked, those with something to do, and everyone while a turn
 *  is worked out or played. */
export function headsUp({ view, selectedUnit, pendingMarks, hostBusy, fx }: Pick<RenderInput, 'view' | 'selectedUnit' | 'pendingMarks' | 'hostBusy' | 'fx'>): number[] {
  if (hostBusy || fx) return view.units.map((u) => u.id);
  return view.units.map((u) => u.id).filter((id) => {
    const mark = pendingMarks?.get(id);
    return id === selectedUnit || mark !== undefined && !STAYS.has(mark);
  });
}
