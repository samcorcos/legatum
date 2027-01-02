// Choosing a mission's city over the live map: your cities, nearest to done first, each with what it would make first
// and the deeds it already has. One click on a city, here or on the map, gives it the mission; a city that can't host it
// gives its reason.
import { useEffect, useMemo, useRef } from 'react';
import { itemName } from '../data';
import { feel } from '../feel';
import { isReadOnlyObserver, useGame } from '../store';
import type { PlayerView } from '../types';
import { Icon } from '../ui/bits';
import { beginMission } from './actions';
import { missionText } from './catalog';
import { allDone, cityChoices, empireOf, wayWords, missionNode, nameDemand, nameTargets, previewTargets, TARGET_ICON, type CityChoice } from './model';
import { missionCityProjectNotice } from '../orderConflicts';
import { openMissions, stopPicking, useMissionsUi } from './state';

export function MissionPicker({ view }: { view: PlayerView }) {
  const { picking, city: pointed, tapped, keys, set } = useMissionsUi();
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const selection = useGame((s) => s.selection);
  const covered = useGame((s) => s.vpExpanded || s.techOpen);
  const readOnly = useGame(isReadOnlyObserver);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const text = picking ? missionText(faction, picking.chapter, picking.route) : null;
  const node = useMemo(() => (text ? missionNode(view, view.me, text, orders) : null), [view, text, orders]);
  const cities = useMemo(() => (node ? cityChoices(view, node, orders) : []), [view, node, orders]);
  const open = !!node && !readOnly && !view.finished && (node.state === 'available' || node.state === 'lost' || node.state === 'active');
  const list = useRef<HTMLUListElement>(null);
  const look = (id: number, clear = false) => { const pos = view.cities.find((c) => c.id === id)?.pos; if (pos) useGame.getState().jumpTo(pos, clear); };
  // The city already on it is no choice, begun this turn too.
  const isHere = (c: CityChoice) => node?.state === 'active' && c.city === node.view?.city;
  const host = cities.find((c) => !c.blocker && !isHere(c));
  const options = node?.text.choose_target && host ? previewTargets(node) : [];
  const choose = (c: CityChoice, target?: number) => {
    if (node?.text.choose_target && target === undefined && !c.blocker && !isHere(c)) return;
    look(target ?? c.city, true);
    if (!c.blocker && !isHere(c) && node && beginMission(node, c, faction, target)) { stopPicking(); return; }
    set({ city: c.city });
    feel.invalid();
    list.current?.querySelector(`[data-city="${c.city}"]`)?.scrollIntoView({ block: 'nearest' });
  };
  // A turn that ends, a page over the map or a mission that can no longer be begun puts the picker away.
  useEffect(() => { if (picking && (!open || covered)) stopPicking(); }, [picking, open, covered]);
  useEffect(() => { if (open && cities[0]) look(options[0]?.city ?? cities[0].city, true); }, [open, picking?.chapter, picking?.route]); // eslint-disable-line react-hooks/exhaustive-deps
  // Opened from the keyboard, it starts on the first city that can take it.
  useEffect(() => { if (open && keys) list.current?.querySelector<HTMLElement>('button[aria-disabled="false"]')?.focus({ preventScroll: true }); }, [open, keys, picking?.chapter, picking?.route]);
  useEffect(() => { if (!open) return; set({ live: true }); return () => set({ live: false }); }, [open, set]);
  // A city tapped on the map is the choice, not a panel to open.
  useEffect(() => {
    if (!open || tapped === null) return;
    set({ tapped: null });
    if (host && options.some((t) => t.city === tapped)) { choose(host, tapped); return; }
    const c = cities.find((x) => x.city === tapped);
    if (c) choose(c);
  }, [open, tapped]); // eslint-disable-line react-hooks/exhaustive-deps
  // Anything opened another way (the question bar's Show me, a search, an alert) is not a choice: it opens, and the picker goes away.
  useEffect(() => { if (open && selection) stopPicking(); }, [open, selection]);
  const back = () => { const slot = picking; stopPicking(); if (slot) openMissions({ slot }); feel.select(); };
  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => { if (e.key !== 'Escape' || e.defaultPrevented || document.querySelector('dialog[open], [data-game-overlay]')) return; e.preventDefault(); e.stopPropagation(); back(); };
    window.addEventListener('keydown', key, true);
    return () => window.removeEventListener('keydown', key, true);
  });
  if (!open || !node || !text) return null;
  const names = previewTargets(node), moving = node.state === 'active', fits = cities.some((c) => !c.blocker && !isHere(c));
  return <section className="ms-pick panel" aria-label={`${text.name}: choose a city`} data-testid="mission-picker">
    <header>
      <h3>{text.name}</h3>
      <p>{options.length ? `Choose one Forge city to take. ${host?.name} starts the mission.` : fits ? moving ? 'Choose its new city. The mission starts over there.' : 'Choose a city. It starts on the mission at once.' : 'No city of yours can take it now.'}</p>
      {!moving && !options.length && names.length > 0 && <p className="ms-has" data-testid="mission-names"><Icon name={TARGET_ICON} size={12} /> {nameTargets(view, names)}</p>}
      {!moving && node.view?.demand && <p className="ms-has" data-testid="mission-asks"><Icon name="ui-tally-city" size={12} /> {nameDemand(view, node.view.demand)}</p>}
    </header>
    <ul ref={list} className="ms-cities">
      {options.length && host ? options.map((t) => <li key={t.city}>
        <button type="button" aria-disabled="false" data-testid={`choose-target-${t.city}`} onPointerEnter={() => look(t.city)} onClick={() => choose(host, t.city)}>
          <span><b>{t.name}</b><small>{empireOf(view, t.owner)} · {wayWords(view, t)}</small></span><span className="ms-choose">Choose</span>
        </button>
      </li>) : cities.map((c) => {
        const here = isHere(c), no = here || !!c.blocker, has = c.blocker ? [] : text.deeds.filter((_, i) => c.deeds?.[i]?.done);
        const projectNotice = !no ? missionCityProjectNotice(view, c.city, orders, c.next, allDone(c.deeds)) : null;
        return <li key={c.city} className={`${c.city === pointed ? 'on' : ''}${no ? ' blocked' : ''}`}>
          <button type="button" data-city={c.city} aria-disabled={no} data-testid={`mission-city-${c.city}`} onClick={() => choose(c)} onPointerEnter={(e) => { if (e.pointerType === 'mouse') look(c.city); }}>
            <span><b>{c.name}</b>
              <small>{here ? 'Working on it now' : c.blocker ?? (allDone(c.deeds) ? 'All done: scores next turn' : c.next ? `First: ${itemName(c.next, faction)}` : text.wonder !== undefined && !c.deeds?.[text.wonder]?.done ? 'You start the wonder' : 'Keeps its own builds')}</small>
              {projectNotice && <small className={projectNotice.replaces ? 'ms-project-note' : 'ms-project-warn'} data-testid={`mission-city-project-${c.city}`}><Icon name="ui-alert" size={11} className="ui-mark" /> {projectNotice.text}</small>}
              {has.map((deed) => <small key={deed} className="ms-has"><Icon name="ui-check" size={12} /> {deed}</small>)}
            </span>
            {!no && <span className="ms-choose">Choose</span>}
          </button>
        </li>;
      })}
    </ul>
    <footer><button type="button" className="btn" onClick={back} data-testid="mission-back">Back to the mission</button></footer>
  </section>;
}
