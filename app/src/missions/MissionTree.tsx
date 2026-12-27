// The whole tree, top to bottom: three branches as columns, a row for each chapter named by the Age that opens it, and
// lines from each mission to those it opens. It is as tall as its paintings need, and scrolls. A tree with a finish draws
// it alone and large in the last row. Three looks, one meaning each: gilt with a check is done, bright paper is yours to
// act on now, dark and grey is locked. It is the one dark screen of the Atlas
// (docs/design/decisions/2026-12/27-mission-tree-goals-and-prizes.md). The desktop page and the phone's draw the same tree.
import { ageName } from '../data';
import { Icon } from '../ui/bits';
import type { Faction, PlayerView } from '../types';
import { cityOf, deedsLeft, isYourMove, linksInto, sameSlot, stateWords, treeRows, worldAge, type MissionNode, type Slot, type TreeLink } from './model';
import { missionPainting, type MissionTreeText } from './catalog';
import { DeedPips, MissionArt, PrizeArt, StateMark } from './parts';

const centre = (route: number) => (route - 0.5) * (100 / 3);
/** A line that changes column leaves beside the straight one, and all the lines into a mission end in one arrowhead. */
const leaves = ({ from, to }: TreeLink) => centre(from) + 2.4 * Math.sign(to - from);
const RANK = { shut: 0, open: 1, won: 2 };

function Links({ links }: { links: TreeLink[] }) {
  const all = [...links].sort((a, b) => RANK[a.way] - RANK[b.way]);
  const heads = [...new Set(all.map((l) => l.to))].map((to) => {
    const into = all.filter((l) => l.to === to), either = into.length > 1 && into[0]!.either;
    // The head shows whether the way in is open: one line is enough for "or", all of them otherwise.
    return { to, either, way: (either ? into.at(-1)! : into[0]!).way };
  });
  return <span className="ms-links" aria-hidden="true">
    <svg viewBox="0 0 100 100" preserveAspectRatio="none">
      {all.map((l) => { const a = leaves(l), b = centre(l.to); return <path key={`${l.from}-${l.to}`} className={l.way} d={a === b ? `M${a} 0V90` : `M${a} 0V50H${b}V90`} vectorEffect="non-scaling-stroke" />; })}
    </svg>
    {heads.map((h) => <i key={h.to} className={h.way} style={{ left: `${centre(h.to)}%` }} />)}
    {heads.filter((h) => h.either).map((h) => <b key={h.to} style={{ left: `${centre(h.to)}%` }}>or</b>)}
  </span>;
}

/** Bring a mission to the middle of the tree. */
export function reveal(slot: Slot, smooth = true) {
  const still = !smooth || matchMedia('(prefers-reduced-motion: reduce)').matches;
  document.querySelector(`.ms-tree [data-testid="mission-${slot.chapter}-${slot.route}"]`)?.scrollIntoView({ block: 'center', behavior: still ? 'auto' : 'smooth' });
}

/** What you can act on now, by name, and what the tree leads to. It ranks nothing: every mission open to you is listed. */
export function TreeTodo({ view, tree, rows, onPick }: { view: PlayerView; tree: MissionTreeText; rows: MissionNode[][]; onPick(slot: Slot): void }) {
  const now = rows.flat().filter((n) => !n.order && isYourMove(view, n)), drawn = treeRows(rows);
  const last = drawn.length > rows.length ? drawn.at(-1)![0]! : null;
  const todo = [...now.filter((n) => n.state !== 'active'), ...now.filter((n) => n.state === 'active')];
  return <div className="ms-todo" data-testid="mission-todo">
    <h3>To do now</h3>
    {todo.map((n) => {
      const left = (n.view?.deeds?.length ?? 0) - n.done;
      return <button key={`${n.chapter}-${n.route}`} type="button" onClick={() => onPick({ chapter: n.chapter, route: n.route })}>
        <span>{n.state === 'active' ? 'Finish' : n.state === 'lost' ? 'Begin again' : 'Begin'}</span> <b>{n.text.name}</b>{n.state === 'active' && left > 0 && <small>{left} to do</small>}
      </button>;
    })}
    {!todo.length && <p>{rows.flat().some((n) => n.order) ? 'Nothing more this turn.' : 'No mission can begin yet. Open a locked one to see what it needs.'}</p>}
    {last && last.state !== 'scored' && <button type="button" className="ms-goal" onClick={() => onPick({ chapter: last.chapter, route: last.route })}>
      <MissionArt faction={tree.faction} text={last.text} /><span><small>The last mission</small> <b>{last.text.name}</b></span>
    </button>}
  </div>;
}

