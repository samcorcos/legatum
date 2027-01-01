// The page's part of the Empire map (`empire.ts`), an experiment: the two buttons, which never move, and the side panel, which
// slides in last. The panel follows the zoom itself, so it is moved by the map's own frame and not by a clock.
import { useEffect, useRef } from 'react';
import { useGame } from '../store';
import { decisionHex } from '../turnFlow';
import { followShare, goTo, PANEL_W, useEmpire } from './empire';
import { EmpirePanel } from './EmpirePanel';
import { useEmpirePanel } from './empirePanelShown';
import { stage, STAGES } from './empireStages';
import './empire.css';

export function EmpireView() {
  const { ready, empire } = useEmpire();
  const shown = useEmpirePanel((s) => s.shown);
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const panel = useRef<HTMLElement>(null);
  useEffect(() => followShare((e) => {
    const node = panel.current, game = node?.closest<HTMLElement>('.game');
    if (!node || !game) return;
    const k = stage(e, ...STAGES.panel);
    node.style.transform = `translate3d(${((1 - k) * (PANEL_W + 16)).toFixed(2)}px, 0, 0)`;
    node.style.visibility = k ? 'visible' : 'hidden';
    if (useEmpirePanel.getState().shown !== k > 0) useEmpirePanel.setState({ shown: k > 0 });
    // What only the 3D map needs makes room: the small map, the race under which the panel comes in, and This Turn, which is part of the panel.
    const less = 1 - stage(e, 0.5, STAGES.panel[0]);
    for (const part of game.querySelectorAll<HTMLElement>('.minimap, .right-sidebar .vp, .right-sidebar .turn-details')) {
      part.style.opacity = e ? String(less) : '';
      part.style.visibility = less ? '' : 'hidden';
    }
    // `shown`: This Turn has just been drawn again beside the turn button.
  }), [ready, shown, !!view]);
  useEffect(() => () => useEmpirePanel.setState({ shown: false }), []);
  // The turn button keeps its place over the panel's foot, however tall it is.
  useEffect(() => {
    const dock = panel.current?.closest('.game')?.querySelector<HTMLElement>('.turn-action-dock');
    if (!shown || !dock) return;
    const watch = new ResizeObserver(() => panel.current?.style.setProperty('--ep-dock', `${dock.offsetHeight}px`));
    watch.observe(dock);
    return () => watch.disconnect();
  }, [shown]);
  // A tile is picked on the close map: placing a wonder, buying a tile, aiming a unit or an aircraft.
  const picking = useGame((s) => !!s.place || !!s.air.what || s.mode !== 'normal');
  useEffect(() => {
    const s = useGame.getState(), at = decisionHex(s.views?.[s.seat], s.selection);
    if (picking && empire && at) s.jumpTo(at);
  }, [picking]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!ready || !view) return null;
  return (
    <>
      <div className="empire-switch" role="group" aria-label="Map view">
        <button type="button" aria-pressed={!empire} onClick={() => goTo(false)}>Tactical</button>
        <button type="button" aria-pressed={empire} onClick={() => goTo(true)}>Empire</button>
      </div>
      <aside ref={panel} className="empire-panel" aria-label="Your empire" style={{ width: PANEL_W }} aria-hidden={!empire}>
        {shown && <EmpirePanel view={view} />}
      </aside>
    </>
  );
}
