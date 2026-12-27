// One mission in full: the painting, its history, where it can be done, the deeds with live numbers, what holds its VP,
// and one filled button. `MissionCardBody` scrolls; `MissionActions` is the foot under it.
import { useState } from 'react';
import { feel } from '../feel';
import { useGame } from '../store';
import type { Faction, PlayerView } from '../types';
import { ageName } from '../data';
import { upperFirst } from '../plural';
import { andList } from '../rivalWin';
import { cancelMission, stopMission } from './actions';
import type { MissionTreeText, PrizeText } from './catalog';
import { cityOf, lostProgress, openerOf, opensNext, stateWords, worldAge, type MissionNode, type Slot } from './model';
import { Deeds, MissionArt, PrizeArt, StateMark } from './parts';
import { pickCity } from './state';

/** Go to a city on the map, from any missions screen. */
export function showMissionCity(view: PlayerView, node: MissionNode): void {
  const city = view.cities.find((c) => c.id === node.view?.city);
  if (!city) return;
  const s = useGame.getState();
  s.set({ vpExpanded: false, diplomacyOpen: false, diplomacyTeam: null });
  s.jumpTo(city.pos, true);
  feel.select();
}

/** What it gives beside its VP, large, whether or not it is yours to win yet. */
export function PrizeRow({ prize, faction, rule = true }: { prize: PrizeText; faction: Faction; rule?: boolean }) {
  return <div className="ms-prize" data-testid="mission-prize"><PrizeArt prize={prize} faction={faction} size={56} />
    <span><b>{prize.name}</b>{rule && <small>{prize.rule}</small>}</span></div>;
}

export function MissionCardBody({ view, node, tree, mine, heading = true }: { view: PlayerView; node: MissionNode; tree: MissionTreeText; mine: boolean; heading?: boolean }) {
  const { text } = node, site = mine ? text.site : text.rival_site;
  const city = node.state === 'active' || node.state === 'scored' || node.state === 'lost' ? cityOf(view, node.view) : null;
  const words = stateWords(node, mine), next = text.why ? opensNext(tree, node) : [];
  return <div className="ms-card-body">
    <MissionArt faction={tree.faction} text={text} eager seal={84} className="big" />
    <div className="ms-card-text">
      {heading && <h3>{text.name}</h3>}
      <p className="ms-line"><b className="ms-gilt">{text.vp} VP</b><span className={`ms-state ${node.state}`}><StateMark state={node.state} />{words}</span>{city && <span>{node.state === 'lost' ? 'Last in' : ''} {city}</span>}</p>
      <p className="ms-why-text">{text.why ?? text.history}</p>
      {text.prize && <PrizeRow prize={text.prize} faction={tree.faction} />}
      <h4>Where to begin</h4>
      <ul className="ms-site">{(site.length ? site : [`any city of ${mine ? 'yours' : 'theirs'}`]).map((s) => <li key={s}>{upperFirst(s)}</li>)}</ul>
      <h4>What to do</h4>
      <Deeds words={mine ? text.deeds : text.rival_deeds} deeds={node.view?.deeds} scored={node.state === 'scored'} />
      {next.length > 0 && <p className="ms-keep">Leads to {andList(next)}.</p>}
      <p className="ms-keep">{text.held ? `Scores only while ${mine ? 'you hold' : 'they hold'} the city.` : 'Kept for good once scored.'}</p>
      {text.why && <p className="ms-history">{text.history}</p>}
    </div>
  </div>;
}

export function MissionActions({ view, node, onOpen, btn = 'btn', primary = 'btn primary' }: { view: PlayerView; node: MissionNode; onOpen(slot: Slot): void; btn?: string; primary?: string }) {
  const [asking, setAsking] = useState(false);
  const city = cityOf(view, node.view);
  if (view.finished) return node.view?.city !== undefined && city ? <button type="button" className={primary} onClick={() => showMissionCity(view, node)}>Show {city} on the map</button> : null;
  const slot = { chapter: node.chapter, route: node.route };
  if (node.order) {
    const to = node.order.city === null ? null : view.cities.find((c) => c.id === node.order!.city)?.name;
    return <div className="ms-trace" data-testid="mission-queued">
      <span><b>{to ? `${node.state === 'active' ? 'Moving to' : 'Beginning in'} ${to}` : 'Stopping'}</b><small>At turn end</small></span>
      <button type="button" className="ms-x" aria-label={`Cancel: ${node.text.name}`} onClick={() => cancelMission(node)}>×</button>
    </div>;
  }
  if (node.state === 'active') {
    const lost = lostProgress(node);
    if (asking) return <>
      <p className="ms-why warn" role="alert">{lost ? `You lose ${lost}.` : 'Nothing is done yet, so nothing is lost.'}</p>
      <div className="ms-acts"><button type="button" className={btn} onClick={() => { setAsking(false); stopMission(node); }} data-testid="mission-stop-sure">Stop it</button>
        <button type="button" className={primary} onClick={() => setAsking(false)}>Keep going</button></div>
    </>;
    return <div className="ms-acts">
      <button type="button" className={btn} onClick={() => setAsking(true)} data-testid="mission-stop">Stop</button>
      <button type="button" className={btn} onClick={() => pickCity(slot, null)} data-testid="mission-move">Move</button>
      <button type="button" className={primary} onClick={() => showMissionCity(view, node)} data-testid="mission-show">Show {city ?? 'city'}</button>
    </div>;
  }
  if (node.state === 'scored') return <button type="button" className={btn} onClick={() => showMissionCity(view, node)}>Show {city ?? 'city'} on the map</button>;
  if (node.state === 'available' || node.state === 'lost') return <button type="button" className={primary} onClick={() => { feel.select(); pickCity(slot, null); }} data-testid="mission-choose">Choose a city</button>;
  const before = worldAge(view) >= node.text.age ? openerOf(view, node) : null;
  return <div className="ms-locked">
    <p className="ms-why">{node.view?.blocker ?? `Opens when the ${ageName(node.text.age_name)} begins`}</p>
    {before && <button type="button" className={btn} onClick={() => onOpen({ chapter: before.chapter, route: before.route })}>See {before.name}</button>}
  </div>;
}
