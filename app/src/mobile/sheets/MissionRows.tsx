// This turn's missions on a phone: those under way, and one line when a mission can be begun.
import { beforeMissions, cityOf, missionsOpen, missionSummary, MISSION_ICON, readyLine, wonderToChoose } from '../../missions/model';
import { openMissions } from '../../missions/state';
import { chooseWonder } from '../../missions/MissionCard';
import { feel } from '../../feel';
import { useGame } from '../../store';
import type { PlayerView } from '../../types';
import { Icon } from '../../ui/index';
import type { Slot } from '../../missions/model';

export function MissionRows({ view, onLeave }: { view: PlayerView; onLeave(): void }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  if (!view.missions?.length || view.finished) return null;
  if (!missionsOpen(view)) return <><h3 className="m-sec">Missions</h3><p className="m-empty">{beforeMissions(view)}</p></>;
  const { active, ready } = missionSummary(view, orders);
  const row = (key: string, name: string, sub: string, slot: Slot | null, wonder?: () => void) => <li key={key}>
    <button type="button" className="m-row" data-testid={key} onClick={() => { onLeave(); if (wonder) wonder(); else { openMissions({ slot }); feel.select(); } }}>
      <span className="m-row-art m-emblem"><Icon name={MISSION_ICON} size={20} /></span>
      <span className="m-row-text"><span className="m-row-line"><b>{name}</b></span><small className={wonder ? 'm-neg' : undefined}>{sub}</small></span>
      <Icon name="ui-chevron-down" size={14} className="m-chev" />
    </button>
  </li>;
  return <>
    <h3 className="m-sec">Missions</h3>
    <ul className="m-rows">
      {active.map((n) => {
        const wonder = wonderToChoose(view, n, orders) === 'now';
        return row(`turn-mission-${n.chapter}-${n.route}`, n.text.name, `${wonder ? 'Choose the wonder' : `${n.done} of ${n.text.deeds.length} done`} · ${cityOf(view, n.view) ?? ''}`, { chapter: n.chapter, route: n.route }, wonder ? () => chooseWonder(view, n) : undefined);
      })}
      {row('turn-missions', ready.length ? readyLine(ready.length) : 'Your missions', ready.length ? 'Choose one and its city' : 'See the whole tree', null)}
    </ul>
  </>;
}
