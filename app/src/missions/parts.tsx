// The pieces every missions screen draws: the painting, the deeds with their numbers, and the mark for each state.
import { FactionSeal } from '../brand/ornaments';
import { Icon } from '../ui/bits';
import type { DeedProgress, Faction, MissionPrize, ProductionItem } from '../types';
import { itemArtUrl } from '../unlockArt';
import { missionPainting, type MissionText } from './catalog';
import type { MissionNode, NodeState } from './model';
import './missions.css';

const n = (x: number) => x.toLocaleString('en-US');

/** The mission's painting. Until one is made: the people's seal on parchment, so it never looks broken. */
export function MissionArt({ faction, text, eager, seal = 40, className = '' }: { faction: Faction; text: MissionText; eager?: boolean; seal?: number; className?: string }) {
  const src = missionPainting(faction, text.chapter, text.route);
  return <span className={`ms-art${src ? '' : ' blank'} ${className}`} aria-hidden="true">
    {src ? <img src={src} alt="" width={768} height={512} loading={eager ? 'eager' : 'lazy'} decoding="async" draggable={false} />
      : <FactionSeal faction={faction} size={seal} color="var(--ink-2)" />}
  </span>;
}

const prizeItem = (p: Exclude<MissionPrize, { kind: 'Gold' | 'Food' }>): ProductionItem => p.kind === 'Units' ? { kind: 'Unit', unit: p.unit } : { kind: 'Building', building: p.building };
/** The picture of what a mission gives: the unit, the building, or the game's Gold coin. Its name stands beside it. */
export function PrizeArt({ prize, faction, size }: { prize: MissionPrize; faction: Faction; size: number }) {
  if ('amount' in prize) return <Icon name={prize.kind === 'Gold' ? 'yield-gold' : 'yield-food'} size={Math.round(size * 0.8)} color={prize.kind === 'Gold' ? 'var(--y-gold)' : 'var(--y-food)'} className="ms-prize-art" />;
  const src = itemArtUrl(prizeItem(prize), faction, size > 40 ? 128 : 64);
  return src ? <img className="ms-prize-art" src={src} alt="" width={size} height={size} decoding="async" draggable={false} /> : null;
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
  const [have, need] = d.total ?? [d.have, d.need], count = need > 1 ? `${n(Math.min(have, need))}/${n(need)}` : null;
  return [count, now].filter(Boolean).join(' · ') || null;
}

/** How full a deed's bar is, 0 to 100: the same on the card, the tree and the sidebar. */
const fill = (d: DeedProgress, saving?: { gold: number; goal: number }): number => {
  const [have, need] = saving ? [saving.gold, saving.goal] : d.total ?? [d.have, d.need];
  return d.done ? 100 : Math.max(0, Math.min(100, (100 * have) / Math.max(1, need)));
};

/** The checklist: every deed as an instruction, ticked when done, with its live number. */
export function Deeds({ words, deeds, scored, saving, treasury, grow, hold, steps }: { words: readonly string[]; deeds?: readonly DeedProgress[]; scored?: boolean; /** Which deed saves Gold. */ saving?: number; /** Your treasury and the total that deed must bring it to; none for a rival. */ treasury?: { gold: number; goal: number }; /** Which deed is the city's growth. */ grow?: number; /** Which deed holds a named city for a run of turns. */ hold?: number; /** Which deed takes a city and settles it in Peace (or brings its victor home). */ steps?: number }) {
  return <ul className="ms-deeds">
    {words.map((deed, i) => {
      const d = deeds?.[i], done = scored || !!d?.done, total = i === saving ? treasury : undefined;
      const count = d && !done ? total ? `${n(total.gold)} of ${n(total.goal)} Gold` : i === saving ? `${n(d.have)} of ${n(d.need)} Gold saved` : i === grow && d.total ? `${n(d.total[0])} of ${n(d.total[1])} population` : i === hold && d.total ? `${n(Math.min(d.total[0], d.total[1]))}/${n(d.total[1])} turns` : i === steps && d.total ? `${n(Math.min(d.total[0], d.total[1]))}/${n(d.total[1])} steps` : deedCount(d) : null;
      return <li key={i} className={`${done ? 'done' : ''}${i === saving ? ' saving' : i === grow ? ' growing' : ''}`}>
        <span className="ms-box" role="img" aria-label={done ? 'Done' : 'Not done'}>{done && <Icon name="ui-check" size={12} />}</span>
        <span className="ms-deed">{deed}
          {d && !done && (d.total?.[1] ?? d.need) > 1 && <span className="ms-bar" aria-hidden="true"><i style={{ width: `${fill(d, total)}%` }} /></span>}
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
    {deeds.map((d, i) => <i key={i}><em style={{ width: `${d.done ? 100 : Math.min(96, fill(d, i === node.text.treasury ? node.treasury : undefined))}%` }} /></i>)}
  </span>;
}
