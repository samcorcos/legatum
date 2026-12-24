import { ageName, eraName } from '../data';
import { Fragment, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { feel, useCombatFx } from '../feel';
import { CrestMedallion } from '../brand/ornaments';
import { EmpireCrest } from '../ui/vpParts';
import { FactionMark, Icon } from '../ui/bits';
import { useAdvisor } from '../ui/advisorModel';
import { HOLD_TURNS } from '../victoryHold';
import { useReducedMotion } from '../ui/useReducedMotion';
import { eraArt } from './eraArt';
import type { Moment } from './moments';
import type { Box, ScoreCheckCard } from './scoreCheckCards';
import './scoreCheck.css';

// The Age cards have their own board above the sheet, so the sheet's key covers only the states its rows use.
const LEGEND: { state: Box['state']; text: string }[] = [
  { state: 'kept', text: 'Scored, kept for good' },
  { state: 'held', text: 'Held: yours only while you keep it' },
  { state: 'open', text: 'Still to win' },
];
/** Older unpaid cards listed on the board; the rest are one line pointing at the Victory race, so the screen fits 1000x600. */
const OLDER_SHOWN = 3;

/** The advisor's score-sheet lesson shows on this many score checks. */
const SCORE_HELP = ['scoreHelp1', 'scoreHelp2'];
const CREST = 32;
const BOX = 24, GAP = 4;
/** The capital star the map draws (`CapitalStarGlyph`'s filled path). Always filled: on the map a hollow star means "its VP is yours", so a capital still to take is a faint filled star (art review, 2026-11-22). */
const STAR = 'M0 -5.4L1.6 -1.6L5.4 0L1.6 1.6L0 5.4L-1.6 1.6L-5.4 0L-1.6 -1.6Z';

/** What a box shows: the capital's star, the wonder's or goal's icon, or the Age's numeral. */
function BoxFace({ box }: { box: Box }) {
  if (box.star) return <svg width={14} height={14} viewBox="-6 -6 12 12" aria-hidden="true"><path className="sc-star" d={STAR} fill="currentColor" stroke="currentColor" strokeWidth={0.6} strokeLinejoin="round" /></svg>;
  if (box.icon) return <Icon name={box.icon} size={16} />;
  return <>{box.mark}</>;
}

/**
 * The tally (premium pass, user 2026-11-22): every empire's crest walks up the track from 0 to its VP, one space at a
 * time like a pawn, then your boxes ink in one by one and the new Age's card glows in last. About two seconds; none
 * under reduced motion or with animations off; a click on the sheet or track finishes it at once, and Continue works
 * throughout. Web Animations only, so the finished layout is the one the tests measure.
 */
function useTally(root: React.RefObject<HTMLDivElement | null>, id: string, off: boolean) {
  const running = useRef<Animation[]>([]);
  useLayoutEffect(() => {
    const el = root.current;
    if (off || !el) return;
    const zero = el.querySelector<HTMLElement>('[data-testid=score-track] li[data-vp="0"] .sc-pieces');
    const animations: Animation[] = [];
    const animate = (node: HTMLElement, frames: Keyframe[], options: KeyframeAnimationOptions) => {
      if (typeof node.animate !== 'function') return;
      const a = node.animate(frames, { fill: 'backwards', ...options });
      a.finished?.catch(() => undefined); // cancelled on close: not an error
      animations.push(a);
    };
    const from = zero?.getBoundingClientRect();
    let landed = 0;
    el.querySelectorAll<HTMLElement>('.sc-piece').forEach((piece, i) => {
      const vp = Number(piece.dataset.vp);
      if (!from || !vp) return;
      const at = piece.getBoundingClientRect();
      const dx = from.left + from.width / 2 - (at.left + at.width / 2);
      // One hop per space, so it reads as counting: down on each space, up between them.
      const frames: Keyframe[] = [{ transform: `translate(${dx}px, 0)`, opacity: 0 }];
      for (let k = 1; k <= vp; k++) {
        const x = (dx * (vp - k + 0.5)) / vp;
        frames.push({ transform: `translate(${x}px, -7px)`, opacity: 1, offset: (k - 0.5) / vp, easing: 'ease-in' });
        frames.push({ transform: `translate(${(dx * (vp - k)) / vp}px, 0)`, opacity: 1, offset: k / vp, easing: 'ease-out' });
      }
      const step = Math.max(70, Math.min(140, 1000 / vp));
      const delay = 420 + i * 45, duration = step * vp;
      animate(piece, frames, { duration, delay, easing: 'linear' });
      landed = Math.max(landed, delay + duration);
      // Your own crest gets its landing beat: a gilt flare as it arrives.
      const crest = piece.firstElementChild as HTMLElement | null;
      if (piece.classList.contains('mine') && crest) {
        animate(crest, [{ transform: 'scale(1)', filter: 'drop-shadow(0 0 0 rgb(236 196 108 / 0))' }, { transform: 'scale(1.22)', filter: 'drop-shadow(0 0 10px rgb(236 196 108 / 1))', offset: 0.4 }, { transform: 'scale(1)', filter: 'drop-shadow(0 0 0 rgb(236 196 108 / 0))' }],
          { duration: 480, delay: delay + duration, easing: 'ease-out', fill: 'none' });
      }
    });
    const stampsFrom = Math.max(760, Math.min(landed - 200, 1300));
    el.querySelectorAll<HTMLElement>('.sc-sheet .sc-row .sc-box.kept, .sc-sheet .sc-row .sc-box.held').forEach((box, i) => {
      animate(box, [{ transform: 'scale(1.7)', opacity: 0 }, { transform: 'scale(1)', opacity: 1 }], { duration: 240, delay: stampsFrom + i * 80, easing: 'cubic-bezier(.2,.9,.3,1.25)' });
      // A soft tick as each box inks in (the sound and haptic settings apply; the feel layer spaces them).
      animations[animations.length - 1]?.finished?.then(() => feel.snap(), () => undefined);
    });
    const inked = el.querySelectorAll('.sc-sheet .sc-row .sc-box.kept, .sc-sheet .sc-row .sc-box.held').length;
    el.querySelectorAll<HTMLElement>('.sc-sheet .sc-row .sc-box.new').forEach((box) => {
      animate(box, [{ transform: 'scale(.6)', opacity: 0, boxShadow: '0 0 0 rgb(236 196 108 / 0)' }, { transform: 'scale(1.15)', opacity: 1, boxShadow: '0 0 18px rgb(236 196 108 / 1)', offset: 0.6 }, { transform: 'scale(1)', opacity: 1 }],
        { duration: 520, delay: stampsFrom + 100 + inked * 80, easing: 'ease-out' });
    });
    running.current = animations;
    return () => { animations.forEach((a) => a.cancel()); running.current = []; };
  }, [root, id, off]);
  return () => running.current.forEach((a) => a.finish());
}

/**
 * The new-Age screen (legatum-ui "Big moments"): when a World Age begins, every player gets this takeover, after their own
 * era-up if they opened the Age. It leads with the Age's new card, its price and its VP, and lists the older cards still
 * unpaid with the old price struck through beside the new one: a card never expires, but waiting costs more, and that
 * must be seen the turn it happens. Below, the score track shows who is ahead and your sheet shows the other ways to
 * score as boxes that draw the thing itself (a capital's star, a wonder's or goal's icon), with the next point for each.
 * It is held like the era-up: Continue, Return or Esc close it, nothing else does.
 */
export function ScoreCheck({ moment, dismiss }: { moment: Moment; dismiss(): void }) {
  const card: ScoreCheckCard = moment.scoreCheck!;
  const art = eraArt(card.era - 1);
  const motionOff = useReducedMotion();
  const animationsOn = useCombatFx((s) => s.enabled);
  const reduced = motionOff || !animationsOn;
  const root = useRef<HTMLDivElement>(null);
  const primary = useRef<HTMLButtonElement>(null);
  useEffect(() => { primary.current?.focus({ preventScroll: true }); }, [moment.id]);
  const finish = useTally(root, moment.id, reduced);
  // With the advisor on, the first score checks say how to read the sheet: a sheet of boxes does not by itself
  // tell a new player what a VP is or how the game ends. Shown twice, then the sheet speaks for itself.
  const coached = useAdvisor((s) => (s.enabled ? SCORE_HELP.filter((id) => !s.seen.includes(id))[0] ?? null : null));
  const [coach] = useState(coached);
  const markSeen = useAdvisor((s) => s.markSeen);
  // Counted when shown, however the check is closed (Continue, Return or Esc).
  useEffect(() => { if (coach) markSeen(coach); }, [coach, markSeen]);
  const myFaction = card.track.flatMap((t) => t.pieces).find((p) => p.isMine)?.faction;
  const board = card.board;
  const older = board.unpaid.slice(0, OLDER_SHOWN), hidden = board.unpaid.length - older.length;
  const keptVp = board.paid.reduce((n, c) => n + c.vp, 0);
  return <div ref={root} key={moment.id} className={`era-takeover score-check ${reduced ? 'reduced' : ''}`} role="dialog" aria-modal="true" aria-label={`Score check: the ${ageName(card.name)} begins`}
    data-testid="score-check" data-era={card.era} data-coach={coach ? '' : undefined}>
    <div className="et-art" aria-hidden="true">
      {art && <img src={art.small} srcSet={`${art.small} 1280w, ${art.large} 1920w`} sizes="100vw" alt="" draggable={false} />}
    </div>
    <div className="sc-wash" aria-hidden="true" />
    <div className="sc-body" onPointerDown={finish}>
      <header className="sc-head">
        <div>
          <div className="sc-kicker">{card.replay ? `The score now · Turn ${card.turn}` : `A new Age · Turn ${card.turn}`}</div>
          <h2 className="sc-title">{card.replay ? `The ${ageName(card.name)}` : `The ${ageName(card.name)} begins`}</h2>
        </div>
        <p className="sc-rule">{card.opener}{board.fresh && !card.replay ? ' One new card is on the table for everyone.' : ''}{/* The advisor's note says it in full; never twice on one screen. */}{!coach && <><br />Hold <b>{card.target} VP</b> for <b>{HOLD_TURNS} turns</b> to win.</>}</p>
      </header>

      <section className="sc-board" aria-label="Age cards" data-testid="age-board">
        {board.fresh && <div className={`sc-panel sc-newcard${board.fresh.paid ? ' paid' : ''}`} data-testid="age-new-card" data-era={board.fresh.era}>
          <div className="sc-nc-eyebrow"><span>{card.replay ? 'Newest card' : 'New card'} · {board.fresh.age}</span><span>{board.fresh.vp} VP</span></div>
          <h3>{board.fresh.name}</h3>
          <p>{board.fresh.rule}</p>
          <div className="sc-nc-price"><span>{board.fresh.status}</span>
            {board.fresh.later && !board.fresh.paid && <small className="sc-rise">Costs {board.fresh.later} in the {ageName(eraName(board.priceEra))}.</small>}</div>
        </div>}
        <div className="sc-panel sc-older" data-testid="age-older">
          <div className="sc-older-row sc-older-head" aria-hidden="true"><span>Older cards, unpaid</span><span>Price now</span><span>You</span></div>
          {older.map((c) => <div key={c.era} className="sc-older-row" data-era={c.era}>
            <span className="sc-older-name"><b>{c.name}</b><small title={c.age}>{c.age.replace(/ Age$/, '')} · {c.vp} VP</small></span>
            <span className={`sc-price${c.was ? ' up' : ''}`}>{c.was && <><s aria-hidden="true">{c.was}</s><span className="sr-only">Was {c.was}, now </span></>}<b>{c.price || 'Open'}</b></span>
            <span className={`sc-older-you${c.ready ? ' ready' : ''}`}>{c.status}</span>
          </div>)}
          {!board.unpaid.length && <p className="sc-older-none">{board.paid.length ? 'You have paid every older card.' : 'No older card: this is the first Age card of the game.'}</p>}
          <p className="sc-older-foot">
            {hidden > 0 && <span>{hidden} more unpaid {hidden === 1 ? 'card' : 'cards'} in the Victory race. </span>}
            {board.paid.length > 0 && <span data-testid="age-paid">Paid: {board.paid.map((c) => c.name).join(', ')}. {keptVp} VP kept for good. </span>}
            {board.unpaid.some((c) => c.was) ? <span>Cards you start paying now use the {ageName(eraName(board.priceEra - 1))} price.</span> : <span>A card never expires. Its price can rise until you start paying.</span>}
          </p>
        </div>
      </section>

      <section className="sc-panel sc-track" aria-label="Who is ahead" data-testid="score-track">
        <ol style={{ gridTemplateColumns: `repeat(${card.target}, minmax(0, 1fr)) minmax(max-content, 1fr)` }}>
          {card.track.map((s) => <li key={s.vp} className={`${s.pieces.some((p) => p.isMine) ? 'mine' : ''} ${s.vp === card.target ? 'win' : ''}`} data-vp={s.vp}>
            <span className="sc-pieces">
              {s.pieces.map((p) => <Fragment key={p.id}><span className={`sc-piece${p.isMine ? ' mine' : ''}`} data-vp={s.vp} title={`${p.name}: ${p.vp} of ${p.target} VP`}>{p.unmet ? <EmpireCrest e={{ faction: p.faction, ink: p.color, unmet: true }} size={CREST} /> : <CrestMedallion faction={p.faction} color={p.color} size={CREST} />}</span>{p.tag && <small className="track-tag">{p.tag}</small>}</Fragment>)}
            </span>
            <span className="sc-space">{s.vp === card.target ? `${s.vp} · Win` : s.vp}</span>
          </li>)}
        </ol>
        <p className="sc-standing"><span>{card.standing}</span><span>{card.leader}</span></p>
        {card.hold && <p className="sc-hold" role="alert">{card.hold}</p>}
      </section>

      <section className="sc-panel sc-sheet" aria-label="Your score sheet" data-testid="score-sheet">
        <div className="sc-row sc-cols" aria-hidden="true"><span>Your sheet</span><span>Scored and open</span><span>How to score more</span><span>VP left</span></div>
        {card.lines.filter((l) => l.key !== 'ages').map((l) => <div key={l.key} className={`sc-row${l.fresh ? ' fresh' : ''}`} data-line={l.key}>
          <span className="sc-name"><b>{l.name}</b><small>{l.terms}</small></span>
          <span className="sc-boxes">{l.boxes.map((b, i) => <span key={i} className={`sc-cell ${b.state}`}><span className={`sc-box ${b.state}`} title={b.title} aria-label={b.title} data-span={b.span ?? 1}
            style={b.span && b.span > 1 ? { width: BOX * b.span + GAP * (b.span - 1) } : undefined}><BoxFace box={b} /></span></span>)}</span>
          <span className="sc-how"><b>{l.how}</b>{l.detail && <small title={l.detail}>{l.detail}</small>}</span>
          <span className="sc-open">{l.open > 0 ? `+${l.open}` : '–'}</span>
        </div>)}
        <ul className="sc-legend" aria-label="Key">{LEGEND.map((k) => <li key={k.state}><span className={`sc-box ${k.state}`} aria-hidden="true" />{k.text}</li>)}</ul>
      </section>

      <footer className="et-foot sc-foot">
        {coach ? <aside className="sc-coach" aria-label="Advisor" data-testid="score-coach">
          <h3>{myFaction && <FactionMark faction={myFaction} size={20} />}<span>How to win</span></h3>
          <ul>
            <li>On your sheet, each small square is 1 victory point (VP); a wide one is 2. Filled ones are yours.</li>
            {board.fresh && !board.fresh.paid && <li>The new Age card is a price. Pay it in the Victory race to score its VP.</li>}
            {card.scoreVp
              ? <li>Each VP adds <b>{card.scoreVp}</b> to your score. The highest score after turn {card.turnLimit} wins.</li>
              : <li>Hold <b>{card.target} VP</b> for <b>{HOLD_TURNS} turns</b> to win. If nobody does by turn {card.turnLimit}, the most VP then wins.</li>}
          </ul>
        </aside> : <span />}
        <button ref={primary} className="btn primary" data-primary-action onClick={() => { feel.select(); dismiss(); }}>Continue <span className="kbd">Return</span></button>
      </footer>
    </div>
  </div>;
}
