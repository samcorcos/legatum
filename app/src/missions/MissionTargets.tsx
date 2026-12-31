// The rival cities a mission names: whose each is, what is left to do with it, and the way there on the map.
import { feel } from '../feel';
import { useGame } from '../store';
import type { PlayerView } from '../types';
import { Icon } from '../ui/bits';
import { empireOf, previewTargets, TARGET_ICON, targetWords, wayWords, type MissionNode } from './model';

export function MissionTargets({ view, node }: { view: PlayerView; node: MissionNode }) {
  const mine = node.view?.player === view.me, begun = node.state === 'active';
  const targets = begun ? node.view?.targets ?? [] : previewTargets(node);
  // Before it begins, the reason it can name none stands beside its button.
  if (node.text.take === undefined || (!begun && !targets.length)) return null;
  if (!targets.length) return <p className="ms-keep" data-testid="mission-no-target">{mine ? 'It names no city now.' : 'It names a city you do not know.'}</p>;
  const show = (id: number) => {
    const city = view.cities.find((c) => c.id === id);
    if (!city) return;
    const s = useGame.getState();
    s.set({ vpExpanded: false, diplomacyOpen: false, diplomacyTeam: null });
    s.select({ kind: 'city', id: city.id });
    s.jumpTo(city.pos, true, true);
    feel.select();
  };
  const list = <ul className="ms-targets" data-testid="mission-targets">{targets.map((t) => {
    const way = mine ? wayWords(view, t) : '';
    const row = <>
      <Icon name={t.done ? 'ui-check' : TARGET_ICON} size={18} />
      <span><b>{t.name}</b><small>{empireOf(view, t.owner)}{mine && (begun || t.own || t.stand_in) ? ` · ${targetWords(t, node.text.terms, view.turn)}` : ''}</small>
        {way && <small className={t.way ? '' : 'ms-no-way'}>{way}</small>}</span>
    </>;
    // A city you sacked is off the map: there is nothing to show.
    return <li key={t.city} className={t.done ? 'done' : ''}>{view.cities.some((c) => c.id === t.city)
      ? <button type="button" onClick={() => show(t.city)} aria-label={`Show ${t.name} on the map`} data-testid={`mission-target-${t.city}`}>{row}<i aria-hidden="true">Show</i></button>
      : <div data-testid={`mission-target-${t.city}`}>{row}</div>}</li>;
  })}</ul>;
  return begun ? list : <>
    <h4>Cities it would name</h4>
    {list}
    <p className="ms-keep" data-testid="mission-provisional">These follow the game. Once you begin, they no longer change.</p>
  </>;
}
