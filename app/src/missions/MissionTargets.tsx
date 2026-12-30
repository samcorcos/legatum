// The rival cities a mission names: whose each is, what is left to do with it, and the way there on the map.
import { feel } from '../feel';
import { useGame } from '../store';
import type { PlayerView } from '../types';
import { Icon } from '../ui/bits';
import { empireOf, TARGET_ICON, targetWords, type MissionNode } from './model';

export function MissionTargets({ view, node }: { view: PlayerView; node: MissionNode }) {
  const targets = node.view?.targets ?? [], mine = node.view?.player === view.me;
  if (node.text.take === undefined) return null;
  if (!targets.length) return <p className="ms-keep" data-testid="mission-no-target">{mine ? 'You know no rival city it can name. Explore, and it names the first you find.' : 'It names a city you do not know.'}</p>;
  const show = (id: number) => {
    const city = view.cities.find((c) => c.id === id);
    if (!city) return;
    const s = useGame.getState();
    s.set({ vpExpanded: false, diplomacyOpen: false, diplomacyTeam: null });
    s.select({ kind: 'city', id: city.id });
    s.jumpTo(city.pos, true, true);
    feel.select();
  };
  return <ul className="ms-targets" data-testid="mission-targets">{targets.map((t) => <li key={t.city} className={t.done ? 'done' : ''}>
    <button type="button" onClick={() => show(t.city)} aria-label={`Show ${t.name} on the map`} data-testid={`mission-target-${t.city}`}>
      <Icon name={t.done ? 'ui-check' : TARGET_ICON} size={18} />
      <span><b>{t.name}</b><small>{empireOf(view, t.owner)}{mine ? ` · ${targetWords(t, node.text.terms, view.turn)}` : ''}</small></span>
      <i aria-hidden="true">Show</i>
    </button>
  </li>)}</ul>;
}
