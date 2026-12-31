// The page's part of the Empire map (`empire.ts`), an experiment: the two buttons, which never move, and a rough side panel that
// slides in last. The panel follows the zoom itself, so it is moved by the map's own frame and not by a clock.
import { useEffect, useRef } from 'react';
import { itemName } from '../data';
import { empireTitle, isTeamAlive, unmetTeam } from '../empires';
import { useGame } from '../store';
import { followShare, goTo, PANEL_W, useEmpire } from './empire';
import { stage, STAGES } from './empireStages';
import { mapPlayerColor } from './style';
import './empire.css';

export function EmpireView() {
  const { ready, empire } = useEmpire();
  const view = useGame((s) => s.views?.[s.seat] ?? null);
  const panel = useRef<HTMLElement>(null);
  useEffect(() => followShare((e) => {
    const node = panel.current, game = node?.closest<HTMLElement>('.game');
    if (!node || !game) return;
    const k = stage(e, ...STAGES.panel);
    node.style.transform = `translate3d(${((1 - k) * (PANEL_W + 16)).toFixed(2)}px, 0, 0)`;
    node.style.visibility = k ? 'visible' : 'hidden';
    // What only the 3D map needs makes room: the small map, and the race under which the panel comes in.
    const less = 1 - stage(e, 0.55, 0.85);
    for (const part of game.querySelectorAll<HTMLElement>('.minimap, .right-sidebar .vp')) {
      part.style.opacity = e ? String(less) : '';
      part.style.visibility = less ? '' : 'hidden';
    }
  }), [ready]);
  if (!ready || !view) return null;
  const mine = view.cities.filter((c) => c.owner === view.me).sort((a, b) => b.population - a.population);
  const others = [...new Set(view.players.map((p) => p.team))].filter((team) => team !== view.team && isTeamAlive(view, team) && !unmetTeam(view, team));
  return (
    <>
      <div className="empire-switch" role="group" aria-label="Map view">
        <button type="button" aria-pressed={!empire} onClick={() => goTo(false)}>Tactical</button>
        <button type="button" aria-pressed={empire} onClick={() => goTo(true)}>Empire</button>
      </div>
      <aside ref={panel} className="empire-panel" aria-label="Your empire" style={{ width: PANEL_W }} aria-hidden={!empire}>
        <h2>Your cities</h2>
        <ul>{mine.map((c) => {
          const next = c.detail?.production_queue?.[0];
          return <li key={c.id}><b className="empire-pop">{c.population}</b><span>{c.name}</span><small>{next ? itemName(next, view.players.find((p) => p.id === c.owner)?.faction) : 'Choose production'}</small></li>;
        })}</ul>
        <h2 className="empire-others">Other empires</h2>
        <ul className="empire-others">{others.map((team) => {
          const seat = view.players.find((p) => p.team === team)!.id, cities = view.cities.filter((c) => view.players.find((p) => p.id === c.owner)?.team === team).length;
          return <li key={team}><i style={{ background: mapPlayerColor(seat) }} /><span>{empireTitle(view, team)}</span><small>{cities === 1 ? '1 city seen' : `${cities} cities seen`}</small></li>;
        })}</ul>
      </aside>
    </>
  );
}
