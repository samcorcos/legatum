// This turn's missions on a phone: those under way or beginning, and one line when a mission can be begun.
import { cityOf, missionSummary, MISSION_ICON } from '../../missions/model';
import { openMissions } from '../../missions/state';
import { readyLine } from '../../missions/SidebarMissions';
import { feel } from '../../feel';
import { useGame } from '../../store';
import type { PlayerView } from '../../types';
import { Icon } from '../../ui/index';
import type { Slot } from '../../missions/model';

export function MissionRows({ view, onLeave }: { view: PlayerView; onLeave(): void }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  if (!view.missions?.length || view.finished) return null;
  const { active, beginning, ready } = missionSummary(view, orders);
  const rows = [...beginning, ...active];
  const row = (key: string, name: string, sub: string, slot: Slot | null) => <li key={key}>
    <button type="button" className="m-row" data-testid={key} onClick={() => { onLeave(); openMissions({ slot }); feel.select(); }}>
      <span className="m-row-art m-emblem"><Icon name={MISSION_ICON} size={20} /></span>
      <span className="m-row-text"><span className="m-row-line"><b>{name}</b></span><small>{sub}</small></span>
      <Icon name="ui-chevron-down" size={14} className="m-chev" />
    </button>
  </li>;
  return <>
    <h3 className="m-sec">Missions</h3>
    <ul className="m-rows">
      {rows.map((n) => row(`turn-mission-${n.chapter}-${n.route}`, n.text.name,
        n.order ? (n.order.city === null ? 'Stops at turn end' : `${n.state === 'active' ? 'Moves to' : 'Begins in'} ${view.cities.find((c) => c.id === n.order!.city)?.name} at turn end`)
          : `${n.done} of ${n.text.deeds.length} done · ${cityOf(view, n.view) ?? ''}`, { chapter: n.chapter, route: n.route }))}
      {row('turn-missions', ready.length ? readyLine(ready.length) : 'Your missions', ready.length ? 'Choose one and its city' : 'See the whole tree', null)}
    </ul>
  </>;
}
