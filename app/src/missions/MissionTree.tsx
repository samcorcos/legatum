// The whole tree, top to bottom: a row for each World Age, headed by its name, with that Age's two missions side by side.
// The lines from both meet at an "or" and go on as one to the next Age, because either mission opens it. It is as tall as
// its paintings need, and scrolls. The very last mission, what the tree builds to, stands alone and largest at the bottom;
// its line runs past its partner, because the two open together. Three looks, one meaning
// each: gilt with a check is done, bright paper is yours to act on now, dark and grey is locked. It is the one dark screen
// of the Atlas (docs/design/decisions/2026-12/27-two-missions-each-age.md).
import { ageName } from '../data';
import { Icon } from '../ui/bits';
import type { Faction, Order, PlayerView } from '../types';
import { allDone, cityOf, deedsLeft, isFinish, isYourMove, readyLine, sameSlot, standWords, wayFrom, wonderToChoose, worldAge, type MissionNode, type Slot, type Way } from './model';
import { missionPainting, type MissionTreeText } from './catalog';
import { DeedPips, MissionArt, PrizeArt, StateMark } from './parts';

const wayDown = (row: readonly MissionNode[]): Way => { const ways = row.map(wayFrom); return ways.includes('won') ? 'won' : ways.includes('open') ? 'open' : 'shut'; };
/** Two lines into one: each mission's own, then the way down, which is open once either is done. */
function Links({ row }: { row: readonly MissionNode[] }) {
  const ways = row.map(wayFrom), down = wayDown(row);
  return <span className="ms-links" aria-hidden="true">
    <svg viewBox="0 0 100 100" preserveAspectRatio="none">
      {ways.map((way, i) => ({ way, i })).sort((a, b) => Number(a.way !== 'shut') - Number(b.way !== 'shut')).map(({ way, i }) => <path key={i} className={way} d={`M${i ? 75 : 25} 0V44H50`} vectorEffect="non-scaling-stroke" />)}
      <path className={down} d="M50 44V92" vectorEffect="non-scaling-stroke" />
    </svg>
    <i className={down} /><b className={down}>or</b>
  </span>;
}

/** The Future Age's two ways: one down to its first mission, one past it to the finish. Neither waits for the other. */
const Fork = ({ way }: { way: Way }) => <><span className={`ms-fork near ${way}`} aria-hidden="true" /><span className={`ms-fork far ${way}`} aria-hidden="true" /></>;

/** Bring a mission to the middle of the tree. */
export function reveal(slot: Slot, smooth = true) {
  const still = !smooth || matchMedia('(prefers-reduced-motion: reduce)').matches;
  const button = document.querySelector<HTMLButtonElement>(`.ms-tree [data-testid="mission-${slot.chapter}-${slot.route}"]`);
  button?.scrollIntoView({ block: 'center', behavior: still ? 'auto' : 'smooth' });
  return button;
}

/**
 * What to do now in one row: each mission under way by name, one waiting for its world wonder first, then how many can
 * begin, and what the tree builds to. It suggests none of the open ones: the tree lights them all.
 */
export function TreeTodo({ view, tree, rows, orders, live = orders, onPick }: { view: PlayerView; tree: MissionTreeText; rows: MissionNode[][]; orders: readonly Order[]; live?: readonly Order[]; onPick(slot: Slot): void }) {
  const now = rows.flat().filter((n) => isYourMove(view, n, orders)), goal = rows.flat().find(isFinish)!;
  const waits = (n: MissionNode) => wonderToChoose(view, n, orders, live) === 'now', under = now.filter((n) => n.state === 'active');
  const ready = now.filter((n) => n.state !== 'active' && !n.refused), first = ready[0];
  return <div className="ms-todo" data-testid="mission-todo">
    <h3>To do now</h3>
    {now.filter((n) => n.refused && n.state !== 'active').map((n) => <button key={`${n.chapter}-${n.route}`} type="button" className="refused" title={n.text.name} onClick={() => onPick({ chapter: n.chapter, route: n.route })}><span>{standWords(view, n, true)}</span> <b>{n.text.name}</b></button>)}
    {[...under.filter(waits), ...under.filter((n) => !waits(n))].map((n) => {
      const left = (n.view?.deeds?.length ?? 0) - n.done, wonder = waits(n), done = allDone(n.view?.deeds);
      return <button key={`${n.chapter}-${n.route}`} type="button" className={wonder ? 'wonder' : ''} title={n.text.name} onClick={() => onPick({ chapter: n.chapter, route: n.route })}>
        {!done && <span>{wonder ? 'Start the wonder for' : 'Finish'}</span>} <b>{n.text.name}</b>{done ? <small>All done</small> : !wonder && left > 0 && <small>{left} to do</small>}
      </button>;
    })}
    {first && <button type="button" data-testid="mission-todo-ready" title={ready.length === 1 ? first.text.name : undefined} onClick={() => onPick({ chapter: first.chapter, route: first.route })}>
      {ready.length === 1 ? <><span>{first.state === 'lost' ? 'Begin again' : 'Begin'}</span> <b>{first.text.name}</b></> : <b>{readyLine(ready.length)}</b>}
    </button>}
    {!now.length && <p>{rows.flat().some((n) => n.order) ? 'Nothing more this turn.' : 'No mission can begin yet. Open one to see what it needs.'}</p>}
    {/* Under way, the finish is named among the first. */}
    {goal.state !== 'scored' && !under.includes(goal) && <button type="button" className="ms-goal" data-testid="mission-goal" onClick={() => onPick({ chapter: goal.chapter, route: goal.route })}>
      <MissionArt faction={tree.faction} text={goal.text} /><span><small>Building to</small> <b>{goal.text.name}</b></span>
    </button>}
  </div>;
}

