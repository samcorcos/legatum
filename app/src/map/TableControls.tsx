// The row under the minimap: the whole known map (both maps), and the 3D table's own buttons: lean, turn and back to the normal view. The numbers are in stance.ts.
import { altKeyName } from '../platform/altKey';
import { useEmpireOpen } from '../empireUnlock';
import { useGame } from '../store';
import { noteMapTaken, toggleWholeMap } from './camera';
import { useEmpire } from './empire';
import { useWholeMap } from './wholeMap';
import { isNormal, LEAN_MAX, LEAN_MIN, LEAN_STEP, NORMAL, setStance, settled, TURN_STEP, useStance } from './stance';
import type { Stance } from './view';

const ARC = 'M4.5 9.5a5 5 0 1 1 1.6 4.4', TIP = 'M4.2 5.2v4.6h4.6';

/** Shows the whole known map, then goes back. An AI vs AI match has Fit on its own bar. On the 3D map Empire does the same once it is
 *  open, so this one goes then, unless it still has to lead back from a whole map shown before. */
function WholeMapButton() {
  const on = useWholeMap((s) => s.on), open = useEmpireOpen(), ready = useEmpire((s) => s.ready);
  if (open && ready && !on) return null;
  return <button type="button" className="whole-map" data-testid="whole-map" aria-keyshortcuts="M" onClick={toggleWholeMap}
    title={on ? 'Go back to where you were.' : 'Show all the land you have explored. Press again to go back.'}>
    <span>{on ? 'Go back' : 'Whole map'}</span><kbd aria-hidden="true">M</kbd>
  </button>;
}

/** The row under the minimap. */
export function MapControls() {
  const observer = useGame((s) => s.observer.active), solid = useStance((s) => !!s.stance);
  if (observer && !solid) return null;
  return <div className="map-controls">{!observer && <WholeMapButton />}<TableControls /></div>;
}

export function TableControls() {
  const stance = useStance((s) => s.stance);
  if (!stance) return null;
  const { lean, turn } = stance, drag = `${altKeyName()}+drag`;
  // A smaller turn takes the land clockwise, as a drag to the right does.
  const go = (next: Stance) => { noteMapTaken(); setStance(next); };
  const by = (l: number, t: number) => () => go(settled(lean + l, turn + t));
  const button = (label: string, tip: string, press: () => void, off: boolean, art: React.ReactNode) => (
    <button type="button" aria-label={label} title={tip} disabled={off} onClick={press}>
      <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">{art}</svg>
    </button>
  );
  return (
    <div className="table-controls" role="group" aria-label="Turn and tilt the map" data-overlay-slot="table-controls">
      {button('Turn left', `Turn left (${drag})`, by(0, TURN_STEP), false, <><path d={ARC} /><path d={TIP} /></>)}
      {button('Turn right', `Turn right (${drag})`, by(0, -TURN_STEP), false, <g transform="matrix(-1 0 0 1 20 0)"><path d={ARC} /><path d={TIP} /></g>)}
      {button('View from above', `View from above (${drag} down)`, by(LEAN_STEP, 0), lean >= LEAN_MAX, <><path d="M10 3v9M6.5 8.5L10 12l3.5-3.5" /><path d="M4 16h12" /></>)}
      {button('View from the side', `View from the side (${drag} up)`, by(-LEAN_STEP, 0), lean <= LEAN_MIN, <><path d="M3 9h9M8.5 5.5L12 9l-3.5 3.5" /><path d="M4 16h12" /></>)}
      {!isNormal(stance) && <button type="button" className="table-reset" onClick={() => go(NORMAL)}>Reset view</button>}
    </div>
  );
}
