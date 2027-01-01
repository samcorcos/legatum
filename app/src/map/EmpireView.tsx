// The page's part of the Empire map (`empire.ts`), an experiment: the two buttons, which never move, and the side panel, which
// slides in last. The panel follows the zoom itself, so it is moved by the map's own frame and not by a clock.
import { useEffect, useRef } from 'react';
import { isGodView, isReadOnlyObserver, useGame } from '../store';
import { decisionHex } from '../turnFlow';
import { followShare, goTo, PANEL_W, panelWidth, setPanelWidth, useEmpire, WIDE_W } from './empire';
import { EmpirePanel } from './EmpirePanel';
import { resetPanel, useEmpirePanel, useWideFits } from './empirePanelShown';
import { stage, STAGES } from './empireStages';
import './empire.css';

/** The two map buttons stand beside the panel as far as it is out (`k`), and where the close map has them once it is gone, however wide it was. */
const placeButtons = (game: HTMLElement, k: number) => game.style.setProperty('--ep-beside', `${Math.round(PANEL_W + (panelWidth() - PANEL_W) * k)}px`);

export function EmpireView() {
  const { ready, empire } = useEmpire();
  const shown = useEmpirePanel((s) => s.shown);
  const view = useGame((s) => s.views?.[s.seat] ?? null), watching = useGame(isReadOnlyObserver);
  const panel = useRef<HTMLElement>(null), drawn = useRef(0);
  useEffect(() => followShare((e) => {
    const node = panel.current, game = node?.closest<HTMLElement>('.game');
    if (!node || !game) return;
    const k = stage(e, ...STAGES.panel);
    node.style.transform = `translate3d(${((1 - k) * (panelWidth() + 16)).toFixed(2)}px, 0, 0)`;
    node.style.visibility = k ? 'visible' : 'hidden';
    drawn.current = k;
    placeButtons(game, k);
    if (useEmpirePanel.getState().shown !== k > 0) useEmpirePanel.setState({ shown: k > 0 });
    // What only the 3D map needs makes room: the small map, the race under which the panel comes in, and This Turn, which is part of the panel.
    const less = 1 - stage(e, 0.5, STAGES.panel[0]);
    for (const part of game.querySelectorAll<HTMLElement>('.minimap, .right-sidebar .vp, .right-sidebar .turn-details')) {
      part.style.opacity = e ? String(less) : '';
      part.style.visibility = less ? '' : 'hidden';
    }
    // `shown`: This Turn has just been drawn again beside the turn button.
  }), [ready, shown, !!view]);
  // Another game starts with the panel as it first was.
  const client = useGame((s) => s.client);
  useEffect(() => () => { resetPanel(); setPanelWidth(PANEL_W); }, [client]);
  // Every column of the Cities or the Army table takes a wider panel. The map makes room as it grows, in the same frame.
  const cityOpen = useGame((s) => s.selection?.kind === 'city'), god = useGame(isGodView), fits = useWideFits(cityOpen);
  const wide = useEmpirePanel((s) => s.wide && (s.section === 'Cities' || s.section === 'Army')) && fits && !god;
  useEffect(() => {
    const from = panelWidth(), to = wide ? WIDE_W : PANEL_W, began = performance.now(), still = !shown || matchMedia('(prefers-reduced-motion: reduce)').matches;
    let frame = 0;
    const step = (t: number) => {
      const k = still ? 1 : Math.max(0, Math.min(1, (t - began) / 240)), w = Math.round(from + (to - from) * k * k * (3 - 2 * k));
      setPanelWidth(w);
      const game = panel.current?.closest<HTMLElement>('.game');
      game?.style.setProperty('--ep-w', `${w}px`);
      if (game) placeButtons(game, drawn.current);
      if (k < 1) frame = requestAnimationFrame(step);
    };
    if (from !== to) step(began);
    else panel.current?.closest<HTMLElement>('.game')?.style.setProperty('--ep-w', `${to}px`);
    return () => cancelAnimationFrame(frame);
  }, [wide, shown]);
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
      <aside ref={panel} className="empire-panel" aria-label={watching ? 'Empire' : 'Your empire'} aria-hidden={!empire}>
        {shown && <EmpirePanel view={view} />}
      </aside>
    </>
  );
}
