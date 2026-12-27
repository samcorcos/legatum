// The whole tree on one screen: three branches as columns, four chapters as rows named by the Age that opens them, and
// an ink arrow from each mission to the next. The desktop page and the phone page draw the same tree.
import { ageName } from '../data';
import type { Faction, PlayerView } from '../types';
import { cityOf, sameSlot, stateWords, worldAge, type MissionNode, type Slot } from './model';
import type { MissionTreeText } from './catalog';
import { DeedPips, MissionArt, StateMark } from './parts';

export function MissionTree({ view, tree, rows, mine, selected, onSelect }: { view: PlayerView; tree: MissionTreeText; rows: MissionNode[][]; mine: boolean; selected: Slot | null; onSelect(slot: Slot): void }) {
  const faction: Faction = tree.faction;
  return <div className="ms-tree" role="group" aria-label={tree.title} data-testid="mission-tree">
    <div className="ms-heads"><span />{tree.branches.map((b) => <h3 key={b.name}>{b.name}</h3>)}</div>
    {rows.map((row, i) => {
      const age = row[0]!.text.age, open = worldAge(view) >= age;
      return <div key={i} className={`ms-row${open ? ' open' : ''}`} role="group" aria-label={`Chapter ${i + 1}, ${ageName(row[0]!.text.age_name)}`}>
        <span className="ms-age"><b>{ageName(row[0]!.text.age_name)}</b>{!open && <small>Not begun</small>}</span>
        {row.map((node) => {
          const on = !!selected && sameSlot(selected, node), words = stateWords(node, mine);
          const city = node.state === 'active' || node.state === 'scored' ? cityOf(view, node.view) : null;
          return <button key={node.route} type="button" className={`ms-node ${node.state}${node.order ? ' ordered' : ''}${on ? ' on' : ''}${i ? ' after' : ''}`} aria-pressed={on} data-testid={`mission-${node.chapter}-${node.route}`} data-state={node.state}
            aria-label={`${node.text.name}, ${node.text.vp} VP. ${[words, city].filter(Boolean).join(' in ')}`} onClick={() => onSelect({ chapter: node.chapter, route: node.route })}>
            <MissionArt faction={faction} text={node.text} seal={30} />
            <span className="ms-vp">{node.text.vp} VP</span>
            <span className="ms-node-text">
              <b>{node.text.name}</b>
              <small><StateMark state={node.state} />{words}{city && !node.order ? <span className="ms-in"> · {city}</span> : null}</small>
              {node.state === 'active' && <DeedPips node={node} />}
            </span>
          </button>;
        })}
      </div>;
    })}
  </div>;
}
