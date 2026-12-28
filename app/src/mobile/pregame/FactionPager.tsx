// A people's card on a phone (docs/design/phone-native/02-spec.md, section 14; decision 2026-12/18):
// opened from the roster grid. Painting, name, motto, two strengths, one price, the goal with its VP,
// and the one filled button to pick it. Swiping moves to the next people; Back returns to the roster.
import { useRef, useState, type PointerEvent } from 'react';
import { useCombatFx } from '../../feel';
import { touchHaptic } from '../../feel/haptics';
import { RANDOM_PORTRAIT_URL, largePortraitUrl, leaderPortraitUrl } from '../../brand/ornaments';
import type { FactionChoice } from '../../lobby';
import type { Faction } from '../../types';
import { useMissionTree } from '../../missions/catalog';
import { MISSION_ICON } from '../../missions/model';
import { Amounts } from '../../ui/Amounts';
import { useGuide } from '../../ui/guideState';
import { Icon } from '../../ui/index';
import { peopleCard, ROSTER_CHOICES, RULES_LINK } from './peopleCard';

export interface PagerSeat {
  /** "Your people", "Choose an opponent", "Choose an empire": the roster's heading. The card only speaks it, because
   * a chip over the painting covered a face on most cards. */
  title: string;
  /** The seat is the player's own: the button says "Play as …", else "Choose …". */
  own: boolean;
  /** A human seat when paid factions are on: these can be read, not chosen. */
  locked?: (f: Faction) => boolean;
  /** Mission trees are on: the card names the people's mission tree in place of its goal. */
  missions?: boolean;
}

export function FactionPager({ value, choices = ROSTER_CHOICES, seat, onPick, onClose }: {
  value: FactionChoice;
  choices?: FactionChoice[];
  seat: PagerSeat;
  onPick: (f: FactionChoice) => void;
  onClose: () => void;
}) {
  const [at, setAt] = useState(() => Math.max(0, choices.indexOf(value)));
  // Which way the last move went: the painting slides in from that side (pregame.css; off with reduced motion or
  // with Map animations off in Settings).
  const [dir, setDir] = useState<'next' | 'prev' | null>(null);
  const animate = useCombatFx((s) => s.enabled);
  const f = choices[at]!;
  const start = useRef<{ x: number; y: number } | null>(null);
  const go = (i: number, way?: 'next' | 'prev') => {
    const next = (i + choices.length) % choices.length;
    if (next === at) return;
    const ahead = (next - at + choices.length) % choices.length;
    setDir(way ?? (ahead <= choices.length / 2 ? 'next' : 'prev'));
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
  const card = peopleCard(f), tree = useMissionTree(seat.missions && f !== 'Random' ? f : undefined);
  const art = f === 'Random' ? RANDOM_PORTRAIT_URL : largePortraitUrl(f) ?? leaderPortraitUrl(f);
  const verb = locked ? `${card.name} is a paid faction` : seat.own ? card.play : card.choose;

  return (
    <main className="m-page m-pager" aria-label={seat.title} data-testid="faction-pager" data-faction={f} onPointerDown={onDown} onPointerUp={onUp} onPointerCancel={() => { start.current = null; }}
      onKeyDown={(e) => { if (e.key === 'ArrowRight') go(at + 1, 'next'); else if (e.key === 'ArrowLeft') go(at - 1, 'prev'); else if (e.key === 'Escape') onClose(); }}>
      <div className="m-pager-art" aria-hidden="true">{art && <img key={f} src={art} alt="" loading="eager" draggable={false} className={animate && dir ? `m-slide-${dir}` : undefined} />}</div>
      <header className="m-pager-top">
        <button type="button" className="m-back m-pager-back" aria-label="Back" onClick={() => { touchHaptic('select'); onClose(); }}>
          <Icon name="ui-chevron-down" size={20} className="m-chev-l" />
        </button>
      </header>
      <section className="m-pager-sheet" aria-live="polite" aria-labelledby="m-pager-name">
        <div className="m-pager-read">
          <h1 id="m-pager-name">{card.name}{card.beta && <span className="m-tag">Beta</span>}</h1>
          {card.motto && <p className="m-pager-motto">{card.motto}</p>}
          <ul className="m-pager-lines">
            {card.note && <li><Icon name="ui-random" size={20} /><span>{card.note}</span></li>}
            {card.strengths.map((text, i) => <li key={`s${i}`}><Icon name="ui-trend-up" size={20} className="m-good" /><span><Amounts text={text} /></span></li>)}
            {card.price && <li><Icon name="ui-trend-down" size={20} className="m-bad" /><span><Amounts text={card.price} /></span></li>}
            {tree && <li className="m-pager-goal"><Icon name={MISSION_ICON} size={20} /><span><b>{tree.title}</b> · Missions</span></li>}
            {card.goal && !seat.missions && <li className="m-pager-goal"><Icon name="vp" size={20} /><span><b>{card.goal.name}</b> · <Amounts text={card.goal.terms} /></span></li>}
            {locked && <li><Icon name="mark-lock" size={20} /><span>A paid faction. AI empires can play it.</span></li>}
          </ul>
          {f !== 'Random' && <button type="button" className="m-link m-pager-rules" onClick={() => useGuide.getState().show('factions')}>{RULES_LINK}</button>}
        </div>
        <button type="button" className="m-go" disabled={locked} data-testid="pager-play" onClick={() => { touchHaptic('select'); onPick(f); }}>{verb}</button>
      </section>
    </main>
  );
}
