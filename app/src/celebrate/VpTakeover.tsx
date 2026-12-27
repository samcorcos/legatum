import { useEffect, useLayoutEffect, useRef } from 'react';
import { feel, useCombatFx } from '../feel';
import { useReducedMotion } from '../ui/useReducedMotion';
import type { Moment } from './moments';
import type { VpCard } from './vpCards';
import { PrizeRow } from '../missions/MissionCard';
import { MissionArt } from '../missions/parts';
import { TrackPile } from './TrackPile';
import './eraTakeover.css';
import './scoreCheck.css';
import './vpTakeover.css';
import './chapterTakeover.css';

const CREST = 28;

/**
 * The victory point takeover: every VP the viewer's team gains, from any source, takes the whole screen once. It says
 * how many points, how they were earned in one sentence, whether they can be lost, where the team now stands on the
 * public track, and the next point within reach. A point that only ticked a counter went unnoticed, and a player who
 * does not know she scored cannot plan the next one.
 *
 * It is held like the era-up (`heldMoment`): Continue, Return or Esc close it, nothing else does, and it never times
 * out. `momentsForTurn` makes one per gain and `planMoments` plays them first, in the order they were scored, so
 * several points in a turn count up one after another. It is local to this screen: simultaneous turns go on.
 */
export function VpTakeover({ moment, dismiss }: { moment: Moment; dismiss(): void }) {
  const card: VpCard = moment.vp!;
  const motionOff = useReducedMotion();
  const animationsOn = useCombatFx((s) => s.enabled);
  const reduced = motionOff || !animationsOn;
  const root = useRef<HTMLDivElement>(null);
  const primary = useRef<HTMLButtonElement>(null);
  useEffect(() => { primary.current?.focus({ preventScroll: true }); }, [moment.id]);
  // The team's pieces step along the track from where they stood to the new count, like a pawn moved by hand.
  useLayoutEffect(() => {
    const el = root.current;
    if (reduced || !el) return;
    const from = el.querySelector<HTMLElement>(`.vp-track li[data-vp="${Math.max(0, Math.min(card.target, card.total - card.amount))}"] .vp-pieces`)?.getBoundingClientRect();
    const running: Animation[] = [];
    el.querySelectorAll<HTMLElement>('.vp-piece.ours').forEach((piece) => {
      if (!from || typeof piece.animate !== 'function') return;
      const at = piece.getBoundingClientRect();
      const dx = from.left + from.width / 2 - (at.left + at.width / 2);
      if (!dx) return;
      const a = piece.animate([{ transform: `translate(${dx}px, 0)` }, { transform: `translate(${dx / 2}px, -9px)`, offset: 0.5 }, { transform: 'translate(0, 0)' }],
        { duration: 620, delay: 520, easing: 'ease-in-out', fill: 'backwards' });
      a.finished?.then(() => feel.snap(), () => undefined);
      running.push(a);
    });
    return () => running.forEach((a) => a.cancel());
  }, [moment.id, reduced, card.total, card.amount, card.target]);
  const points = 'VP scored';
  return <div ref={root} key={moment.id} className={`era-takeover vp-takeover ${reduced ? 'reduced' : ''}`} role="dialog" aria-modal="true"
    aria-label={`${points}: +${card.amount}. ${card.how} ${card.total} of ${card.target}.`} data-testid="vp-takeover" data-amount={card.amount} data-total={card.total}>
    <div className="vp-backdrop" aria-hidden="true" />
    <div className="vp-glow" aria-hidden="true" />
    <div className="vp-body">
      <div className="vp-content">
        <div className="vp-stage">
          <div className="vp-hero">
            <div className="vp-kicker">{points}{card.teammate ? ` · ${card.teammate}` : ''}</div>
            <h2 className="vp-title">{card.name}</h2>
            <div className="vp-rule" aria-hidden="true"><span>✦</span></div>
            <div className="vp-count">
              <span className="vp-seal" aria-hidden="true">
                <span className="vp-rays" />
                <i>+{card.amount}</i>
              </span>
              <div className="vp-told">
                <b className="vp-total" data-testid="vp-total">{card.scoreVp ? <>+{card.scoreVp}<span> score</span></> : <>{card.total} of {card.target}<span> to win</span></>}</b>
                <p className="vp-how" data-testid="vp-how">{card.how}</p>
                {card.keep && <p className="vp-keep">{card.keep}</p>}
                {card.hold && <p className="vp-hold" role="alert">{card.hold}</p>}
              </div>
            </div>
          </div>
          {card.mission && <aside className="vp-side"><section className="sc-panel vp-mission" data-testid="vp-mission">
            <MissionArt faction={card.mission.faction} text={card.mission.text} eager seal={84} />
            {card.mission.prize && <PrizeRow prize={card.mission.prize} faction={card.mission.faction} rule={false} />}
            <p>{card.mission.text.history}</p>
          </section></aside>}
          {card.next && <aside className="vp-side">
            <section className={`sc-panel vp-next${card.next.ready ? ' ready' : ''}`} aria-label="Next point" data-testid="vp-next">
              <header className="vp-next-head">
                <span>Next point</span>
                <span className="vp-next-worth">{card.next.worth}</span>
              </header>
              <div className="vp-next-body">
                <div className="vp-next-eyebrow">
                  <span>{card.next.eyebrow}</span>
                  {card.next.ready && <span className="vp-next-ready">Ready</span>}
                </div>
                <h3>{card.next.title}</h3>
                {card.next.rule && <p>{card.next.rule}</p>}
                {card.next.status && <small>{card.next.status}</small>}
              </div>
              {card.also && <div className="vp-also">{card.also}</div>}
            </section>
          </aside>}
        </div>
        <section className="sc-panel vp-track-panel" aria-label="The victory race">
          <div className="vp-track-head">
            <span>Victory race</span>
          </div>
          <ol className="vp-track" aria-label="The victory race" data-testid="vp-track" style={{ gridTemplateColumns: `repeat(${Math.max(1, card.track.length - 1)}, minmax(0, 1fr)) minmax(max-content, 1.4fr)` }}>
            {card.track.map((s) => <li key={s.vp} className={`${s.vp === card.total ? 'mine' : ''} ${s.vp === card.target ? 'win' : ''}`} data-vp={s.vp}>
              <TrackPile space={s} prefix="vp" size={CREST} ours={(p) => s.vp === card.total && card.ours.includes(p.id)} />
              <span className="vp-space">{s.vp === card.target ? `${s.vp} · Win` : s.vp}</span>
            </li>)}
          </ol>
        </section>
      </div>
      <footer className="et-foot vp-foot">
        <button ref={primary} className="btn primary" data-primary-action onClick={() => { feel.select(); dismiss(); }}>Continue <span className="kbd">Return</span></button>
      </footer>
    </div>
  </div>;
}
