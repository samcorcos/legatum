// The faction picker on a phone (docs/design/phone-native/02-spec.md, section 14): a pager, not a list. The painting is
// the page; swipe (or tap a portrait in the strip under it) for the next people. Name, motto, two strengths, one
// price and the goal, each one line with an icon, then the one filled button. Swiping only looks; the button chooses.
// The full rules are the Guide's chapter on the peoples.
import { useRef, useState, type PointerEvent } from 'react';
import { FACTIONS, FACTION_GOAL, FACTION_INFO, factionGoalTerms, factionGoalVp } from '../../data';
import { useCombatFx } from '../../feel';
import { touchHaptic } from '../../feel/haptics';
import { FACTION_SHEETS } from '../../factionSheets';
import { RANDOM_PORTRAIT_URL, largePortraitUrl, leaderPortraitUrl } from '../../brand/ornaments';
import type { FactionChoice } from '../../lobby';
import type { Faction } from '../../types';
import { Amounts } from '../../ui/Amounts';
import { useGuide } from '../../ui/guideState';
import { Icon } from '../../ui/index';
import { Portrait } from '../kit/Page';

const CHOICES: FactionChoice[] = ['Random', ...FACTIONS];
/** How many portraits the strip shows either side of the page's own. */
const STRIP_REACH = 3;

export interface PagerSeat {
  /** "Your people", "Choose an opponent", "Choose an empire". */
  title: string;
  /** The seat is the player's own: the button says "Play as …", else "Choose …". */
  own: boolean;
  /** A human seat when paid factions are on: these can be read, not chosen. */
  locked?: (f: Faction) => boolean;
}

const nameOf = (f: FactionChoice) => f === 'Random' ? 'Random people' : FACTION_INFO[f].name;

export function FactionPager({ value, seat, onPick, onClose }: { value: FactionChoice; seat: PagerSeat; onPick: (f: FactionChoice) => void; onClose: () => void }) {
  const [at, setAt] = useState(() => Math.max(0, CHOICES.indexOf(value)));
  // Which way the last move went: the painting slides in from that side (pregame.css; off with reduced motion or
  // with Map animations off in Settings).
  const [dir, setDir] = useState<'next' | 'prev' | null>(null);
  const animate = useCombatFx((s) => s.enabled);
  const f = CHOICES[at]!;
  const start = useRef<{ x: number; y: number } | null>(null);
  const go = (i: number, way?: 'next' | 'prev') => {
    const next = (i + CHOICES.length) % CHOICES.length;
    if (next === at) return;
    const ahead = (next - at + CHOICES.length) % CHOICES.length;
    setDir(way ?? (ahead <= CHOICES.length / 2 ? 'next' : 'prev'));
    setAt(next);
    touchHaptic('select');
  };
  const onDown = (e: PointerEvent) => { start.current = { x: e.clientX, y: e.clientY }; };
  const onUp = (e: PointerEvent) => {
    const s = start.current;
    start.current = null;
    if (!s) return;
    const dx = e.clientX - s.x, dy = e.clientY - s.y;
    if (Math.abs(dx) > 48 && Math.abs(dx) > Math.abs(dy) * 1.5) go(at + (dx < 0 ? 1 : -1), dx < 0 ? 'next' : 'prev');
  };
  const locked = f !== 'Random' && seat.locked?.(f) === true;
  const sheet = f === 'Random' ? null : FACTION_SHEETS[f];
  const pairs = sheet?.pairs.filter((p) => !p.onCard) ?? [];
  const strengths = pairs.filter((p) => p.strength).slice(0, 2);
  const price = pairs.find((p) => p.price);
  const goal = f !== 'Random' && factionGoalVp(f) > 0 ? FACTION_GOAL[f] : null;
  const art = f === 'Random' ? RANDOM_PORTRAIT_URL : largePortraitUrl(f) ?? leaderPortraitUrl(f);
  const strip = Array.from({ length: STRIP_REACH * 2 + 1 }, (_, k) => ({ i: (at + k - STRIP_REACH + CHOICES.length) % CHOICES.length, far: Math.abs(k - STRIP_REACH) === STRIP_REACH }));
  const verb = locked ? `${nameOf(f)} is a paid faction`
    : seat.own ? (f === 'Random' ? 'Play a random people' : `Play as ${nameOf(f)}`)
    : f === 'Random' ? 'Choose a random people' : `Choose ${nameOf(f)}`;

  return (
    <main className="m-page m-pager" data-testid="faction-pager" data-faction={f} onPointerDown={onDown} onPointerUp={onUp} onPointerCancel={() => { start.current = null; }}
      onKeyDown={(e) => { if (e.key === 'ArrowRight') go(at + 1, 'next'); else if (e.key === 'ArrowLeft') go(at - 1, 'prev'); else if (e.key === 'Escape') onClose(); }}>
      <div className="m-pager-art" aria-hidden="true">{art && <img key={f} src={art} alt="" loading="eager" draggable={false} className={animate && dir ? `m-slide-${dir}` : undefined} />}</div>
      <header className="m-pager-top">
        <button type="button" className="m-back m-pager-back" aria-label="Back" onClick={() => { touchHaptic('select'); onClose(); }}>
          <Icon name="ui-chevron-down" size={20} className="m-chev-l" />
        </button>
        <span className="m-pager-seat">{seat.title}</span>
      </header>
      <section className="m-pager-sheet" aria-live="polite" aria-labelledby="m-pager-name">
        <div className="m-pager-read">
          <h1 id="m-pager-name">{nameOf(f)}{sheet?.beta && <span className="m-tag">Beta</span>}</h1>
          <p className="m-pager-motto">{f === 'Random' ? 'Decided by the map seed' : `“${FACTION_INFO[f].motto}”`}</p>
          <ul className="m-pager-lines">
            {f === 'Random' && <li><Icon name="ui-random" size={20} /><span>Any people but a beta one, chosen when the game begins.</span></li>}
            {strengths.map((p, i) => <li key={`s${i}`}><Icon name="ui-trend-up" size={20} className="m-good" /><span><Amounts text={p.strength!} /></span></li>)}
            {price && <li><Icon name="ui-trend-down" size={20} className="m-bad" /><span><Amounts text={price.price!} /></span></li>}
            {goal && f !== 'Random' && <li className="m-pager-goal"><Icon name="vp" size={20} /><span><b>{goal.name}</b> · <Amounts text={factionGoalTerms(f)} /></span></li>}
            {locked && <li><Icon name="mark-lock" size={20} /><span>A paid faction. AI empires can play it.</span></li>}
          </ul>
          {f !== 'Random' && <button type="button" className="m-link m-pager-rules" onClick={() => useGuide.getState().show('factions')}>Full rules in How to Play</button>}
        </div>
        <div className="m-pager-strip" role="tablist" aria-label="Peoples">
          {strip.map(({ i, far }) => {
            const c = CHOICES[i]!;
            // The outermost pair drops on a 320 px screen (pregame.css), where seven 44 px targets do not fit.
            return <button key={i} type="button" role="tab" aria-selected={i === at} aria-label={nameOf(c)} className={`m-strip-dot${i === at ? ' on' : ''}${far ? ' far' : ''}`} onClick={() => go(i)}>
              <Portrait url={c === 'Random' ? null : leaderPortraitUrl(c, true)} large={c === 'Random' ? null : leaderPortraitUrl(c)} size={i === at ? 34 : 26} />
            </button>;
          })}
        </div>
        <button type="button" className="m-go" disabled={locked} data-testid="pager-play" onClick={() => { touchHaptic('commit'); onPick(f); }}>{verb}</button>
      </section>
    </main>
  );
}