export function MissionTree({ view, tree, rows, orders, live = orders, mine, selected, onSelect }: { view: PlayerView; tree: MissionTreeText; rows: MissionNode[][]; orders: readonly Order[]; live?: readonly Order[]; mine: boolean; selected: Slot | null; onSelect(slot: Slot): void }) {
  const faction: Faction = tree.faction;
  const back = missionPainting(faction, rows.length, 2);
  return <div className="ms-tree" role="group" aria-label={tree.title} data-testid="mission-tree">
    {back && <span className="ms-back" style={{ backgroundImage: `url(${back})` }} aria-hidden="true" />}
    {rows.map((row, i) => {
      const { age, age_name } = row[0]!.text, open = worldAge(view) >= age, last = i === rows.length - 1;
      return <div key={i} className={`ms-row${open ? ' open' : ''}${last ? ' last' : ''}`} role="group" aria-label={`${ageName(age_name)}: two missions${last ? ', open together' : ', either one opens the next Age’s'}`}>
        {i > 0 && <Links row={rows[i - 1]!} />}
        <h3 className="ms-age">{ageName(age_name)}{!open && <small>Not begun</small>}</h3>
        {last && <Fork way={wayDown(rows[i - 1]!)} />}
        {row.map((node) => {
          const finish = isFinish(node), on = !!selected && sameSlot(selected, node), { prize } = node.text, won = !!node.view?.prize_given, now = mine ? isYourMove(view, node, orders) : node.state === 'active';
          const words = standWords(view, node, mine, orders, live);
          const city = node.state === 'active' || node.state === 'scored' ? cityOf(view, node.view) : null;
          const left = node.state === 'active' ? deedsLeft(node, mine) : null;
          return <button key={node.route} type="button" className={`ms-node ${node.state}${now ? ' now' : ''}${node.refused && node.state !== 'active' ? ' refused' : ''}${on ? ' on' : ''}${finish ? ' finish' : ''}`} aria-pressed={on} data-testid={`mission-${node.chapter}-${node.route}`} data-state={node.state} data-at={`${finish ? i + 1 : i}-${node.route}`}
            aria-label={`${node.text.name}, ${node.text.vp} VP${won ? '' : ` and ${prize.name}`}. ${[words, city].filter(Boolean).join(' in ')}${left ? `. To do: ${left}` : ''}`} onClick={() => onSelect({ chapter: node.chapter, route: node.route })}>
            <MissionArt faction={faction} text={node.text} seal={48} />
            {node.state === 'scored' && <span className="ms-stamp"><Icon name="ui-check" size={20} /></span>}
            {/* A prize is shown only while it can still be won. */}
            {!won && <span className="ms-chip"><PrizeArt prize={prize} faction={faction} size={finish ? 56 : 42} /></span>}
            <span className="ms-node-text">
              <b>{node.text.name}</b>
              <small className="ms-gives"><span className="ms-vp">{node.text.vp} VP</span>{!won && <> + {prize.name}</>}</small>
              <small className="ms-word">{node.state !== 'scored' && <StateMark state={node.state} />}{words}{city ? <span className="ms-in"> · {city}</span> : null}</small>
              {node.state === 'active' && <DeedPips node={node} />}
              {left && <small className="ms-left">To do: {left}</small>}
            </span>
          </button>;
        })}
      </div>;
    })}
  </div>;
}
