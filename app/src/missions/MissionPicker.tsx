// Choosing a mission's city over the live map: your cities, nearest to done first, each with where its deeds would start;
// a city that can't host it gives its reason. Pointing at a row (or tapping it) shows the city on the map, and a tap on
// one of your cities on the map picks it here. A panel at the left on a computer, the foot tray on a phone.
import { useEffect, useMemo, useRef } from 'react';
import { feel } from '../feel';
import { isReadOnlyObserver, useGame } from '../store';
import type { PlayerView } from '../types';
import { beginMission } from './actions';
import { missionText } from './catalog';
import { cityChoices, lostProgress, missionNode, percentOf } from './model';
import { Deeds } from './parts';
import { openMissions, stopPicking, useMissionsUi } from './state';

export function MissionPicker({ view, phone }: { view: PlayerView; phone?: boolean }) {
  const { picking, city: chosen, set } = useMissionsUi();
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const selection = useGame((s) => s.selection);
  const covered = useGame((s) => s.vpExpanded || s.diplomacyOpen || s.techOpen);
  const readOnly = useGame(isReadOnlyObserver);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const text = picking ? missionText(faction, picking.chapter, picking.route) : null;
  const node = useMemo(() => (text ? missionNode(view, view.me, text, orders) : null), [view, text, orders]);
  const cities = useMemo(() => (node ? cityChoices(view, node, orders) : []), [view, node, orders]);
  const open = !!node && !readOnly && !view.finished && (node.state === 'available' || node.state === 'lost' || node.state === 'active');
  const list = useRef<HTMLUListElement>(null);
  const pick = cities.find((c) => c.city === chosen) ?? cities.find((c) => !c.blocker && c.city !== node?.view?.city) ?? cities[0];
  const look = (id: number, clear = false) => { const pos = view.cities.find((c) => c.id === id)?.pos; if (pos) useGame.getState().jumpTo(pos, clear); };
  const choose = (id: number) => { set({ city: id }); look(id, true); feel.select(); };
  // A turn that ends, a page over the map or a mission that can no longer be begun puts the picker away.
  useEffect(() => { if (picking && (!open || covered)) stopPicking(); }, [picking, open, covered]);
  useEffect(() => { if (open && pick) look(pick.city, true); }, [open, picking?.chapter, picking?.route]); // eslint-disable-line react-hooks/exhaustive-deps
  // A city tapped on the map is the choice, not a panel to open.
  useEffect(() => {
    if (!open || !selection) return;
    useGame.getState().select(null);
    if (selection.kind === 'city' && cities.some((c) => c.city === selection.id)) {
      set({ city: selection.id });
      list.current?.querySelector(`[data-city="${selection.id}"]`)?.scrollIntoView({ block: 'nearest' });
    }
  }, [open, selection]); // eslint-disable-line react-hooks/exhaustive-deps
  const back = () => { const slot = picking; stopPicking(); if (slot) openMissions({ slot }); feel.select(); };
  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => { if (e.key !== 'Escape' || e.defaultPrevented || document.querySelector('dialog[open], [data-game-overlay]')) return; e.preventDefault(); e.stopPropagation(); back(); };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  });
  if (!open || !node || !text) return null;
  const moving = node.state === 'active', lost = moving ? lostProgress(node) : null;
  const fits = cities.filter((c) => !c.blocker).length;
  const here = !!pick && moving && pick.city === node.view?.city;
  const go = () => { if (pick && !pick.blocker && beginMission(node, pick.city, pick.name)) stopPicking(); };
  return <section className={phone ? 'm-fl m-tray ms-pick phone' : 'ms-pick panel'} aria-label={`${text.name}: choose a city`} data-testid="mission-picker">
    <header>
      <div><h3>{text.name}</h3><p>{moving ? 'Choose its new city' : 'Choose its city'}{fits ? '' : '. None of yours fits yet.'}</p></div>
      <button type="button" className="ms-x" aria-label="Back to the mission" onClick={back}>×</button>
    </header>
    {moving && <p className="ms-why warn" role="status">Moving starts it over{lost ? `: you lose ${lost}` : ''}.</p>}
    <ul ref={list} className="ms-cities">
      {cities.map((c) => {
        const on = c.city === pick?.city, now = moving && c.city === node.view?.city;
        return <li key={c.city} className={`${on ? 'on' : ''}${c.blocker ? ' blocked' : ''}`}>
          <button type="button" data-city={c.city} aria-pressed={on} data-testid={`mission-city-${c.city}`} onClick={() => choose(c.city)} onPointerEnter={(e) => { if (e.pointerType === 'mouse') look(c.city); }}>
            <span><b>{c.name}</b><small>{now ? 'Under way here' : c.blocker ?? `Population ${c.population}`}</small></span>
            {!c.blocker && <span className="ms-start">{percentOf(now ? node.view?.deeds : c.deeds)}%</span>}
          </button>
          {on && !c.blocker && <Deeds words={text.deeds} deeds={now ? node.view?.deeds : c.deeds} whose={now ? 'your' : undefined} />}
        </li>;
      })}
    </ul>
    <footer><button type="button" className={phone ? 'm-btn pri' : 'btn primary'} disabled={!pick || !!pick.blocker || here} onClick={go} data-testid="mission-begin" data-primary-action>
      {!pick ? 'No city yet' : here ? `Already in ${pick.name}` : `${moving ? 'Move to' : 'Begin in'} ${pick.name}`}</button></footer>
  </section>;
}
