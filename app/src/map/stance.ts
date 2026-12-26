// How the player leans and turns the 3D table. Every number and rule of it is here: the Option drag (MapCanvas), the
// buttons (TableControls.tsx) and the normal view a game opens in.
import { create } from 'zustand';
import type { Point, Stance } from './view';

export const LEAN_MIN = 20;
export const LEAN_MAX = 90;
export const NORMAL: Stance = { lean: 50, turn: 0 };
/** North holds the view this many degrees either side, so it is easy to come back to. */
const CATCH = 6;
/** Degrees for each px of an Option drag. */
const LEAN_DRAG = 0.25, TURN_DRAG = 0.35;
/** Degrees for each press of a button. */
export const LEAN_STEP = 10, TURN_STEP = 30;

/** `stance` is null while the 3D table is not on screen. `held` is how it stood when an Option drag that still goes on began. */
export const useStance = create<{ stance: Stance | null; held?: Stance }>(() => ({ stance: null }));

/** The stance with its lean in range and its turn in -180..180, caught at north. */
export function settled(lean: number, turn: number): Stance {
  const t = ((turn + 180) % 360 + 360) % 360 - 180;
  return { lean: Math.max(LEAN_MIN, Math.min(LEAN_MAX, lean)), turn: Math.abs(t) < CATCH ? 0 : t };
}

/** The stance after an Option drag from `from` to `to` that began in `start`: down leans over the land, right turns it right. */
export function dragged(start: Stance, from: Point, to: Point): Stance {
  return settled(start.lean + (to.y - from.y) * LEAN_DRAG, start.turn - (to.x - from.x) * TURN_DRAG);
}

export const isNormal = (s: Stance) => s.lean === NORMAL.lean && s.turn === NORMAL.turn;

export function setStance(next: Stance): void {
  const { stance } = useStance.getState();
  if (stance && (stance.lean !== next.lean || stance.turn !== next.turn)) useStance.setState({ stance: next });
}
