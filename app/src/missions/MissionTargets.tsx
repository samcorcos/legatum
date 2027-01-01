// The rival cities a mission names: whose each is, what is left to do with it, and the way there on the map.
import { feel } from '../feel';
import { useGame } from '../store';
import { empireIfMet } from '../empires';
import { upperFirst } from '../plural';
import { withThe } from '../resources';
import type { PlayerView } from '../types';
import { Icon } from '../ui/bits';
import { demandNotes, demandWords, empireOf, previewTargets, sumWords, TARGET_ICON, targetRule, targetWords, wayWords, type MissionNode } from './model';

/** Bring a city into view and open its panel. */
function showCity(view: PlayerView, id: number): void {
  const city = view.cities.find((c) => c.id === id);
  if (!city) return;
  const s = useGame.getState();
  s.set({ vpExpanded: false, diplomacyOpen: false, diplomacyTeam: null });
  s.select({ kind: 'city', id: city.id });
  s.jumpTo(city.pos, true, true);
  feel.select();
}

/** The payment a mission asks a rival for: whom, how much, and what is left to do. */
export function MissionDemandRow({ view, node }: { view: PlayerView; node: MissionNode }) {
  const d = node.view?.demand, mine = node.view?.player === view.me, begun = node.state === 'active';
  if (node.text.concession === undefined || !d) return null;
  const words = mine ? demandWords(view, d) : '', city = d.done ? undefined : d.taken?.[0] ?? d.city, stuck = mine && !d.done && city === undefined;
  const row = <>
    <Icon name={d.done ? 'ui-check' : TARGET_ICON} size={18} />
    <span><b>{upperFirst(withThe(empireIfMet(view, d.payer)))}: {sumWords(d)}</b>{words && <small className={stuck ? 'ms-no-way' : ''}>{words}</small>}</span>
  </>;
  return <>
    {!begun && <h4>Who would pay</h4>}
    <ul className="ms-targets" data-testid="mission-demand"><li className={d.done ? 'done' : ''}>{city !== undefined && view.cities.some((c) => c.id === city)
      ? <button type="button" onClick={() => showCity(view, city)} aria-label={`Show ${view.cities.find((c) => c.id === city)!.name} on the map`}>{row}<i aria-hidden="true">Show on map</i></button>
      : <div>{row}</div>}</li></ul>
    {mine && demandNotes(view, d).map((note) => <p key={note} className="ms-keep" data-testid="mission-demand-note">{note}</p>)}
    {!begun && <p className="ms-keep" data-testid="mission-provisional">This can change each turn until you begin. Then it stays.</p>}
  </>;
}

export function MissionTargets({ view, node }: { view: PlayerView; node: MissionNode }) {
  const mine = node.view?.player === view.me, begun = node.state === 'active';
  const targets = begun ? node.view?.targets ?? [] : previewTargets(node);
  // Before it begins, the reason it can name none stands beside its button.
  if (node.text.take === undefined || (!begun && !targets.length)) return null;
  if (!targets.length) return <p className="ms-keep" data-testid="mission-no-target">{mine ? 'It has no target city now.' : 'Its target is a city you do not know.'}</p>;
  const list = <ul className="ms-targets" data-testid="mission-targets">{targets.map((t) => {
    const way = mine ? wayWords(view, t) : '';
    const row = <>
      <Icon name={t.done ? 'ui-check' : TARGET_ICON} size={18} />
      <span><b>{t.name}</b><small>{empireOf(view, t.owner)}{mine && (begun || t.own || t.stand_in) ? ` · ${targetWords(t, node.text.terms, view.turn)}` : ''}{way && <> · <span className={t.way ? '' : 'ms-no-way'}>{way}</span></>}</small></span>
    </>;
    // A city you sacked is off the map: there is nothing to show.
    return <li key={t.city} className={t.done ? 'done' : ''}>{view.cities.some((c) => c.id === t.city)
      ? <button type="button" onClick={() => showCity(view, t.city)} aria-label={`Show ${t.name} on the map`} data-testid={`mission-target-${t.city}`}>{row}<i aria-hidden="true">Show on map</i></button>
      : <div data-testid={`mission-target-${t.city}`}>{row}</div>}</li>;
  })}</ul>;
  const rule = mine && begun ? targetRule(node) : null;
  return begun ? <>
    <h4>{targets.length > 1 ? 'Target cities' : 'Target city'}</h4>
    {rule && <p className="ms-keep" data-testid="mission-target-rule">{rule}</p>}
    {list}
  </> : <>
    <h4>{targets.length > 1 ? 'Target cities' : 'Target city'} if you begin now</h4>
    {list}
    <p className="ms-keep" data-testid="mission-provisional">{node.text.choose_target ? 'Choose one when you begin. Only that city counts.' : 'These can change each turn until you begin. Then they stay.'}</p>
  </>;
}
