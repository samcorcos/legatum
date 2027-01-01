// An Age that brings two missions of your tree: its two missions (or the pair before, while those are locked), side by
// side, held until you go on. The filled button opens the first that can begin; Continue is the quiet one.
import { useEffect, useRef } from 'react';
import { feel } from '../feel';
import { MissionArt } from '../missions/parts';
import { useReducedMotion } from '../ui/useReducedMotion';
import { eraArt } from './eraArt';
import { momentPrimary } from './momentActions';
import type { Moment } from './moments';
import './eraTakeover.css';
import './chapterTakeover.css';

export function ChapterTakeover({ moment, dismiss }: { moment: Moment; dismiss(): void }) {
  const card = moment.chapter!, reduced = useReducedMotion(), art = eraArt(card.age - 1), primary = useRef<HTMLButtonElement>(null);
  useEffect(() => { primary.current?.focus({ preventScroll: true }); }, [moment.id]);
  const see = () => { feel.select(); momentPrimary(moment).act(); dismiss(); };
  return <div className={`era-takeover ch-takeover ${reduced ? 'reduced' : ''}`} role="dialog" aria-modal="true" aria-label={`${moment.kicker}. ${moment.effect}`} data-testid="chapter-takeover">
    <div className="et-art" aria-hidden="true">{art && <img src={art.small} srcSet={`${art.small} 1280w, ${art.large} 1920w`} sizes="100vw" alt="" draggable={false} />}</div>
    <div className="ch-wash" aria-hidden="true" />
    <div className="ch-body">
      <p className="ch-kicker">{moment.kicker}</p>
      <h2>{moment.title}</h2>
      {card.win && <p className="ch-win">{card.win}</p>}
      <ul>{card.missions.map((m, i) => <li key={m.route}>
        <MissionArt faction={card.faction} text={m} eager seal={64} />
        <b>{m.name}</b>{card.earlier?.stands && <i>{card.earlier.stands[i]}</i>}<span>{m.vp} VP + {m.prize.name}</span>
      </li>)}</ul>
      <p className="ch-rule">{card.rule}</p>
      <footer>
        <button type="button" className="btn" onClick={() => { feel.select(); dismiss(); }}>Continue <span className="kbd">Esc</span></button>
        <button ref={primary} type="button" className="btn primary" data-primary-action onClick={see}>{momentPrimary(moment).label} <span className="kbd">Return</span></button>
      </footer>
    </div>
  </div>;
}