export function MissionTree({ view, tree, rows, mine, selected, onSelect }: { view: PlayerView; tree: MissionTreeText; rows: MissionNode[][]; mine: boolean; selected: Slot | null; onSelect(slot: Slot): void }) {
  const faction: Faction = tree.faction, all = rows.flat(), drawn = treeRows(rows);
  const back = missionPainting(faction, 1, rows.length);
  return <div className="ms-tree" role="group" aria-label={tree.title} data-testid="mission-tree">
    {back && <span className="ms-back" style={{ backgroundImage: `url(${back})` }} aria-hidden="true" />}
    <div className="ms-heads"><span />{tree.branches.map((b) => <h3 key={b.name}>{b.name}</h3>)}</div>
    {drawn.map((row, i) => {
      const { age, age_name } = row[0]!.text, open = worldAge(view) >= age, last = i >= rows.length;
      return <div key={i} className={`ms-row${open ? ' open' : ''}${last ? ' last' : ''}`} role="group" aria-label={last ? 'The last mission' : `Chapter ${i + 1}, ${ageName(age_name)}`}>
        {i > 0 && <Links links={linksInto(row, all)} />}
        {!last && <span className="ms-age"><b>{age_name}{ageName(age_name) !== age_name && <span className="ms-age-word"> Age</span>}</b>{!open && <small>Not begun</small>}</span>}
        {row.map((node) => {
          const on = !!selected && sameSlot(selected, node), { prize } = node.text, now = mine ? isYourMove(view, node) : node.state === 'active';
          const words = node.state === 'available' && !now ? 'No city fits yet' : stateWords(node, mine);
          const city = node.state === 'active' || node.state === 'scored' ? cityOf(view, node.view) : null;
          const left = node.state === 'active' && !node.order ? deedsLeft(node, mine) : null;
          return <button key={node.route} type="button" style={{ gridColumn: `c${node.route}` }} className={`ms-node ${node.state}${now ? ' now' : ''}${on ? ' on' : ''}`} aria-pressed={on} data-testid={`mission-${node.chapter}-${node.route}`} data-state={node.state} data-at={`${i}-${node.route}`}
            aria-label={`${node.text.name}, ${node.text.vp} VP${prize ? ` and ${prize.name}` : ''}. ${[words, city].filter(Boolean).join(' in ')}${left ? `. To do: ${left}` : ''}`} onClick={() => onSelect({ chapter: node.chapter, route: node.route })}>
            <MissionArt faction={faction} text={node.text} seal={30} />
            {node.state === 'scored' && <span className="ms-stamp"><Icon name="ui-check" size={20} /></span>}
            {prize && <span className="ms-chip"><PrizeArt prize={prize} faction={faction} size={last ? 56 : 42} /></span>}
            <span className="ms-node-text">
              <b>{node.text.name}</b>
              <small className="ms-gives"><span className="ms-vp">{node.text.vp} VP</span>{prize ? ` + ${prize.name}` : ''}</small>
              <small className="ms-word">{node.state !== 'scored' && <StateMark state={node.state} />}{words}{city && !node.order ? <span className="ms-in"> · {city}</span> : null}</small>
              {node.state === 'active' && <DeedPips node={node} />}
              {left && <small className="ms-left">To do: {left}</small>}
            </span>
          </button>;
        })}
      </div>;
    })}
  </div>;
}
