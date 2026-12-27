// The whole tree on one screen, top to bottom: three branches as columns, a row for each chapter named by the Age that
// opens it, and arrows from each mission to those it opens. A tree with a finish draws it alone in the last row. It is
// the one dark screen of the Atlas (docs/design/decisions/2026-12/27-mission-tree-goals-and-prizes.md), so that the
// paintings glow. The desktop page and the phone page draw the same tree.
import { ageName } from '../data';
import type { Faction, PlayerView } from '../types';
import { cityOf, linksInto, sameSlot, stateWords, treeRows, worldAge, type MissionNode, type Slot, type TreeLink } from './model';
import { missionPainting, type MissionTreeText } from './catalog';
import { DeedPips, MissionArt, PrizeArt, StateMark } from './parts';

/** Where a link leaves and enters its columns, in percent: a link that changes column keeps clear of the straight one. */
function ends({ from, to }: TreeLink): [number, number] {
  const centre = (route: number) => (route - 0.5) * (100 / 3), lean = 2.2 * Math.sign(to - from);
  return [centre(from) + lean, centre(to) - lean];
}

function Links({ links }: { links: TreeLink[] }) {
  // Gold is drawn last, over grey.
  const all = [...links].sort((a, b) => Number(a.done) - Number(b.done));
  return <span className="ms-links" aria-hidden="true">
    <svg viewBox="0 0 100 100" preserveAspectRatio="none">
      {all.map((l) => { const [a, b] = ends(l); return <path key={`${l.from}-${l.to}`} className={`${l.done ? 'done' : ''}${l.either ? ' either' : ''}`} d={a === b ? `M${a} 0V88` : `M${a} 0V45H${b}V88`} vectorEffect="non-scaling-stroke" />; })}
    </svg>
    {all.map((l) => <i key={`${l.from}-${l.to}`} className={l.done ? 'done' : ''} style={{ left: `${ends(l)[1]}%` }} />)}
  </span>;
}

export function MissionTree({ view, tree, rows, mine, selected, onSelect }: { view: PlayerView; tree: MissionTreeText; rows: MissionNode[][]; mine: boolean; selected: Slot | null; onSelect(slot: Slot): void }) {
  const faction: Faction = tree.faction, all = rows.flat(), drawn = treeRows(rows);
  const back = missionPainting(faction, 1, rows.length);
  return <div className={`ms-tree${drawn.length > rows.length ? ' finish' : ''}`} role="group" aria-label={tree.title} data-testid="mission-tree">
    {back && <span className="ms-back" style={{ backgroundImage: `url(${back})` }} aria-hidden="true" />}
    <div className="ms-heads"><span />{tree.branches.map((b) => <h3 key={b.name}>{b.name}</h3>)}</div>
    {drawn.map((row, i) => {
      const { age, age_name } = row[0]!.text, open = worldAge(view) >= age, last = i >= rows.length;
      return <div key={i} className={`ms-row${open ? ' open' : ''}${last ? ' last' : ''}`} role="group" aria-label={last ? 'The last mission' : `Chapter ${i + 1}, ${ageName(age_name)}`}>
        {i > 0 && <Links links={linksInto(row, all)} />}
        {!last && <span className="ms-age"><b>{age_name}{ageName(age_name) !== age_name && <span className="ms-age-word"> Age</span>}</b>{!open && <small>Not begun</small>}</span>}
        {row.map((node) => {
          const on = !!selected && sameSlot(selected, node), words = stateWords(node, mine), { prize } = node.text;
          const city = node.state === 'active' || node.state === 'scored' ? cityOf(view, node.view) : null;
          return <button key={node.route} type="button" style={{ gridColumn: `c${node.route}` }} className={`ms-node ${node.state}${node.order ? ' ordered' : ''}${on ? ' on' : ''}`} aria-pressed={on} data-testid={`mission-${node.chapter}-${node.route}`} data-state={node.state} data-at={`${i}-${node.route}`}
            aria-label={`${node.text.name}, ${node.text.vp} VP${prize ? ` and ${prize.name}` : ''}. ${[words, city].filter(Boolean).join(' in ')}`} onClick={() => onSelect({ chapter: node.chapter, route: node.route })}>
            <MissionArt faction={faction} text={node.text} seal={30} />
            <span className="ms-node-text">
              <b>{node.text.name}</b>
              <small><span className="ms-vp">{node.text.vp} VP</span> <StateMark state={node.state} />{words}{city && !node.order ? <span className="ms-in"> · {city}</span> : null}</small>
              {node.state === 'active' && <DeedPips node={node} />}
            </span>
            {prize && <span className="ms-chip" title={prize.name}><PrizeArt prize={prize} faction={faction} size={34} /></span>}
          </button>;
        })}
      </div>;
    })}
  </div>;
}
