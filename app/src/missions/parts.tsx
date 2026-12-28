// The pieces every missions screen draws: the painting, the deeds with their numbers, and the mark for each state.
import { FactionSeal } from '../brand/ornaments';
import { Icon } from '../ui/bits';
import type { DeedProgress, Faction } from '../types';
import { missionPainting, type MissionText } from './catalog';
import type { MissionNode, NodeState } from './model';
import './missions.css';

const n = (x: number) => x.toLocaleString('en-US');

/** The mission's painting. Until one is made: the people's seal on parchment, so it never looks broken. */
export function MissionArt({ faction, text, eager, seal = 40, className = '' }: { faction: Faction; text: MissionText; eager?: boolean; seal?: number; className?: string }) {
  const src = missionPainting(faction, text.route, text.chapter);
  return <span className={`ms-art${src ? '' : ' blank'} ${className}`} aria-hidden="true">
    {src ? <img src={src} alt="" width={768} height={512} loading={eager ? 'eager' : 'lazy'} decoding="async" draggable={false} />
      : <FactionSeal faction={faction} size={seal} color="var(--ink-2)" />}
  </span>;
}

const MARK: Partial<Record<NodeState, string>> = { scored: 'ui-check', lost: 'ui-alert' };
export function StateMark({ state, size = 12 }: { state: NodeState; size?: number }) {
  if (state === 'locked') return <svg className="ms-mark locked" width={size} height={size} viewBox="0 0 12 12" aria-hidden="true"><path d="M3.5 5V3.5a2.5 2.5 0 0 1 5 0V5" fill="none" stroke="currentColor" strokeWidth="1.3" /><rect x="2" y="5" width="8" height="6" rx="0.8" fill="currentColor" /></svg>;
  const icon = MARK[state];
  return icon ? <Icon name={icon} size={size} className={`ms-mark ${state}`} /> : null;
}

/** "3 of 4", with what stands there this turn for a deed that counts turns. */
export function deedCount(d: DeedProgress): string | null {
  const now = d.now && !d.done ? `${n(d.now[0])}/${n(d.now[1])} there now` : null;
  const count = d.need > 1 ? `${n(Math.min(d.have, d.need))}/${n(d.need)}` : null;
  return [count, now].filter(Boolean).join(' · ') || null;
}

/** The checklist: every deed as an instruction, ticked when done, with its live number. `whose` is set once the mission
 * is under way: a deed that saves Gold then names the treasury total to reach. */
export function Deeds({ words, deeds, scored, whose }: { words: readonly string[]; deeds?: readonly DeedProgress[]; scored?: boolean; whose?: 'your' | 'their' }) {
  return <ul className="ms-deeds">
    {words.map((deed, i) => {
      const d = deeds?.[i], done = scored || !!d?.done, gold = whose && d?.gold;
      const [have, need] = gold || [d?.have ?? 0, d?.need ?? 1];
      const count = !d || done ? null : gold ? `${n(have)}/${n(need)}` : deedCount(d);
      return <li key={i} className={done ? 'done' : ''}>
        <span className="ms-box" role="img" aria-label={done ? 'Done' : 'Not done'}>{done && <Icon name="ui-check" size={12} />}</span>
        <span className="ms-deed">{gold ? `Have ${n(need)} Gold in ${whose} treasury` : deed}
          {gold && !done && <small className="ms-note">{n(d.need)} more than when the mission began, plus any Gold given to {whose === 'your' ? 'you' : 'them'}</small>}
          {d && !done && need > 1 && <span className="ms-bar" aria-hidden="true"><i style={{ width: `${Math.max(0, Math.min(100, (100 * have) / need))}%` }} /></span>}
        </span>
        {count && <b className="ms-count">{count}</b>}
      </li>;
    })}
  </ul>;
}

/** One bar with a part for each deed. */
export function DeedPips({ node }: { node: MissionNode }) {
  const deeds = node.view?.deeds;
  if (!deeds?.length) return null;
  return <span className="ms-pips" role="img" aria-label={`${node.done} of ${deeds.length} deeds done`}>
    {deeds.map((d, i) => <i key={i}><em style={{ width: `${d.done ? 100 : Math.min(96, (100 * d.have) / Math.max(1, d.need))}%` }} /></i>)}
  </span>;
}
